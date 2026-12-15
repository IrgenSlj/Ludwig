//! JSON API routes, pure over one [`Session`]: the loopback server and the browser build both host them. Status
//! codes: 200 ok, 400 malformed request, 403 token, 404 unknown route or entity, 409 stale revision, 422 rejected by
//! validation or the kernel, 500 local I/O, 501 not offered by this host.

use std::path::Path;

use ludwig_engine::command::Command;
use ludwig_engine::model::{CommandError, EntityId};
use ludwig_engine::persist;
use ludwig_engine::section::Axis;
use ludwig_engine::session::Session;
use ludwig_geometry::units::LengthUnit;
use serde::Deserialize;
use serde_json::{Value, json};

/// A request reduced to what the routes read.
#[derive(Debug, Clone, Default)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub host: Option<String>,
    pub token: Option<String>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn json(status: u16, value: &Value) -> Self {
        Self {
            status,
            headers: vec![("Content-Type", "application/json".into())],
            body: serde_json::to_vec(value).expect("json value serialises"),
        }
    }

    pub fn html(text: &str) -> Self {
        Self { status: 200, headers: vec![("Content-Type", "text/html; charset=utf-8".into())], body: text.into() }
    }

    pub fn error(status: u16, code: &str, detail: &str) -> Self {
        Self::json(status, &json!({ "error": { "code": code, "detail": detail } }))
    }

    pub fn value(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }
}

fn rejected(e: &CommandError) -> Reply {
    let status = match e.code {
        "stale_revision" => 409,
        "unknown_part" | "unknown_opening" => 404,
        _ => 422,
    };
    Reply::error(status, e.code, &e.detail)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CommandBody {
    base_revision: u64,
    command: Command,
    #[serde(default)]
    dry_run: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BaseBody {
    base_revision: u64,
}

fn body<'a, T: Deserialize<'a>>(req: &'a Request) -> Result<T, Reply> {
    serde_json::from_slice(&req.body).map_err(|e| Reply::error(400, "bad_request", &e.to_string()))
}

fn param<'a>(req: &'a Request, key: &str) -> Option<&'a str> {
    req.query.split('&').filter_map(|kv| kv.split_once('=')).find(|(k, _)| *k == key).map(|(_, v)| v)
}

fn part_param(req: &Request) -> Result<EntityId, Reply> {
    param(req, "part")
        .and_then(|v| v.parse().ok())
        .map(EntityId)
        .ok_or_else(|| Reply::error(400, "bad_request", "query needs part=<id>"))
}

/// Everything the client shows, except meshes.
pub fn state(session: &Session) -> Value {
    let parts = session.reports();
    let doc = session.document();
    json!({
        "revision": session.revision(),
        "can_undo": session.can_undo(),
        "can_redo": session.can_redo(),
        "backend": {
            "name": session.backend().name,
            "kernel_version": session.backend().kernel_version,
            "measurement_method": session.measurement_method().as_str(),
        },
        "document": doc,
        "parts": parts,
        "mesh_generations": doc.parts.iter().filter_map(|p| session.mesh_generation(p.id).map(|g| (p.id, g)))
            .collect::<std::collections::BTreeMap<_, _>>(),
        "arrays": doc.parts.iter().filter_map(|p| doc.array_spec(p.id).map(|a| (p.id, a)))
            .collect::<std::collections::BTreeMap<_, _>>(),
    })
}

/// Where a host keeps files. A host without a disk (the browser) gives neither: saving then returns the document's
/// text for the client to keep, and STEP export is not offered.
#[derive(Debug, Clone, Copy, Default)]
pub struct Files<'a> {
    pub document: Option<&'a Path>,
    pub scratch: Option<&'a Path>,
}

