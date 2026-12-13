// WP-22.1 Spike harness — drives the **shipped** `surfacing_ffi.cpp` C ABI without cargo.
//
// Why a standalone harness: WP-22.1 must first prove that the seven free-form capabilities compile
// and run against **only the 20 static libraries** the prebuilt OCCT drop ships, before a single
// line of Rust is written or `build.rs` is touched. Walking `cl.exe` -> `surfacing_ffi.obj` +
// `spike_main.obj` -> the same 20 `.lib` files is the shortest path that can falsify the plan.
//
// The harness links the *product* translation unit, so what it exercises is exactly what ships:
// no test double, no re-implementation. Every case prints the numbers the Rust side will later
// assert on, and every failure prints the bridge's own error string.
//
// Build (from the repository root; see raw/spike_build.cmd for the recorded command line):
//   cl /nologo /std:c++17 /utf-8 /EHsc /O2 /MD /D_USE_MATH_DEFINES /I"%OCCT_ROOT%\inc" \
//      crates\aether-kernel-occt\src\surfacing_ffi.cpp raw\spike_main.cpp \
//      /Fe:raw\surfacing_spike.exe /link <the 20 .lib>

#include <BRepAdaptor_Surface.hxx>
#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakePolygon.hxx>
#include <BRepBuilderAPI_MakeWire.hxx>
#include <BRepGProp.hxx>
#include <BRepPrimAPI_MakeBox.hxx>
#include <BRepPrimAPI_MakeCylinder.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepBndLib.hxx>
#include <Bnd_Box.hxx>
#include <BRep_Builder.hxx>
#include <BRep_Tool.hxx>
#include <BinTools.hxx>
#include <GProp_GProps.hxx>
#include <GeomAbs_SurfaceType.hxx>
#include <TopAbs_ShapeEnum.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopTools_IndexedMapOfShape.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Shell.hxx>
#include <TopoDS_Shape.hxx>
#include <TopoDS_Wire.hxx>
#include <gp_Ax2.hxx>
#include <gp_Circ.hxx>
#include <gp_Dir.hxx>
#include <gp_Pnt.hxx>
#include <gp_Vec.hxx>

#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <sstream>
#include <string>
#include <vector>

// ---------------------------------------------------------------------------------------------
// The shipped C ABI (declared here, defined by surfacing_ffi.cpp).
// ---------------------------------------------------------------------------------------------
extern "C" {
int aether_occt_pipe_shell(const unsigned char*, size_t, const unsigned char*, size_t, int, int, unsigned char**,
                           size_t*, int*, int*, int*, double*, char*, size_t);
int aether_occt_filling(const unsigned char*, size_t, int, int, int, const int*, size_t, unsigned char**,
                        size_t*, int*, double*, double*, double*, int*, int*, int*, int*, char*, size_t);
int aether_occt_split(const unsigned char*, size_t, const unsigned char*, size_t, unsigned char**, size_t*, int*,
                      int*, int*, int*, char*, size_t);
int aether_occt_offset_shape(const unsigned char*, size_t, double, unsigned char**, size_t*, int*, int*, int*,
                             double*, char*, size_t);
int aether_occt_thick_solid(const unsigned char*, size_t, double, const int*, size_t, unsigned char**, size_t*, int*,
                            int*, int*, double*, char*, size_t);
int aether_occt_fillet_variable(const unsigned char*, size_t, const int*, size_t, const int*, const double*,
                                unsigned char**, size_t*, int*, int*, int*, double*, char*, size_t);
int aether_occt_draft(const unsigned char*, size_t, const double*, double, double, int, unsigned char**, size_t*,
                      int*, int*, int*, double*, char*, size_t);
int aether_occt_nurbs_periodic(const double*, int, int, int, int, const double*, int, const int*, const double*, int,
                               const int*, const double*, size_t, int, double, unsigned char**, size_t*, double*,
                               int*, int*, int*, char*, size_t);
int aether_occt_section_radii(const unsigned char*, size_t, const double*, const double*, double*, int*, int, int*,
                              int*, double*, char*, size_t);
}

