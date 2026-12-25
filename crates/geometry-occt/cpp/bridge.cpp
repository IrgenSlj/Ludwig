// OCCT operations behind the Rust bridge. Every failure throws
// std::runtime_error("<code>: <detail>"); OCCT exceptions are caught by the
// trycatch hook in bridge.h.

#include "bridge.h"
#include "ludwig-geometry-occt/src/native.rs.h"

#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Section.hxx>
#include <BRepBndLib.hxx>
#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakeVertex.hxx>
#include <BRepBuilderAPI_MakeWire.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepGProp.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepOffsetAPI_MakePipeShell.hxx>
#include <BRepPrimAPI_MakeRevol.hxx>
#include <BRepTools_WireExplorer.hxx>
#include <BRep_Tool.hxx>
#include <Bnd_Box.hxx>
#include <GCPnts_AbscissaPoint.hxx>
#include <GCPnts_TangentialDeflection.hxx>
#include <GProp_GProps.hxx>
#include <IFSelect_ReturnStatus.hxx>
#include <Message.hxx>
#include <Poly_Triangulation.hxx>
#include <Message_Messenger.hxx>
#include <Message_PrinterOStream.hxx>
#include <Interface_Static.hxx>
#include <STEPControl_Reader.hxx>
#include <STEPControl_Writer.hxx>
#include <StepBasic_Product.hxx>
#include <StepData_StepModel.hxx>
#include <StepShape_AdvancedFace.hxx>
#include <ShapeAnalysis_FreeBounds.hxx>
#include <Standard_Version.hxx>
#include <TColStd_SequenceOfAsciiString.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopLoc_Location.hxx>
#include <TopTools_HSequenceOfShape.hxx>
#include <TopTools_IndexedDataMapOfShapeListOfShape.hxx>
#include <TopTools_IndexedMapOfShape.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Vertex.hxx>
#include <TopoDS_Wire.hxx>
#include <gp_Ax1.hxx>
#include <gp_Ax2.hxx>
#include <gp_Circ.hxx>
#include <gp_Pln.hxx>
#include <gp_Trsf.hxx>

#include <array>
#include <filesystem>
#include <mutex>
#include <stdexcept>

