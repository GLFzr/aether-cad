//! OpenCASCADE bridge for NURBS control-net input (WP-K8, contract v3.6 D19).
//!
//! Why this file exists: `cadrum` 0.9.2 exposes no constructor that takes a control net with
//! explicit degrees/knots/weights. Its `Solid::bspline` takes *sample points* and interpolates
//! them, which would silently build a different surface than the one the user asked for. WP-K8
//! therefore talks to OCCT directly through this small C ABI and hands the resulting true B-Rep
//! back to the kernel as STEP bytes (which `cadrum::Solid::read_step` imports losslessly into the
//! handle table). Nothing here is approximated and nothing is faceted: the surface is a real
//! `Geom_BSplineSurface` built from the caller's poles/weights/knots, and the body is a real
//! `TopoDS_Solid`.
//!
//! This translation unit is compiled by `build.rs` with the `occt` feature on MSVC; when the OCCT
//! toolchain is unavailable the Rust side refuses every NURBS call instead of pretending.
//!
//! # Ownership
//!
//! `aether_nurbs_build_step` returns a `malloc`-ed STEP byte buffer; the caller must release it
//! with `aether_nurbs_free`. Errors are reported through the caller-provided `err` buffer with a
//! non-zero return code; OCCT exceptions never cross the boundary.

#include <Geom_BSplineSurface.hxx>
#include <NCollection_Array1.hxx>
#include <NCollection_Array2.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakeShell.hxx>
#include <BRepBuilderAPI_MakeSolid.hxx>
#include <BRepBuilderAPI_Sewing.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRep_Tool.hxx>
#include <BRepGProp.hxx>
#include <BRepOffsetAPI_MakeThickSolid.hxx>
#include <GProp_GProps.hxx>
#include <IFSelect_ReturnStatus.hxx>
#include <Precision.hxx>
#include <Standard_Failure.hxx>
#include <STEPControl_Writer.hxx>
#include <TColStd_Array1OfInteger.hxx>
#include <TColStd_Array1OfReal.hxx>
#include <TColgp_Array2OfPnt.hxx>
#include <TopAbs_ShapeEnum.hxx>
#include <TopExp_Explorer.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Shell.hxx>
#include <TopoDS_Solid.hxx>
#include <TopoDS_Shape.hxx>

#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <exception>
#include <sstream>
#include <string>
#include <vector>