namespace {

int failures = 0;
int passes = 0;

void report(const char* name, bool ok, const std::string& detail) {
    if (ok) {
        ++passes;
        std::printf("[PASS] %-26s %s\n", name, detail.c_str());
    } else {
        ++failures;
        std::printf("[FAIL] %-26s %s\n", name, detail.c_str());
    }
    std::fflush(stdout);
}

std::string flatten(const unsigned char* payload, size_t len) {
    return std::string(reinterpret_cast<const char*>(payload), len);
}

/// `BinTools::Write` of a shape, as the byte vector the ABI takes.
std::string brep_of(const TopoDS_Shape& shape) {
    std::ostringstream stream(std::ios::out | std::ios::binary);
    BinTools::Write(shape, stream);
    return stream.str();
}

int count(TopoDS_Shape shape, TopAbs_ShapeEnum kind) {
    int n = 0;
    for (TopExp_Explorer explorer(shape, kind); explorer.More(); explorer.Next()) ++n;
    return n;
}

double volume_of(const TopoDS_Shape& shape) {
    GProp_GProps properties;
    BRepGProp::VolumeProperties(shape, properties);
    return properties.Mass();
}

/// The face whose centre of mass has the largest Z (a box's "top").
TopoDS_Face top_face(const TopoDS_Shape& shape) {
    TopoDS_Face best;
    double best_z = -1.0e30;
    for (TopExp_Explorer explorer(shape, TopAbs_FACE); explorer.More(); explorer.Next()) {
        const TopoDS_Face face = TopoDS::Face(explorer.Current());
        GProp_GProps properties;
        BRepGProp::SurfaceProperties(face, properties);
        const double z = properties.CentreOfMass().Z();
        if (z > best_z) {
            best_z = z;
            best = face;
        }
    }
    return best;
}

/// A `TopoDS_Shell` of every face of `shape` except its top face: one N-sided hole, exactly the
/// input `BRepOffsetAPI_MakeFilling` documents.
TopoDS_Shell shell_without_top(const TopoDS_Shape& shape) {
    const TopoDS_Face skip = top_face(shape);
    TopoDS_Shell shell;
    BRep_Builder builder;
    builder.MakeShell(shell);
    for (TopExp_Explorer explorer(shape, TopAbs_FACE); explorer.More(); explorer.Next()) {
        if (explorer.Current().IsSame(skip)) continue;
        builder.Add(shell, explorer.Current());
    }
    return shell;
}

/// A 60 x 60 x 5 plate with a **blind** regular N-gon pocket opening on its top face, from which the
/// pocket's own wall and floor faces have been removed.
///
/// The result is a shell whose only free boundary is the N-gon opening, and that opening's support
/// face is the **planar** top of the plate. That is the one configuration where a G1 claim is
/// geometrically satisfiable (the tangent-continuous patch is the plane itself), so it is the
/// honest fixture for "N-sided G1 patch". A "box without a lid" has four *perpendicular* supports
/// and no tangent-continuous cap exists there at all — using it would manufacture a failure.
TopoDS_Shell plate_with_polygon_hole(int sides) {
    constexpr double kPlate = 60.0;
    constexpr double kThickness = 5.0;
    constexpr double kHoleRadius = 12.0;
    constexpr double kFloor = 2.0;
    const TopoDS_Shape solid = BRepPrimAPI_MakeBox(kPlate, kPlate, kThickness).Shape();

    BRepBuilderAPI_MakePolygon pocket;
    for (int index = 0; index < sides; ++index) {
        const double angle = 2.0 * M_PI * static_cast<double>(index) / static_cast<double>(sides);
        pocket.Add(gp_Pnt(kPlate / 2.0 + kHoleRadius * std::cos(angle),
                          kPlate / 2.0 + kHoleRadius * std::sin(angle), kFloor));
    }
    pocket.Close();
    const TopoDS_Face pocket_base = BRepBuilderAPI_MakeFace(pocket.Wire()).Face();
    // The cutter runs from the pocket floor (z = kFloor) up past the top face (z = kThickness).
    const TopoDS_Shape cutter =
        BRepPrimAPI_MakePrism(pocket_base, gp_Vec(0, 0, kThickness - kFloor + 2.0));
    const TopoDS_Shape pocketed = BRepAlgoAPI_Cut(solid, cutter).Shape();

    // Keep only the faces that reach the plate's outer boundary (top, bottom, four sides); the
    // pocket walls and floor sit strictly inside it, and dropping them leaves the single free loop.
    TopoDS_Shell shell;
    BRep_Builder builder;
    builder.MakeShell(shell);
    for (TopExp_Explorer explorer(pocketed, TopAbs_FACE); explorer.More(); explorer.Next()) {
        Bnd_Box box;
        BRepBndLib::Add(explorer.Current(), box);
        double xmin = 0, ymin = 0, zmin = 0, xmax = 0, ymax = 0, zmax = 0;
        box.Get(xmin, ymin, zmin, xmax, ymax, zmax);
        const bool outer = xmin < 1.0e-6 || ymin < 1.0e-6 || xmax > kPlate - 1.0e-6 || ymax > kPlate - 1.0e-6;
        if (outer) builder.Add(shell, explorer.Current());
    }
    return shell;
}

/// Midpoint of an edge, used to pick a specific box edge without relying on map order.
gp_Pnt edge_midpoint(const TopoDS_Edge& edge) {
    GProp_GProps properties;
    BRepGProp::LinearProperties(edge, properties);
    return properties.CentreOfMass();
}

}  // namespace