namespace ludwig_occt {

namespace {

[[noreturn]] void fail(const char *code, const std::string &detail) {
  throw std::runtime_error(std::string(code) + ": " + detail);
}

// STEP translation configures process-wide statics.
std::mutex &step_mutex() {
  static std::mutex m;
  return m;
}

std::array<double, 3> xyz(const gp_Pnt &p) { return {p.X(), p.Y(), p.Z()}; }

EdgeOut describe(const TopoDS_Edge &e) {
  BRepAdaptor_Curve c(e);
  double t0 = c.FirstParameter(), t1 = c.LastParameter();
  gp_Pnt a = c.Value(t0), m = c.Value(0.5 * (t0 + t1)), b = c.Value(t1);
  if (e.Orientation() == TopAbs_REVERSED) std::swap(a, b);
  EdgeOut out;
  out.start = xyz(a);
  out.mid = xyz(m);
  out.end = xyz(b);
  out.radius = -1.0;
  out.center = {0.0, 0.0, 0.0};
  out.length = GCPnts_AbscissaPoint::Length(c);
  switch (c.GetType()) {
    case GeomAbs_Line: out.kind = "line"; break;
    case GeomAbs_Circle: {
      out.kind = "circle";
      gp_Circ circ = c.Circle();
      out.radius = circ.Radius();
      out.center = xyz(circ.Location());
      break;
    }
    case GeomAbs_Ellipse: out.kind = "ellipse"; break;
    case GeomAbs_BSplineCurve: out.kind = "bspline"; break;
    case GeomAbs_BezierCurve: out.kind = "bezier"; break;
    default: out.kind = "other"; break;
  }
  return out;
}

uint32_t count(const TopoDS_Shape &s, TopAbs_ShapeEnum type) {
  TopTools_IndexedMapOfShape map;
  TopExp::MapShapes(s, type, map);
  return static_cast<uint32_t>(map.Extent());
}

}  // namespace

std::unique_ptr<Session> new_session() {
  // OCCT's default printer writes translation statistics to stdout, which
  // belongs to the caller (the report goes there). Configure the shared
  // messenger before any Ludwig session can use it, then leave it alone.
  static std::once_flag configure_messenger;
  std::call_once(configure_messenger, [] {
    Message::DefaultMessenger()->RemovePrinters(STANDARD_TYPE(Message_PrinterOStream));
  });
  return std::make_unique<Session>();
}

rust::String kernel_version() { return rust::String(OCC_VERSION_COMPLETE); }

uint32_t Session::store(const TopoDS_Shape &s) {
  if (s.IsNull()) fail("invalid_result", "kernel returned a null shape");
  shapes_.push_back(s);
  return static_cast<uint32_t>(shapes_.size() - 1);
}

const TopoDS_Shape &Session::get(uint32_t key) const {
  if (key >= shapes_.size() || shapes_[key].IsNull()) fail("invalid_input", "unknown shape key " + std::to_string(key));
  return shapes_[key];
}

void Session::release(uint32_t key) {
  if (key < shapes_.size()) shapes_[key].Nullify();
}

namespace {

TopoDS_Wire chain(rust::Slice<const Seg> segs, double base_z, bool closed) {
  // One vertex per joint, shared by the edges on either side.
  std::vector<TopoDS_Vertex> v;
  for (const Seg &s : segs) v.push_back(BRepBuilderAPI_MakeVertex(gp_Pnt(s.x0, s.y0, base_z)));
  if (!closed) v.push_back(BRepBuilderAPI_MakeVertex(gp_Pnt(segs[segs.size() - 1].x1, segs[segs.size() - 1].y1, base_z)));
  BRepBuilderAPI_MakeWire wire;
  for (size_t i = 0; i < segs.size(); ++i) {
    const Seg &s = segs[i];
    const TopoDS_Vertex &a = v[i], &b = v[(i + 1) % v.size()];
    TopoDS_Edge e;
    if (s.is_arc) {
      gp_Ax2 ax(gp_Pnt(s.cx, s.cy, base_z), s.ccw ? gp::DZ() : -gp::DZ());
      BRepBuilderAPI_MakeEdge me(gp_Circ(ax, s.radius), a, b);
      if (!me.IsDone()) fail("operation_failed", "arc edge " + std::to_string(i));
      e = me.Edge();
    } else {
      BRepBuilderAPI_MakeEdge me(a, b);
      if (!me.IsDone()) fail("operation_failed", "line edge " + std::to_string(i));
      e = me.Edge();
    }
    wire.Add(e);
    if (!wire.IsDone()) fail("operation_failed", "wire rejected edge " + std::to_string(i));
  }
  return wire.Wire();
}

TopoDS_Face region(rust::Slice<const Seg> segs, double base_z) {
  if (segs.size() < 2) fail("invalid_input", "profile needs at least 2 segments");
  BRepBuilderAPI_MakeFace face(chain(segs, base_z, true), Standard_True);
  if (!face.IsDone()) fail("operation_failed", "planar face");
  return face.Face();
}

}  // namespace

uint32_t Session::prism(rust::Slice<const Seg> segs, double base_z, double depth) {
  BRepPrimAPI_MakePrism prism(region(segs, base_z), gp_Vec(0.0, 0.0, depth));
  if (!prism.IsDone()) fail("operation_failed", "prism");
  return store(prism.Shape());
}

uint32_t Session::revolve(rust::Slice<const Seg> segs, double ax, double ay, double bx, double by, double angle) {
  gp_Ax1 axis(gp_Pnt(ax, ay, 0.0), gp_Dir(bx - ax, by - ay, 0.0));
  BRepPrimAPI_MakeRevol revol(region(segs, 0.0), axis, angle);
  if (!revol.IsDone()) fail("operation_failed", "revolve");
  return store(revol.Shape());
}

// The profile stands upright at the start of the way: its x to the right, its y along Z.
uint32_t Session::carry(rust::Slice<const Seg> segs, rust::Slice<const Seg> way, bool closed) {
  if (way.empty()) fail("invalid_input", "the way needs a segment");
  const Seg &s = way[0];
  gp_Dir ahead = s.is_arc ? (s.ccw ? gp_Dir(s.cy - s.y0, s.x0 - s.cx, 0.0) : gp_Dir(s.y0 - s.cy, s.cx - s.x0, 0.0))
                          : gp_Dir(s.x1 - s.x0, s.y1 - s.y0, 0.0);
  gp_Trsf stand;
  stand.SetValues(ahead.Y(), 0.0, -ahead.X(), s.x0, -ahead.X(), 0.0, -ahead.Y(), s.y0, 0.0, 1.0, 0.0, 0.0);
  BRepOffsetAPI_MakePipeShell pipe(chain(way, 0.0, closed));
  pipe.SetMode(gp::DZ());
  pipe.SetTransitionMode(BRepBuilderAPI_RightCorner);
  pipe.Add(TopoDS::Wire(chain(segs, 0.0, true).Moved(TopLoc_Location(stand))));
  if (!pipe.IsReady()) fail("invalid_input", "carry");
  pipe.Build();
  if (!pipe.IsDone() || !pipe.MakeSolid()) fail("operation_failed", "carry");
  return store(pipe.Shape());
}

uint32_t Session::cut(uint32_t target, uint32_t tool) {
  BRepAlgoAPI_Cut op(get(target), get(tool));
  if (!op.IsDone() || op.HasErrors()) fail("operation_failed", "boolean cut");
  return store(op.Shape());
}

uint32_t Session::place(uint32_t shape, rust::Slice<const double> m) {
  if (m.size() != 12) fail("invalid_input", "placement needs a 3x4 matrix");
  gp_Trsf t;
  t.SetValues(m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8], m[9], m[10], m[11]);
  return store(get(shape).Moved(TopLoc_Location(t)));
}