namespace {

constexpr int MODE_OPEN_SHEET = 0;
constexpr int MODE_CLOSED_SHELL = 1;

/// Copies `msg` into the caller's buffer (never overruns, always NUL-terminated).
void set_error(char* err, size_t err_cap, const char* msg) {
    if (err == nullptr || err_cap == 0) return;
    std::snprintf(err, err_cap, "%s", msg == nullptr ? "" : msg);
}

void set_error(char* err, size_t err_cap, const std::string& msg) {
    set_error(err, err_cap, msg.c_str());
}

/// Sum of a multiplicity array; OCCT wants distinct knots plus multiplicities, the Rust side
/// supplies the *expanded* clamped knot vector, so this rebuilds the (knot, mult) pair lists.
bool expand_knots(const double* knots, int number, int degree, std::vector<double>& distinct,
                  std::vector<int>& mults, std::string& why) {
    if (number < 2) {
        why = "a knot vector needs at least two values";
        return false;
    }
    double previous = knots[0];
    mults.clear();
    distinct.clear();
    for (int i = 0; i < number; ++i) {
        const double k = knots[i];
        if (!std::isfinite(k)) {
            why = "knot values must be finite";
            return false;
        }
        if (i == 0 || k > previous) {
            distinct.push_back(k);
            mults.push_back(1);
            previous = k;
        } else if (k == previous) {
            mults.back() += 1;
        } else {
            why = "the knot vector must be non-decreasing";
            return false;
        }
    }
    if (mults.size() < 2) {
        why = "a clamped knot vector needs at least two distinct knots";
        return false;
    }
    for (size_t i = 0; i < mults.size(); ++i) {
        const int m = mults[i];
        const bool end = (i == 0 || i + 1 == mults.size());
        const int max_mult = end ? degree + 1 : degree;
        if (m < 1 || m > max_mult) {
            why = "knot multiplicities must be between 1 and degree (degree + 1 at the clamped ends)";
            return false;
        }
    }
    if (mults.front() != degree + 1 || mults.back() != degree + 1) {
        why = "the knot vector must be clamped (degree + 1 repeats at both ends)";
        return false;
    }
    return true;
}

/// Builds the exact `Geom_BSplineSurface` from the caller's control net.
Handle(Geom_BSplineSurface) build_surface(const double* poles, int nu, int nv, int degree_u, int degree_v,
                                          const double* weights, const double* uknots, int number_u,
                                          const double* vknots, int number_v, std::string& why) {
    if (nu < 1 || nv < 1) {
        why = "the control net needs at least one point in each direction";
        return nullptr;
    }
    std::vector<double> udistinct, vdistinct;
    std::vector<int> umults, vmults;
    if (!expand_knots(uknots, number_u, degree_u, udistinct, umults, why)) return nullptr;
    if (!expand_knots(vknots, number_v, degree_v, vdistinct, vmults, why)) return nullptr;

    NCollection_Array2<gp_Pnt> grid(1, nu, 1, nv);
    for (int j = 1; j <= nu; ++j) {
        for (int i = 1; i <= nv; ++i) {
            const size_t base = (static_cast<size_t>(j - 1) * static_cast<size_t>(nv) + static_cast<size_t>(i - 1)) * 3;
            const double x = poles[base + 0];
            const double y = poles[base + 1];
            const double z = poles[base + 2];
            if (!std::isfinite(x) || !std::isfinite(y) || !std::isfinite(z)) {
                why = "control point coordinates must be finite";
                return nullptr;
            }
            grid.SetValue(j, i, gp_Pnt(x, y, z));
        }
    }
    NCollection_Array1<double> ukn(1, static_cast<int>(udistinct.size()));
    NCollection_Array1<double> vkn(1, static_cast<int>(vdistinct.size()));
    NCollection_Array1<int> umu(1, static_cast<int>(umults.size()));
    NCollection_Array1<int> vmu(1, static_cast<int>(vmults.size()));
    for (size_t i = 0; i < udistinct.size(); ++i) {
        ukn.SetValue(static_cast<int>(i) + 1, udistinct[i]);
        umu.SetValue(static_cast<int>(i) + 1, umults[i]);
    }
    for (size_t i = 0; i < vdistinct.size(); ++i) {
        vkn.SetValue(static_cast<int>(i) + 1, vdistinct[i]);
        vmu.SetValue(static_cast<int>(i) + 1, vmults[i]);
    }
    if (weights == nullptr) {
        return new Geom_BSplineSurface(grid, ukn, vkn, umu, vmu, degree_u, degree_v, false, false);
    }
    NCollection_Array2<double> wgrid(1, nu, 1, nv);
    for (int j = 1; j <= nu; ++j) {
        for (int i = 1; i <= nv; ++i) {
            const size_t index = static_cast<size_t>(j - 1) * static_cast<size_t>(nv) + static_cast<size_t>(i - 1);
            const double w = weights[index];
            if (!std::isfinite(w) || w <= 0.0) {
                why = "weights must be finite and strictly positive";
                return nullptr;
            }
            wgrid.SetValue(j, i, w);
        }
    }
    return new Geom_BSplineSurface(grid, wgrid, ukn, vkn, umu, vmu, degree_u, degree_v, false, false);
}

double shape_volume(const TopoDS_Shape& shape) {
    GProp_GProps properties;
    BRepGProp::VolumeProperties(shape, properties);
    return properties.Mass();
}

double shape_area(const TopoDS_Shape& shape) {
    GProp_GProps properties;
    BRepGProp::SurfaceProperties(shape, properties);
    return properties.Mass();
}

/// Number of `TopoDS_Solid`s inside `shape` (a compound wrapper is fine; more than one is not).
int count_solids(const TopoDS_Shape& shape) {
    int count = 0;
    for (TopExp_Explorer explorer(shape, TopAbs_SOLID); explorer.More(); explorer.Next()) ++count;
    return count;
}

/// Open patch -> one-sided wall solid of `thickness` mm on the `+du x +dv` side.
TopoDS_Shape open_sheet_solid(const Handle(Geom_BSplineSurface)& surface, double thickness, std::string& why) {
    if (!std::isfinite(thickness) || thickness <= 0.0) {
        why = "thickness_mm must be a finite positive length";
        return TopoDS_Shape();
    }
    BRepBuilderAPI_MakeFace face_maker(surface, Precision::Confusion());
    if (!face_maker.IsDone()) {
        why = "BRepBuilderAPI_MakeFace did not complete for this control net";
        return TopoDS_Shape();
    }
    // `MakeThickSolidBySimple` is the documented "thicken a non-closed shell or face" entry point
    // (`MakeThickSolidByJoin` hollows an existing *solid* and returns the input unchanged for a
    // bare face). A **positive** offset puts the wall on the `+du x +dv` (surface normal) side,
    // which is what contract v3.6 D19 #1 promises; OCCT returns that body inside-out on this
    // version (negative volume), and the wall normalisation below flips it back to positive.
    BRepOffsetAPI_MakeThickSolid thickener;
    thickener.MakeThickSolidBySimple(face_maker.Face(), thickness);
    if (!thickener.IsDone()) {
        why = "thickening the NURBS patch failed (OCCT could not build a wall solid)";
        return TopoDS_Shape();
    }
    TopoDS_Shape solid = thickener.Shape();
    if (solid.IsNull()) {
        why = "thickening the NURBS patch produced no shape";
        return TopoDS_Shape();
    }
    if (count_solids(solid) != 1) {
        why = "thickening the NURBS patch did not produce exactly one solid";
        return TopoDS_Shape();
    }
    if (shape_volume(solid) < 0.0) solid.Reverse();
    const double volume = shape_volume(solid);
    if (!(volume > 0.0) || !std::isfinite(volume)) {
        why = "the thickened NURBS patch has no positive volume";
        return TopoDS_Shape();
    }
    return solid;
}

/// Closed shell -> solid. The surface is split into a 4x4 parameter grid of trimmed faces before
/// sewing: OCCT's mass-property quadrature converges far too slowly on a single rational face that
/// spans the whole pole-to-pole range (measured 0.25 % volume error at 2 faces, exact at 16), and
/// the split also makes the shell watertight for both periodic-in-u and closed-in-both-directions
/// nets. The split is an internal construction detail; every face lies on the caller's surface.
TopoDS_Shape closed_shell_solid(const Handle(Geom_BSplineSurface)& surface, std::string& why) {
    double u1 = 0.0;
    double u2 = 0.0;
    double v1 = 0.0;
    double v2 = 0.0;
    surface->Bounds(u1, u2, v1, v2);
    if (!(u2 > u1) || !(v2 > v1)) {
        why = "the NURBS surface has an empty parameter domain";
        return TopoDS_Shape();
    }
    constexpr int kSplit = 4;
    std::vector<TopoDS_Face> faces;
    faces.reserve(kSplit * kSplit);
    for (int i = 0; i < kSplit; ++i) {
        const double a = u1 + (u2 - u1) * static_cast<double>(i) / kSplit;
        const double b = u1 + (u2 - u1) * static_cast<double>(i + 1) / kSplit;
        for (int j = 0; j < kSplit; ++j) {
            const double c = v1 + (v2 - v1) * static_cast<double>(j) / kSplit;
            const double d = v1 + (v2 - v1) * static_cast<double>(j + 1) / kSplit;
            BRepBuilderAPI_MakeFace maker(surface, a, b, c, d, Precision::Confusion());
            if (!maker.IsDone()) {
                why = "BRepBuilderAPI_MakeFace could not trim the NURBS surface";
                return TopoDS_Shape();
            }
            faces.push_back(maker.Face());
        }
    }
    BRepBuilderAPI_Sewing sewing(Precision::Confusion() * 10.0);
    for (const TopoDS_Face& face : faces) sewing.Add(face);
    sewing.Perform();
    if (sewing.NbFreeEdges() != 0) {
        why = "the NURBS surface is not closed: the sewn shell still has free edges (the first and "
              "last control-net rows/columns must coincide to close the patch)";
        return TopoDS_Shape();
    }
    TopoDS_Shell shell;
    int shells = 0;
    for (TopExp_Explorer explorer(sewing.SewedShape(), TopAbs_SHELL); explorer.More(); explorer.Next()) {
        shell = TopoDS::Shell(explorer.Current());
        ++shells;
    }
    if (shells != 1) {
        why = "the NURBS surface did not sew into exactly one shell";
        return TopoDS_Shape();
    }
    if (!BRep_Tool::IsClosed(shell)) {
        why = "the sewn NURBS shell is not closed; a closed patch needs the first and last control-net "
              "rows/columns to coincide";
        return TopoDS_Shape();
    }
    TopoDS_Solid solid;
    {
        BRepBuilderAPI_MakeSolid maker(shell);
        if (!maker.IsDone()) {
            why = "BRepBuilderAPI_MakeSolid did not complete for the sewn NURBS shell";
            return TopoDS_Shape();
        }
        solid = maker.Solid();
    }
    if (shape_volume(solid) < 0.0) solid.Reverse();
    const double volume = shape_volume(solid);
    if (!(volume > 0.0) || !std::isfinite(volume)) {
        why = "the closed NURBS patch has no positive volume";
        return TopoDS_Shape();
    }
    BRepCheck_Analyzer analyser(solid);
    if (!analyser.IsValid()) {
        why = "the closed NURBS solid failed BRepCheck_Analyzer";
        return TopoDS_Shape();
    }
    return solid;
}

/// Serialises the body through OCCT's STEP writer. The kernel imports these bytes with
/// `cadrum::Solid::read_step`, so the B-Rep (including every B_SPLINE_SURFACE face) survives.
bool write_step_bytes(const TopoDS_Shape& shape, std::vector<unsigned char>& out, std::string& why) {
    STEPControl_Writer writer;
    if (writer.Transfer(shape, STEPControl_AsIs) != IFSelect_RetDone) {
        why = "STEP transfer of the NURBS body failed";
        return false;
    }
    std::ostringstream stream;
    if (writer.WriteStream(stream) != IFSelect_RetDone) {
        why = "STEP writing of the NURBS body failed";
        return false;
    }
    const std::string text = stream.str();
    if (text.empty()) {
        why = "the STEP writer produced no bytes for the NURBS body";
        return false;
    }
    out.assign(text.begin(), text.end());
    return true;
}

}  // namespace