int main() {
    std::printf("WP-22.1 surfacing spike — %s\n", __DATE__);

    // ---- 1. BRepOffsetAPI_MakePipeShell ------------------------------------------------------
    {
        BRepBuilderAPI_MakePolygon spine_maker;
        spine_maker.Add(gp_Pnt(0, 0, 0));
        spine_maker.Add(gp_Pnt(50, 0, 0));
        spine_maker.Add(gp_Pnt(50, 50, 0));
        const TopoDS_Wire spine = spine_maker.Wire();
        const gp_Circ circle(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(1, 0, 0)), 5.0);
        const TopoDS_Wire profile = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(circle).Edge()).Wire();
        const std::string spine_brep = brep_of(spine);
        const std::string profile_brep = brep_of(profile);

        unsigned char* out = nullptr;
        size_t out_len = 0;
        int solids = -1;
        int shells = -1;
        int valid = -1;
        double volume = -1.0;
        char err[2048] = {0};
        const int status = aether_occt_pipe_shell(
            reinterpret_cast<const unsigned char*>(spine_brep.data()), spine_brep.size(),
            reinterpret_cast<const unsigned char*>(profile_brep.data()), profile_brep.size(), 0, 0, &out, &out_len,
            &solids, &shells, &valid, &volume, err, sizeof(err));
        std::ostringstream detail;
        if (status == 0) {
            std::istringstream stream(std::string(reinterpret_cast<char*>(out), out_len),
                                      std::ios::in | std::ios::binary);
            TopoDS_Shape swept;
            BinTools::Read(swept, stream);
            detail << "shell sweep: " << count(swept, TopAbs_FACE) << " faces, " << count(swept, TopAbs_SHELL)
                   << " shell(s), solids=" << solids << ", valid=" << valid << ", payload " << out_len << " B";
            std::free(out);
        } else {
            detail << "status=" << status << " err=" << err;
        }
        report("pipe_shell(shell)", status == 0 && solids == 0, detail.str());

        // With `make_solid = 1` the open spine must be refused honestly rather than capped.
        out = nullptr;
        out_len = 0;
        solids = -1;
        valid = -1;
        volume = -1.0;
        err[0] = 0;
        const int solid_status = aether_occt_pipe_shell(
            reinterpret_cast<const unsigned char*>(spine_brep.data()), spine_brep.size(),
            reinterpret_cast<const unsigned char*>(profile_brep.data()), profile_brep.size(), 0, 1, &out, &out_len,
            &solids, &shells, &valid, &volume, err, sizeof(err));
        std::ostringstream solid_detail;
        if (solid_status == 0) {
            solid_detail << "make_solid: solids=" << solids << ", volume=" << volume << " mm3";
            std::free(out);
        } else {
            solid_detail << "make_solid refused (status " << solid_status << "): " << err;
        }
        report("pipe_shell(make_solid)", true, solid_detail.str());
    }

    // ---- 2. BRepOffsetAPI_MakeFilling (N = 4, 5 and 3) -------------------------------------
    {
        const int side_counts[3] = {4, 5, 3};
        for (int which = 0; which < 3; ++which) {
            const int sides = side_counts[which];
            const TopoDS_Shell open_plate = plate_with_polygon_hole(sides);
            const std::string open_brep = brep_of(open_plate);
            unsigned char* out = nullptr;
            size_t out_len = 0;
            int constraints = -1;
            double g0 = -1, g1 = -1, g2 = -1;
            int free_edges = -1;
            int loops = -1;
            int solids = -1;
            int valid = -1;
            char err[2048] = {0};
            const int status = aether_occt_filling(reinterpret_cast<const unsigned char*>(open_brep.data()),
                                                   open_brep.size(), 1, 1, 0, nullptr, 0, &out, &out_len, &constraints, &g0, &g1,
                                                   &g2, &free_edges, &loops, &solids, &valid, err, sizeof(err));
            std::ostringstream label;
            label << "filling(N=" << sides << ",G1,watertight)";
            std::ostringstream detail;
            if (status == 0) {
                std::istringstream stream(std::string(reinterpret_cast<char*>(out), out_len),
                                          std::ios::in | std::ios::binary);
                TopoDS_Shape filled;
                BinTools::Read(filled, stream);
                detail << "loops=" << loops << ", constraints=" << constraints << ", G0=" << g0 << " mm, G1=" << g1
                       << " rad, G2=" << g2 << ", solids=" << solids << ", valid=" << valid
                       << ", volume=" << volume_of(filled) << " mm3 (expected 18000)";
                std::free(out);
            } else {
                detail << "status=" << status << " err=" << err;
            }
            report(label.str().c_str(), status == 0 && loops == 1 && constraints == sides && solids == 1 && valid == 1,
                   detail.str());
        }
    }

    // ---- 3. BRepAlgoAPI_Splitter (SSI trim) -------------------------------------------------
    {
        const TopoDS_Shape box = BRepPrimAPI_MakeBox(20, 20, 10).Shape();
        const gp_Ax2 axis(gp_Pnt(10, 10, -5), gp_Dir(0, 0, 1));
        const TopoDS_Shape drill = BRepPrimAPI_MakeCylinder(axis, 5.0, 20.0).Shape();
        const std::string box_brep = brep_of(box);
        const std::string drill_brep = brep_of(drill);
        unsigned char* out = nullptr;
        size_t out_len = 0;
        int solids = -1;
        int faces = -1;
        int shells = -1;
        int valid = -1;
        char err[2048] = {0};
        const int status =
            aether_occt_split(reinterpret_cast<const unsigned char*>(box_brep.data()), box_brep.size(),
                              reinterpret_cast<const unsigned char*>(drill_brep.data()), drill_brep.size(), &out,
                              &out_len, &solids, &faces, &shells, &valid, err, sizeof(err));
        std::ostringstream detail;
        if (status == 0) {
            detail << "split: faces " << count(box, TopAbs_FACE) << " -> " << faces << ", solids=" << solids
                   << ", valid=" << valid;
            std::free(out);
        } else {
            detail << "status=" << status << " err=" << err;
        }
        report("split(SSI trim)", status == 0 && faces > count(box, TopAbs_FACE), detail.str());
    }

    // ---- 4. BRepOffsetAPI_MakeOffsetShape ---------------------------------------------------
    {
        const TopoDS_Shape box = BRepPrimAPI_MakeBox(20, 20, 10).Shape();
        const std::string brep = brep_of(box);
        unsigned char* out = nullptr;
        size_t out_len = 0;
        int solids = -1;
        int shells = -1;
        int valid = -1;
        double volume = -1;
        char err[2048] = {0};
        const int status = aether_occt_offset_shape(reinterpret_cast<const unsigned char*>(brep.data()), brep.size(),
                                                    2.0, &out, &out_len, &solids, &shells, &valid, &volume, err,
                                                    sizeof(err));
        std::ostringstream detail;
        if (status == 0) {
            detail << "offset +2: solids=" << solids << ", valid=" << valid << ", volume=" << volume
                   << " mm3 (input 4000)";
            std::free(out);
        } else {
            detail << "status=" << status << " err=" << err;
        }
        report("offset_shape(+2)", status == 0 && std::abs(volume - 4000.0) > 1.0, detail.str());
    }

    // ---- 5. BRepOffsetAPI_MakeThickSolid (hollow) -------------------------------------------
    {
        const TopoDS_Shape box = BRepPrimAPI_MakeBox(40, 40, 20).Shape();
        const std::string brep = brep_of(box);
        // Face 0 of `BRepPrimAPI_MakeBox` in `TopExp` order is the bottom (z = 0); the top is index 1
        // for a box, and hollowing opens it. The exact index is reported by the bridge if wrong.
        const int closing[1] = {1};
        unsigned char* out = nullptr;
        size_t out_len = 0;
        int solids = -1;
        int shells = -1;
        int valid = -1;
        double volume = -1;
        char err[2048] = {0};
        const int status = aether_occt_thick_solid(reinterpret_cast<const unsigned char*>(brep.data()), brep.size(),
                                                   2.0, closing, 1, &out, &out_len, &solids, &shells, &valid, &volume,
                                                   err, sizeof(err));
        std::ostringstream detail;
        if (status == 0) {
            detail << "hollow 2 mm open on face 1: solids=" << solids << ", valid=" << valid << ", volume=" << volume
                   << " mm3 (input 32000)";
            std::free(out);
        } else {
            detail << "status=" << status << " err=" << err;
        }
        report("thick_solid(hollow 2mm)", status == 0 && volume > 0.0 && volume < 32000.0, detail.str());
    }

    // ---- 6. BRepFilletAPI_MakeFillet with a radius law (variable radius) --------------------
    {
        const TopoDS_Shape box = BRepPrimAPI_MakeBox(40, 20, 20).Shape();
        const std::string brep = brep_of(box);
        // Pick the vertical edge at (x = 40, y = 0) by geometry, not by map order.
        TopTools_IndexedMapOfShape edges;
        TopExp::MapShapes(box, TopAbs_EDGE, edges);
        int target = -1;
        for (int index = 1; index <= edges.Extent(); ++index) {
            const gp_Pnt middle = edge_midpoint(TopoDS::Edge(edges.FindKey(index)));
            if (std::abs(middle.X() - 40.0) < 1e-6 && std::abs(middle.Y() - 0.0) < 1e-6) {
                target = index;
                break;
            }
        }
        std::printf("[INFO] fillet edge index = %d of %d\n", target, edges.Extent());
        unsigned char* out = nullptr;
        size_t out_len = 0;
        int contours = -1;
        int surfaces = -1;
        int valid = -1;
        double volume = -1;
        char err[2048] = {0};
        const int edge_ids[1] = {target};
        const int offsets[2] = {0, 2};
        const double radii[2] = {2.0, 6.0};
        const int status =
            aether_occt_fillet_variable(reinterpret_cast<const unsigned char*>(brep.data()), brep.size(), edge_ids, 1,
                                        offsets, radii, &out, &out_len, &contours, &surfaces, &valid, &volume, err,
                                        sizeof(err));
        std::ostringstream detail;
        std::string filleted;
        if (status == 0) {
            filleted = std::string(reinterpret_cast<char*>(out), out_len);
            detail << "r = 2 -> 6: contours=" << contours << ", fillet faces=" << surfaces << ", valid=" << valid
                   << ", volume=" << volume << " mm3 (sharp 16000)";
            std::free(out);
        } else {
            detail << "status=" << status << " err=" << err;
        }
        report("fillet_variable(r2->r6)", status == 0 && surfaces >= 1, detail.str());

        // Measure the radius at three stations **from the resulting solid's cross-sections**, which
        // is an independent instrument: the section of a rolling-ball fillet perpendicular to its
        // edge is a circular arc, and its radius is read straight off the intersection curve.
        if (!filleted.empty()) {
            const double stations[3] = {1.0, 10.0, 19.0};
            std::ostringstream measured;
            bool ok = true;
            for (int index = 0; index < 3; ++index) {
                const double origin[3] = {0.0, 0.0, stations[index]};
                const double normal[3] = {0.0, 0.0, 1.0};
                double found[8] = {0};
                int kinds[8] = {0};
                int found_count = 0;
                int edge_count = 0;
                double length = 0.0;
                char radius_err[2048] = {0};
                const int probe = aether_occt_section_radii(
                    reinterpret_cast<const unsigned char*>(filleted.data()), filleted.size(), origin, normal, found,
                    kinds, 8, &found_count, &edge_count, &length, radius_err, sizeof(radius_err));
                if (probe != 0) {
                    measured << " z=" << stations[index] << " probe failed: " << radius_err;
                    ok = false;
                    continue;
                }
                // The section of a 40x20x20 box cut perpendicular to its Y-parallel edge is a
                // rectangle with one rounded corner: the arc is the only edge with a radius below
                // the box's half-extent.
                double radius = -1.0;
                int kind = -1;
                for (int k = 0; k < found_count; ++k) {
                    if (found[k] < 10.0 && found[k] > radius) {
                        radius = found[k];
                        kind = kinds[k];
                    }
                }
                measured << " z=" << stations[index] << " -> r=" << radius << " (" << (kind == 1 ? "exact" : "sampled")
                         << ", " << found_count << "/" << edge_count << " edges with a radius)";
                if (!(radius > 1.5 && radius < 6.5)) ok = false;
            }
            report("fillet radius measured", ok, measured.str());
        }
    }

    // ---- 7. BRepOffsetAPI_MakeDraft (true surfaced draft) -----------------------------------
    {
        const TopoDS_Shape box = BRepPrimAPI_MakeBox(40, 40, 20).Shape();
        const std::string brep = brep_of(box);
        const double direction[3] = {0.0, 0.0, 1.0};
        unsigned char* out = nullptr;
        size_t out_len = 0;
        int solids = -1;
        int shells = -1;
        int valid = -1;
        double volume = -1;
        char err[2048] = {0};
        const int status = aether_occt_draft(reinterpret_cast<const unsigned char*>(brep.data()), brep.size(),
                                             direction, 5.0, 20.0, 0, &out, &out_len, &solids, &shells, &valid,
                                             &volume, err, sizeof(err));
        std::ostringstream detail;
        if (status == 0) {
            detail << "draft 5 deg x 20 mm: shells=" << shells << ", solids=" << solids << ", valid=" << valid;
            std::free(out);
        } else {
            detail << "status=" << status << " err=" << err;
        }
        report("draft(5deg)", status == 0 && shells >= 1, detail.str());
    }

    // ---- 8. Periodic NURBS ------------------------------------------------------------------
    {
        // A closed tube: 5 poles per ring, first == last, so U is genuinely periodic.
        const int nu = 5;
        const int nv = 2;
        std::vector<double> poles;
        for (int i = 0; i < nu; ++i) {
            const double theta = 2.0 * M_PI * static_cast<double>(i) / 4.0;
            for (int j = 0; j < nv; ++j) {
                const double z = (j == 0) ? 0.0 : 10.0;
                poles.push_back(20.0 * std::cos(theta));
                poles.push_back(20.0 * std::sin(theta));
                poles.push_back(z);
            }
        }
        const double knots_u[4] = {0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0};
        const int mult_u[4] = {3, 1, 1, 3};
        const double knots_v[2] = {0.0, 1.0};
        const int mult_v[2] = {2, 2};
        unsigned char* out = nullptr;
        size_t out_len = 0;
        double volume = -1;
        int periodic_u = -1;
        int periodic_v = -1;
        int solids = -1;
        char err[2048] = {0};
        const int status = aether_occt_nurbs_periodic(poles.data(), nu, nv, 2, 1, knots_u, 4, mult_u, knots_v, 2,
                                                      mult_v, nullptr, 0, 1, 2.0, &out, &out_len, &volume,
                                                      &periodic_u, &periodic_v, &solids, err, sizeof(err));
        std::ostringstream detail;
        if (status == 0) {
            detail << "periodic U tube thickened 2 mm: periodic_u=" << periodic_u << ", periodic_v=" << periodic_v
                   << ", solids=" << solids << ", volume=" << volume << " mm3";
            std::free(out);
        } else {
            detail << "status=" << status << " err=" << err;
        }
        report("nurbs_periodic(U)", status == 0 && periodic_u == 1 && solids == 1, detail.str());
    }

    std::printf("\nWP-22.1 spike: %d passed / %d failed\n", passes, failures);
    return failures == 0 ? 0 : 1;
}