ValidityOut Session::validate(uint32_t shape) const {
  const TopoDS_Shape &s = get(shape);
  ValidityOut v;
  v.valid = BRepCheck_Analyzer(s).IsValid();
  v.solids = count(s, TopAbs_SOLID);
  v.shells = count(s, TopAbs_SHELL);
  v.closed_shells = 0;
  TopTools_IndexedMapOfShape shells;
  TopExp::MapShapes(s, TopAbs_SHELL, shells);
  for (int i = 1; i <= shells.Extent(); ++i)
    if (BRep_Tool::IsClosed(shells(i))) ++v.closed_shells;
  v.faces = count(s, TopAbs_FACE);
  v.edges = count(s, TopAbs_EDGE);
  v.vertices = count(s, TopAbs_VERTEX);
  return v;
}

MassOut Session::mass(uint32_t shape) const {
  const TopoDS_Shape &s = get(shape);
  GProp_GProps vol, surf;
  BRepGProp::VolumeProperties(s, vol);
  BRepGProp::SurfaceProperties(s, surf);
  MassOut m;
  m.volume = vol.Mass();
  m.area = surf.Mass();
  m.centroid = xyz(vol.CentreOfMass());
  return m;
}

BoxOut Session::bounds(uint32_t shape) const {
  Bnd_Box box;
  BRepBndLib::AddOptimal(get(shape), box, Standard_False, Standard_False);
  if (box.IsVoid()) fail("invalid_result", "empty bounding box");
  BoxOut b;
  box.Get(b.min[0], b.min[1], b.min[2], b.max[0], b.max[1], b.max[2]);
  return b;
}

rust::Vec<EdgeOut> Session::edges(uint32_t shape) const {
  TopTools_IndexedMapOfShape map;
  TopExp::MapShapes(get(shape), TopAbs_EDGE, map);
  rust::Vec<EdgeOut> out;
  for (int i = 1; i <= map.Extent(); ++i) out.push_back(describe(TopoDS::Edge(map(i))));
  return out;
}

