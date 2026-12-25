// C++ side of the OCCT bridge. Shapes live in Session; Rust holds u32 keys.
#pragma once

#include <Standard_Failure.hxx>
#include <TopoDS_Shape.hxx>

#include <exception>
#include <memory>
#include <string>
#include <vector>

// cxx converts exceptions thrown from bridged functions through this hook.
// Catch OCCT's own hierarchy, which does not derive from std::exception.
namespace rust {
namespace behavior {
template <typename Try, typename Fail>
static void trycatch(Try &&func, Fail &&fail) noexcept try {
  func();
} catch (const Standard_Failure &e) {
  fail(std::string("native_exception: ") + e.DynamicType()->Name() + ": " + e.GetMessageString());
} catch (const std::exception &e) {
  fail(e.what());
} catch (...) {
  fail("native_exception: unknown C++ exception");
}
}  // namespace behavior
}  // namespace rust

#include "rust/cxx.h"

namespace ludwig_occt {

struct Seg;
struct ValidityOut;
struct MassOut;
struct BoxOut;
struct EdgeOut;
struct SectionEdge;
struct StepReadOut;
struct MeshOut;
struct FaceOut;

class Session {
 public:
  uint32_t prism(rust::Slice<const Seg> segs, double base_z, double depth);
  uint32_t revolve(rust::Slice<const Seg> segs, double ax, double ay, double bx, double by, double angle);
  uint32_t carry(rust::Slice<const Seg> segs, rust::Slice<const Seg> way, bool closed);
  uint32_t cut(uint32_t target, uint32_t tool);
  uint32_t place(uint32_t shape, rust::Slice<const double> m);
  ValidityOut validate(uint32_t shape) const;
  MassOut mass(uint32_t shape) const;
  BoxOut bounds(uint32_t shape) const;
  rust::Vec<EdgeOut> edges(uint32_t shape) const;
  rust::Vec<SectionEdge> section(uint32_t shape, double ox, double oy, double oz, double nx, double ny,
                                 double nz) const;
  MeshOut tessellate(uint32_t shape, double linear, double angular) const;
  rust::Vec<FaceOut> faces(uint32_t shape) const;
  uint64_t write_step(uint32_t shape, rust::Str path, rust::Str unit) const;
  StepReadOut read_step(rust::Str path);
  void release(uint32_t shape);

 private:
  uint32_t store(const TopoDS_Shape &s);
  const TopoDS_Shape &get(uint32_t key) const;
  std::vector<TopoDS_Shape> shapes_;
};

std::unique_ptr<Session> new_session();
rust::String kernel_version();

}  // namespace ludwig_occt