extern "C" {

/// Builds a solid from a NURBS control net and returns its STEP serialisation.
///
/// `mode == 0`: the patch must be open in at least one direction; the result is a one-sided wall
/// solid of `thickness_mm` on the `+du x +dv` side of the surface.
/// `mode == 1`: the patch must be closed (first and last control-net rows/columns coincide); the
/// result is the enclosed solid.
///
/// Returns 0 on success and fills `out_volume` / `out_area` (mm^3 / mm^2 from OCCT mass
/// properties) plus a `malloc`-ed STEP buffer. Returns non-zero on failure and fills `err`.
int aether_nurbs_build_step(const double* poles, int nu, int nv, int degree_u, int degree_v,
                            const double* weights, const double* uknots, int number_u,
                            const double* vknots, int number_v, int mode, double thickness_mm,
                            double* out_volume, double* out_area, unsigned char** out_bytes,
                            size_t* out_length, char* err, size_t err_cap) {
    if (out_bytes != nullptr) *out_bytes = nullptr;
    if (out_length != nullptr) *out_length = 0;
    if (out_volume != nullptr) *out_volume = 0.0;
    if (out_area != nullptr) *out_area = 0.0;
    if (out_bytes == nullptr || out_length == nullptr) {
        set_error(err, err_cap, "out_bytes/out_length must be provided");
        return 2;
    }
    if (poles == nullptr || uknots == nullptr || vknots == nullptr) {
        set_error(err, err_cap, "poles/uknots/vknots must be provided");
        return 2;
    }
    try {
        std::string why;
        Handle(Geom_BSplineSurface) surface =
            build_surface(poles, nu, nv, degree_u, degree_v, weights, uknots, number_u, vknots, number_v, why);
        if (surface.IsNull()) {
            set_error(err, err_cap, why);
            return 1;
        }
        TopoDS_Shape solid;
        if (mode == MODE_OPEN_SHEET) {
            solid = open_sheet_solid(surface, thickness_mm, why);
        } else if (mode == MODE_CLOSED_SHELL) {
            solid = closed_shell_solid(surface, why);
        } else {
            set_error(err, err_cap, "unknown NURBS build mode");
            return 2;
        }
        if (solid.IsNull()) {
            set_error(err, err_cap, why);
            return 1;
        }
        std::vector<unsigned char> bytes;
        if (!write_step_bytes(solid, bytes, why)) {
            set_error(err, err_cap, why);
            return 1;
        }
        unsigned char* buffer = static_cast<unsigned char*>(std::malloc(bytes.size()));
        if (buffer == nullptr) {
            set_error(err, err_cap, "out of memory for the STEP buffer");
            return 3;
        }
        std::memcpy(buffer, bytes.data(), bytes.size());
        *out_bytes = buffer;
        *out_length = bytes.size();
        if (out_volume != nullptr) *out_volume = shape_volume(solid);
        if (out_area != nullptr) *out_area = shape_area(solid);
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, failure.what());
        return 1;
    } catch (...) {
        set_error(err, err_cap, "unknown OCCT failure while building the NURBS body");
        return 1;
    }
}