pub fn route(session: &mut Session, files: Files, req: &Request) -> Reply {
    let result = match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/state") => Ok(Reply::json(200, &state(session))),
        ("GET", "/api/mesh") => mesh(session, req),
        ("POST", "/api/command") => {
            body::<CommandBody>(req).map(|b| match session.apply(b.base_revision, &b.command, b.dry_run) {
                Ok(outcome) => Reply::json(200, &json!({ "outcome": outcome, "state": state(session) })),
                Err(e) => rejected(&e),
            })
        }
        ("POST", "/api/undo") | ("POST", "/api/redo") => body::<BaseBody>(req).map(|b| {
            let r = if req.path == "/api/undo" { session.undo(b.base_revision) } else { session.redo(b.base_revision) };
            match r {
                Ok(outcome) => Reply::json(200, &json!({ "outcome": outcome, "state": state(session) })),
                Err(e) => rejected(&e),
            }
        }),
        ("POST", "/api/save") => Ok(save(session, files.document)),
        ("GET", "/api/step") => match files.scratch {
            Some(scratch) => step(session, scratch, req),
            None => Err(Reply::error(501, "unavailable", "STEP export runs in the installed program")),
        },
        ("GET", "/api/section") => section(session, req),
        _ => Err(Reply::error(404, "not_found", &format!("{} {}", req.method, req.path))),
    };
    result.unwrap_or_else(|reply| reply)
}

fn save(session: &Session, path: Option<&Path>) -> Reply {
    let revision = session.revision();
    let Some(path) = path else {
        return Reply::json(200, &json!({ "file": persist::to_json(session.document()), "revision": revision }));
    };
    match persist::save(session.document(), path) {
        Ok(()) => Reply::json(200, &json!({ "path": path.display().to_string(), "revision": revision })),
        Err(e) => Reply::error(500, "io", &format!("{}: {e}", path.display())),
    }
}

fn mesh(session: &Session, req: &Request) -> Result<Reply, Reply> {
    let part = part_param(req)?;
    let m = session.mesh(part).ok_or_else(|| Reply::error(404, "unknown_part", &format!("no part {part}")))?;
    Ok(Reply::json(
        200,
        &json!({
            "part": part,
            "revision": session.revision(),
            "generation": session.mesh_generation(part),
            "positions": m.positions.as_flattened(),
            "normals": m.normals.as_flattened(),
            "triangles": m.triangles.as_flattened(),
            "edges": m.edges.iter().map(|e| e.as_flattened()).collect::<Vec<_>>(),
            "face_starts": m.face_starts,
            "edge_faces": m.edge_faces.as_flattened(),
            "face_names": session.face_names(part).as_deref(),
        }),
    ))
}

/// `axis=x|y|z&offset=<mm>`: exact loops and dimensions at the current revision.
fn section(session: &mut Session, req: &Request) -> Result<Reply, Reply> {
    let axis = param(req, "axis").and_then(Axis::parse);
    let offset = param(req, "offset").and_then(|v| v.parse::<f64>().ok());
    let (Some(axis), Some(offset)) = (axis, offset) else {
        return Err(Reply::error(400, "bad_request", "query needs axis=x|y|z&offset=<mm>"));
    };
    let view = session.section(axis, offset).map_err(|e| rejected(&e))?;
    Ok(Reply::json(200, &json!({ "revision": session.revision(), "section": view })))
}

fn step(session: &mut Session, scratch: &Path, req: &Request) -> Result<Reply, Reply> {
    let part = part_param(req)?;
    let unit = param(req, "unit").unwrap_or("mm");
    let unit = LengthUnit::from_symbol(unit).ok_or_else(|| Reply::error(400, "bad_request", "unknown unit"))?;
    std::fs::create_dir_all(scratch).map_err(|e| Reply::error(500, "io", &e.to_string()))?;
    let path = scratch.join(format!("part-{}-{}.step", part.0, unit.symbol()));
    session.export_step(part, &path, unit).map_err(|e| rejected(&e))?;
    let bytes = std::fs::read(&path).map_err(|e| Reply::error(500, "io", &e.to_string()))?;
    let _ = std::fs::remove_file(&path);
    let name = format!("part-{}-r{}-{}.step", part.0, session.revision(), unit.symbol());
    Ok(Reply {
        status: 200,
        headers: vec![
            ("Content-Type", "application/step".into()),
            ("Content-Disposition", format!("attachment; filename=\"{name}\"")),
        ],
        body: bytes,
    })
}
