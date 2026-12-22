//! The chrome a client reads, pinned byte for byte, so it never drifts by accident.
//! `LUDWIG_GOLDEN=write cargo test -p ludwig-sketchbook golden::` rewrites the file after a deliberate change. It is
//! compiled in, so the pin holds on wasm too (where no directory is open).

use ludwig_sketchbook::pad::Config;
use ludwig_sketchbook::tool::catalogue::Catalogue;
use ludwig_sketchbook::wire::Bridge;

const CHROME: &str = include_str!("../golden/chrome.json");

fn golden(name: &str, want: &str, text: &str) {
    if std::env::var_os("LUDWIG_GOLDEN").is_some_and(|v| v == "write") {
        std::fs::write(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name), text).unwrap();
        return;
    }
    assert!(text == want, "{name} drifted:\n got {text}\nwant {want}");
}

#[test]
fn the_chrome_writes_its_pinned_bytes() {
    let mut b = Bridge::new(Config { project: "p".into(), seed: 3, epoch_ms: 0.0, catalogue: Catalogue::pad() });
    for c in [
        r#"{"do":"resize","width":800,"height":600}"#,
        r#"{"do":"pick","tool":"rule"}"#,
        r#"{"do":"pick","tool":"marker"}"#,
        r##"{"do":"style","colour":"#a84a2c","dash":"dashed"}"##,
        r#"{"do":"new_sheet","kind":"trace","name":"Over \"it\""}"#,
        r#"{"do":"scale","sheet":"sheet-3-1","n":50}"#,
        r#"{"do":"sheet_state","sheet":"sheet-3-1","locked":true}"#,
        r#"{"do":"text","text":"refused: the sheet is locked"}"#,
    ] {
        let bytes = c.as_bytes();
        b.reserve(bytes.len())[..bytes.len()].copy_from_slice(bytes);
        b.command(bytes.len());
    }
    let len = b.chrome() as usize;
    golden("chrome.json", CHROME, std::str::from_utf8(&b.buffer()[..len]).unwrap());
}