rust::Vec<SectionEdge> Session::section(uint32_t shape, double ox, double oy, double oz, double nx, double ny,
                                        double nz) const {
  BRepAlgoAPI_Section op(get(shape), gp_Pln(gp_Pnt(ox, oy, oz), gp_Dir(nx, ny, nz)), Standard_False);
  op.Approximation(Standard_False);
  op.Build();
  if (!op.IsDone() || op.HasErrors()) fail("operation_failed", "section");
  Handle(TopTools_HSequenceOfShape) edges = new TopTools_HSequenceOfShape;
  for (TopExp_Explorer ex(op.Shape(), TopAbs_EDGE); ex.More(); ex.Next()) edges->Append(ex.Current());
  // A plane that misses the shape: joining no edges gives no list at all, not an empty one.
  if (edges->IsEmpty()) return {};
  Handle(TopTools_HSequenceOfShape) wires;
  ShapeAnalysis_FreeBounds::ConnectEdgesToWires(edges, 1e-6, Standard_False, wires);
  rust::Vec<SectionEdge> out;
  for (int w = 1; w <= wires->Length(); ++w) {
    const TopoDS_Wire wire = TopoDS::Wire(wires->Value(w));
    TopoDS_Vertex first, last;
    TopExp::Vertices(wire, first, last);
    bool closed = !first.IsNull() && first.IsSame(last);
    for (BRepTools_WireExplorer ex(wire); ex.More(); ex.Next()) {
      SectionEdge se;
      se.loop_index = static_cast<uint32_t>(w - 1);
      se.closed = closed;
      se.edge = describe(ex.Current());
      out.push_back(std::move(se));
    }
  }
  return out;
}

MeshOut Session::tessellate(uint32_t shape, double linear, double angular) const {
  if (!(linear > 0.0) || !(angular > 0.0)) fail("invalid_input", "deflection must be positive");
  // Meshing caches triangulations on the shape's faces. Measurement and
  // sections read the exact geometry, so the cache cannot change a result.
  const TopoDS_Shape &s = get(shape);
  BRepMesh_IncrementalMesh mesher(s, linear, Standard_False, angular, Standard_True);
  if (!mesher.IsDone()) fail("operation_failed", "meshing did not complete");
  MeshOut out;
  // Faces in IndexedMap order, the order faces() reports them in.
  TopTools_IndexedMapOfShape faces;
  TopExp::MapShapes(s, TopAbs_FACE, faces);
  for (int fi = 1; fi <= faces.Extent(); ++fi) {
    const TopoDS_Face &face = TopoDS::Face(faces(fi));
    out.face_starts.push_back(static_cast<uint32_t>(out.triangles.size() / 3));
    TopLoc_Location loc;
    Handle(Poly_Triangulation) tri = BRep_Tool::Triangulation(face, loc);
    if (tri.IsNull()) fail("operation_failed", "a face has no triangulation");
    if (!tri->HasNormals()) tri->ComputeNormals();
    const gp_Trsf &t = loc.Transformation();
    const bool reversed = face.Orientation() == TopAbs_REVERSED;
    const uint32_t base = static_cast<uint32_t>(out.positions.size() / 3);
    for (int i = 1; i <= tri->NbNodes(); ++i) {
      gp_Pnt p = tri->Node(i).Transformed(t);
      gp_Dir n = tri->Normal(i).Transformed(t);
      if (reversed) n.Reverse();
      for (double c : {p.X(), p.Y(), p.Z()}) out.positions.push_back(static_cast<float>(c));
      for (double c : {n.X(), n.Y(), n.Z()}) out.normals.push_back(static_cast<float>(c));
    }
    for (int i = 1; i <= tri->NbTriangles(); ++i) {
      int a, b, c;
      tri->Triangle(i).Get(a, b, c);
      if (reversed) std::swap(b, c);
      for (int k : {a, b, c}) out.triangles.push_back(base + static_cast<uint32_t>(k - 1));
    }
  }
  TopTools_IndexedDataMapOfShapeListOfShape edges;
  TopExp::MapShapesAndUniqueAncestors(s, TopAbs_EDGE, TopAbs_FACE, edges);
  for (int i = 1; i <= edges.Extent(); ++i) {
    const TopoDS_Edge &e = TopoDS::Edge(edges.FindKey(i));
    if (BRep_Tool::Degenerated(e)) continue;
    BRepAdaptor_Curve c(e);
    GCPnts_TangentialDeflection pts(c, angular, linear);
    if (pts.NbPoints() < 2) continue;
    std::array<uint32_t, 2> adj{UINT32_MAX, UINT32_MAX};
    int k = 0;
    for (const TopoDS_Shape &f : edges(i)) {
      if (k < 2) adj[k++] = static_cast<uint32_t>(faces.FindIndex(f) - 1);
    }
    out.edge_faces.push_back(adj[0]);
    out.edge_faces.push_back(adj[1]);
    out.edge_starts.push_back(static_cast<uint32_t>(out.edge_points.size() / 3));
    for (int k = 1; k <= pts.NbPoints(); ++k) {
      gp_Pnt p = pts.Value(k);
      for (double v : {p.X(), p.Y(), p.Z()}) out.edge_points.push_back(static_cast<float>(v));
    }
  }
  return out;
}