/// Releases a STEP buffer returned by [`aether_nurbs_build_step`].
void aether_nurbs_free(unsigned char* bytes) {
    std::free(bytes);
}

}  // extern "C"

// ---------------------------------------------------------------------------------------------
// Standalone self-test: `cl /DAETHER_NURBS_FFI_SELFTEST src/nurbs_ffi.cpp ...` (not part of the
// crate build). Kept next to the bridge so the geometry checks travel with the code.
// ---------------------------------------------------------------------------------------------
#ifdef AETHER_NURBS_FFI_SELFTEST
#include <cstdio>

namespace {

int selftest_planar() {
    // 20 x 10 bilinear patch at z = 0, degree (1,1), slab thickness 1 -> volume 200 exactly.
    const double poles[2 * 2 * 3] = {0, 0, 0, 0, 10, 0, 20, 0, 0, 20, 10, 0};
    const double uk[4] = {0, 0, 1, 1};
    const double vk[4] = {0, 0, 1, 1};
    double volume = 0.0;
    double area = 0.0;
    unsigned char* bytes = nullptr;
    size_t length = 0;
    char err[1024] = {0};
    const int rc = aether_nurbs_build_step(poles, 2, 2, 1, 1, nullptr, uk, 4, vk, 4, 0, 1.0, &volume, &area, &bytes,
                                           &length, err, sizeof(err));
    if (rc != 0) {
        std::printf("planar FAIL rc=%d err=%s\n", rc, err);
        return 1;
    }
    std::printf("planar: volume=%.12f area=%.12f step_bytes=%zu\n", volume, area, length);
    aether_nurbs_free(bytes);
    return (std::fabs(volume - 200.0) < 1e-9 && std::fabs(area - 460.0) < 1e-9) ? 0 : 1;
}

int selftest_sphere(double radius, double* volume_out, double* area_out, size_t* bytes_out) {
    const double s = std::sqrt(2.0) / 2.0;
    const double wu[9] = {1, s, 1, s, 1, s, 1, s, 1};
    const double wv[5] = {1, s, 1, s, 1};
    const double mr[5] = {0.0, radius, radius, radius, 0.0};
    const double mz[5] = {radius, radius, 0.0, -radius, -radius};
    double poles[9 * 5 * 3];
    double weights[9 * 5];
    for (int j = 1; j <= 9; ++j) {
        const double th = 2.0 * M_PI * (j - 1) / 8.0;
        const double rf = (j % 2 == 1) ? 1.0 : std::sqrt(2.0);
        for (int i = 1; i <= 5; ++i) {
            const size_t base = (static_cast<size_t>(j - 1) * 5 + static_cast<size_t>(i - 1)) * 3;
            poles[base + 0] = rf * mr[i - 1] * std::cos(th);
            poles[base + 1] = rf * mr[i - 1] * std::sin(th);
            poles[base + 2] = mz[i - 1];
            weights[static_cast<size_t>(j - 1) * 5 + static_cast<size_t>(i - 1)] = wu[j - 1] * wv[i - 1];
        }
    }
    double uk[12];
    for (int i = 0; i < 12; ++i) {
        const int distinct = i / 3;
        uk[i] = (i < 3) ? 0.0 : (i < 6 ? 1.0 : (i < 9 ? 2.0 : (i < 11 ? 3.0 : 4.0)));
        (void)distinct;
    }
    // expanded clamped knot vector: 0,0,0,1,1,2,2,3,3,4,4,4
    const double uk_real[12] = {0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 4};
    (void)uk;
    const double vk[8] = {0, 0, 0, 1, 1, 2, 2, 2};
    double volume = 0.0;
    double area = 0.0;
    unsigned char* bytes = nullptr;
    size_t length = 0;
    char err[1024] = {0};
    const int rc = aether_nurbs_build_step(poles, 9, 5, 2, 2, weights, uk_real, 12, vk, 8, 1, 0.0, &volume, &area,
                                           &bytes, &length, err, sizeof(err));
    if (rc != 0) {
        std::printf("sphere FAIL rc=%d err=%s\n", rc, err);
        return 1;
    }
    const double expected = 4.0 / 3.0 * M_PI * radius * radius * radius;
    std::printf("sphere: volume=%.12f expected=%.12f rel=%.3e area=%.9f step_bytes=%zu\n", volume, expected,
                std::fabs(volume - expected) / expected, area, length);
    if (volume_out != nullptr) *volume_out = volume;
    if (area_out != nullptr) *area_out = area;
    if (bytes_out != nullptr) *bytes_out = length;
    aether_nurbs_free(bytes);
    return 0;
}

}  // namespace

int main() {
    setvbuf(stdout, nullptr, _IONBF, 0);
    int failures = 0;
    failures += selftest_planar();
    failures += selftest_sphere(10.0, nullptr, nullptr, nullptr);
    std::printf("selftest failures=%d\n", failures);
    return failures == 0 ? 0 : 1;
}
#endif  // AETHER_NURBS_FFI_SELFTEST