rust::Vec<FaceOut> Session::faces(uint32_t shape) const {
  TopTools_IndexedMapOfShape faces;
  TopExp::MapShapes(get(shape), TopAbs_FACE, faces);
  rust::Vec<FaceOut> out;
  for (int i = 1; i <= faces.Extent(); ++i) {
    const TopoDS_Face &face = TopoDS::Face(faces(i));
    BRepAdaptor_Surface a(face);
    FaceOut f;
    f.radius = -1.0;
    switch (a.GetType()) {
      case GeomAbs_Plane: {
        gp_Ax1 n = a.Plane().Axis();
        gp_Dir d = n.Direction();
        if (face.Orientation() == TopAbs_REVERSED) d.Reverse();
        f.kind = "plane";
        f.origin = xyz(n.Location());
        f.dir = {d.X(), d.Y(), d.Z()};
        break;
      }
      case GeomAbs_Cylinder: {
        gp_Cylinder cyl = a.Cylinder();
        gp_Dir d = cyl.Axis().Direction();
        f.kind = "cylinder";
        f.origin = xyz(cyl.Location());
        f.dir = {d.X(), d.Y(), d.Z()};
        f.radius = cyl.Radius();
        break;
      }
      default: f.kind = "other"; f.origin = {0, 0, 0}; f.dir = {0, 0, 0}; break;
    }
    GProp_GProps props;
    BRepGProp::SurfaceProperties(face, props);
    f.area = props.Mass();
    out.push_back(std::move(f));
  }
  return out;
}

uint64_t Session::write_step(uint32_t shape, rust::Str path, rust::Str unit) const {
  std::lock_guard<std::mutex> lock(step_mutex());
  STEPControl_Writer w;
  std::string u(unit);
  if (!Interface_Static::SetCVal("write.step.unit", u.c_str())) fail("invalid_input", "unit " + u);
  if (!Interface_Static::SetCVal("write.step.schema", "AP242DIS")) fail("operation_failed", "schema AP242DIS");
  if (w.Transfer(get(shape), STEPControl_AsIs) != IFSelect_RetDone) fail("operation_failed", "STEP transfer");
  std::string p(path);
  if (w.Write(p.c_str()) != IFSelect_RetDone) fail("io", "STEP write " + p);
  return static_cast<uint64_t>(std::filesystem::file_size(p));
}

StepReadOut Session::read_step(rust::Str path) {
  std::lock_guard<std::mutex> lock(step_mutex());
  std::string p(path);
  Interface_Static::SetCVal("xstep.cascade.unit", "MM");
  STEPControl_Reader r;
  if (r.ReadFile(p.c_str()) != IFSelect_RetDone) fail("io", "STEP read " + p);
  StepReadOut out;
  out.roots = static_cast<uint32_t>(r.NbRootsForTransfer());
  if (r.TransferRoots() == 0) fail("operation_failed", "no STEP roots transferred");
  TColStd_SequenceOfAsciiString lengths, angles, solid_angles;
  r.FileUnits(lengths, angles, solid_angles);
  for (int i = 1; i <= lengths.Length(); ++i) out.units.push_back(rust::String(lengths(i).ToCString()));
  Handle(StepData_StepModel) model = r.StepModel();
  for (int i = 1; i <= model->NbEntities(); ++i) {
    Handle(StepBasic_Product) product = Handle(StepBasic_Product)::DownCast(model->Value(i));
    if (!product.IsNull()) out.products.push_back(rust::String(product->Name()->ToCString()));
    Handle(StepShape_AdvancedFace) face = Handle(StepShape_AdvancedFace)::DownCast(model->Value(i));
    if (!face.IsNull()) out.faces.push_back(rust::String(face->Name()->ToCString()));
  }
  out.shape = store(r.OneShape());
  return out;
}

}  // namespace ludwig_occt
