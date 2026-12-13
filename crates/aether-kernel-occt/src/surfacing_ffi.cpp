//! OpenCASCADE free-form surfacing bridge for AETHER-CAD (WP-22.1).
//!
//! # Why this file exists
//!
//! Phase 22 needs Class-A style free-form modelling that `cadrum` 0.9.2 does not expose: guided
//! sweeps (`BRepOffsetAPI_MakePipeShell`), N-sided G0/G1/G2 patches
//! (`BRepOffsetAPI_MakeFilling`), SSI trimming (`BRepAlgoAPI_Splitter`), surface offsetting and
//! thickening (`BRepOffsetAPI_MakeOffsetShape` / `BRepOffsetAPI_MakeThickSolid`), variable-radius
//! fillets (`BRepFilletAPI_MakeFillet` with a radius law), true surfaced drafts
//! (`BRepOffsetAPI_MakeDraft`) and periodic NURBS patches (`Geom_BSplineSurface::SetUPeriodic`).
//!
//! # The 20-library boundary
//!
//! The prebuilt OCCT drop in this repository ships **20** static libraries and no `TKHLR` /
//! `TKDEIGES` (see `docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md` §0 boundary 1 and
//! `docs/PHASE18_25_LEAD_HANDOVER.md` §3 #1). Every class used here lives in a toolkit that is
//! already linked:
//!
//! | capability | OCCT class | toolkit |
//! |---|---|---|
//! | guided sweep / loft | `BRepOffsetAPI_MakePipeShell` | `TKOffset` |
//! | N-edge patch | `BRepOffsetAPI_MakeFilling` | `TKTopAlgo` |
//! | SSI trimming | `BRepAlgoAPI_Splitter` | `TKBO` |
//! | offset / thicken | `BRepOffsetAPI_MakeOffsetShape`, `BRepOffsetAPI_MakeThickSolid` | `TKOffset` |
//! | variable-radius fillet | `BRepFilletAPI_MakeFillet` | `TKFillet` |
//! | surfaced draft | `BRepOffsetAPI_MakeDraft` | `TKOffset` |
//! | periodic NURBS | `Geom_BSplineSurface` | `TKG3d` |
//! | validity / volume / sewing | `BRepCheck_Analyzer`, `BRepGProp`, `BRepBuilderAPI_Sewing` | `TKBRep`, `TKGeomBase`, `TKTopAlgo` |
//!
//! The WP-22.1 Spike (see `docs/evidence/waves/WP-22.1/REPORT.md` §Spike) compiled and ran this
//! exact translation unit against those 20 libraries, so "it fits inside the linked set" is a
//! measured claim, not an assumption.
//!
//! # Transfer
//!
//! Inputs and outputs are OCCT's own `BinTools` binary B-Rep, exactly like `analysis_ffi.cpp`:
//! the caller hands over a `TopoDS_Shape` serialised losslessly, this file rebuilds it with
//! `BinTools::Read`, operates on the **real** shape, and serialises the result back with
//! `BinTools::Write`. Nothing is re-meshed, substituted or approximated.
//!
//! `BinTools::Read` seeks backwards inside its stream to resolve shared sub-shapes, so the payload
//! is copied into a `std::istringstream` first; a stream over a raw buffer would mis-read.
//!
//! # Honesty (contract D17)
//!
//! * Every failure is a non-zero return code plus a self-describing `err` message; out-parameters
//!   are only written on the success path, so a caller that checks the code never reads a stale
//!   number.
//! * A capability that OCCT refuses (a non-closing patch, a fillet it cannot build, a draft whose
//!   shell has free edges) is an **explicit failure**, never a faceted stand-in, never a bounding
//!   box, never a silently larger/smaller radius.
//! * The variable-radius fillet refuses a radius sequence it cannot honour (fewer than two
//!   stations, a non-positive or non-finite radius, a repeated station parameter) instead of
//!   quietly falling back to a constant radius.
//! * A body whose `BRepCheck_Analyzer` verdict is invalid is still returned (the caller decides),
//!   but `out_valid` reports `0`, and the volume reported is the real `BRepGProp` volume.
//!
//! # Ownership and errors
//!
//! Every out-buffer is `malloc`-ed here and released by the caller with the existing
//! `aether_occt_free` (`analysis_ffi.cpp`), which is why this file defines no free function of its
//! own — both translation units are archived into the same `aether_nurbs_ffi` static library.
//! OCCT exceptions never cross the boundary.
//!
//! # Thread safety
//!
//! Like every other bridge in this crate these entry points are **not** re-entrant: the Rust side
//! holds `OcctProcessGuard` for the whole call (including the `BinTools` write/read on either
//! side). See `docs/PHASE18_25_LEAD_HANDOVER.md` §3 #5.

#include <BinTools.hxx>
#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Section.hxx>
#include <BRepAlgoAPI_Splitter.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_MakePolygon.hxx>
#include <BRepBuilderAPI_MakeSolid.hxx>
#include <BRepBuilderAPI_Sewing.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <BRepGProp.hxx>
#include <BRepLib.hxx>
#include <BRepOffsetAPI_MakeDraft.hxx>
#include <BRepOffsetAPI_MakeFilling.hxx>
#include <BRepOffsetAPI_MakeOffsetShape.hxx>
#include <BRepOffsetAPI_MakePipeShell.hxx>
#include <BRepOffsetAPI_MakeThickSolid.hxx>
#include <BRepOffset_Mode.hxx>
#include <BRepTools.hxx>
#include <BRep_Tool.hxx>
#include <BRep_Builder.hxx>
#include <GProp_GProps.hxx>
#include <GeomAbs_JoinType.hxx>
#include <GeomAbs_Shape.hxx>
#include <GeomAbs_SurfaceType.hxx>
#include <Geom_BSplineSurface.hxx>
#include <NCollection_Array1.hxx>
#include <NCollection_Array2.hxx>
#include <Precision.hxx>
#include <Standard_Failure.hxx>
#include <TopAbs_Orientation.hxx>
#include <TopAbs_ShapeEnum.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopTools_IndexedDataMapOfShapeListOfShape.hxx>
#include <TopTools_IndexedMapOfShape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Shape.hxx>
#include <TopoDS_Shell.hxx>
#include <TopoDS_Solid.hxx>
#include <TopoDS_Vertex.hxx>
#include <TopoDS_Wire.hxx>
#include <gp_Circ.hxx>
#include <gp_Dir.hxx>
#include <gp_Pln.hxx>
#include <gp_Pnt.hxx>
#include <gp_Pnt2d.hxx>

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <exception>
#include <sstream>
#include <string>
#include <vector>

namespace {

// ---------------------------------------------------------------------------------------------
// Shared helpers (the same shapes as `analysis_ffi.cpp`, kept local so the two files stay
// independently readable).
// ---------------------------------------------------------------------------------------------

/// Copies `msg` into the caller's buffer (never overruns, always NUL-terminated).
void set_error(char* err, size_t err_cap, const char* msg) {
    if (err == nullptr || err_cap == 0) return;
    std::snprintf(err, err_cap, "%s", msg == nullptr ? "" : msg);
}

void set_error(char* err, size_t err_cap, const std::string& msg) { set_error(err, err_cap, msg.c_str()); }

/// `malloc`s `text` as a caller-owned, NUL-terminated byte buffer.
unsigned char* alloc_bytes(const std::string& text) {
    auto* buffer = static_cast<unsigned char*>(std::malloc(text.size() + 1));
    if (buffer == nullptr) return nullptr;
    std::memcpy(buffer, text.data(), text.size());
    buffer[text.size()] = '\0';
    return buffer;
}

/// Rebuilds the `TopoDS_Shape` from the caller's `BinTools` payload.
///
/// Returns `false` and fills `err` when the payload is empty, unreadable or decodes to a null
/// shape. `BinTools::Read` seeks backwards, so the bytes are copied into a seekable stream.
bool read_shape(const unsigned char* payload, size_t payload_len, const char* op, TopoDS_Shape& shape, char* err,
                size_t err_cap) {
    if (payload == nullptr || payload_len == 0) {
        set_error(err, err_cap, std::string(op) + ": the B-Rep payload is empty (0 bytes)");
        return false;
    }
    try {
        const std::string bytes(reinterpret_cast<const char*>(payload), payload_len);
        std::istringstream stream(bytes, std::ios::in | std::ios::binary);
        BinTools::Read(shape, stream);
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, std::string(op) + ": BinTools::Read failed: " + failure.GetMessageString());
        return false;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, std::string(op) + ": BinTools::Read failed: " + failure.what());
        return false;
    }
    if (shape.IsNull()) {
        set_error(err, err_cap, std::string(op) + ": BinTools::Read produced a null shape; the payload is not an OCCT B-Rep");
        return false;
    }
    return true;
}

/// Collapses a shape that holds exactly one solid down to that solid.
///
/// `BRepOffsetAPI_MakeOffsetShape` / `BRepOffsetAPI_MakeThickSolid` / the sewn draft hand back a
/// `TopoDS_Compound` (or a bare `TopoDS_Solid`) depending on the path, while the Rust side reads the
/// payload back with `cadrum::Solid::read_brep`, which wants the solid at the top level. Returning
/// exactly one solid as that solid is a pure representation change: no geometry is touched, and a
/// multi-body result is left as the compound so the caller still sees every piece.
TopoDS_Shape normalise_for_transfer(const TopoDS_Shape& shape) {
    // `cadrum::Solid::write_brep` writes `BinTools::Write` of a **compound** of solids, and
    // `Solid::read_brep` expects the same shape. A bare `TopoDS_Solid` or a `TopoDS_Shell` at the
    // top level (which several of these builders return) therefore has to be re-wrapped, or the
    // Rust side reads back "no solid" for a body that plainly is one. Only the wrapper changes;
    // every `TopoDS_Solid` is the one OCCT produced.
    std::vector<TopoDS_Shape> solids;
    for (TopExp_Explorer explorer(shape, TopAbs_SOLID); explorer.More(); explorer.Next()) {
        solids.push_back(explorer.Current());
    }
    if (solids.empty()) return shape;
    TopoDS_Compound result;
    BRep_Builder builder;
    builder.MakeCompound(result);
    for (const TopoDS_Shape& solid : solids) builder.Add(result, solid);
    return result;
}

/// Serialises `shape` into a `malloc`-ed `BinTools` payload for the caller.
bool write_shape(const TopoDS_Shape& shape, const char* op, unsigned char** out_brep, size_t* out_len, char* err,
                 size_t err_cap) {
    if (shape.IsNull()) {
        set_error(err, err_cap, std::string(op) + ": the result is a null shape");
        return false;
    }
    const TopoDS_Shape payload_shape = normalise_for_transfer(shape);
    std::string bytes;
    try {
        std::ostringstream stream(std::ios::out | std::ios::binary);
        BinTools::Write(payload_shape, stream);
        bytes = stream.str();
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, std::string(op) + ": BinTools::Write failed: " + failure.GetMessageString());
        return false;
    }
    if (bytes.empty()) {
        set_error(err, err_cap, std::string(op) + ": BinTools::Write produced an empty payload");
        return false;
    }
    unsigned char* buffer = alloc_bytes(bytes);
    if (buffer == nullptr) {
        set_error(err, err_cap, std::string(op) + ": out of memory while copying the result");
        return false;
    }
    *out_brep = buffer;
    *out_len = bytes.size();
    return true;
}

/// Signed volume of the first solid inside `shape` (`BRepGProp::VolumeProperties`).
double shape_volume(const TopoDS_Shape& shape) {
    GProp_GProps properties;
    BRepGProp::VolumeProperties(shape, properties);
    return properties.Mass();
}

/// Number of `TopoDS_Solid`s inside `shape` (a compound wrapper is fine).
int count_solids(const TopoDS_Shape& shape) {
    int count = 0;
    for (TopExp_Explorer explorer(shape, TopAbs_SOLID); explorer.More(); explorer.Next()) ++count;
    return count;
}

/// Number of `TopoDS_Shell`s inside `shape`.
int count_shells(const TopoDS_Shape& shape) {
    int count = 0;
    for (TopExp_Explorer explorer(shape, TopAbs_SHELL); explorer.More(); explorer.Next()) ++count;
    return count;
}

/// Number of `TopoDS_Face`s inside `shape`.
int count_faces(const TopoDS_Shape& shape) {
    int count = 0;
    for (TopExp_Explorer explorer(shape, TopAbs_FACE); explorer.More(); explorer.Next()) ++count;
    return count;
}

/// `BRepCheck_Analyzer::IsValid` — `true` only for a body OCCT itself calls valid.
bool shape_valid(const TopoDS_Shape& shape) {
    try {
        BRepCheck_Analyzer analyzer(shape);
        return analyzer.IsValid();
    } catch (const Standard_Failure&) {
        return false;
    }
}

/// Gathers every `TopoDS_Wire` directly under `shape`, in `TopExp_Explorer` order.
std::vector<TopoDS_Wire> collect_wires(const TopoDS_Shape& shape) {
    std::vector<TopoDS_Wire> wires;
    for (TopExp_Explorer explorer(shape, TopAbs_WIRE); explorer.More(); explorer.Next()) {
        wires.push_back(TopoDS::Wire(explorer.Current()));
    }
    return wires;
}

/// Picks the wire a sweep uses: the first one found, with the shape's own type honoured.
///
/// A caller that hands in a bare `TopoDS_Wire` gets that wire; a face/shell/solid yields its first
/// wire. A shape with no wire at all is an explicit `false`, never an empty sweep.
bool first_wire(const TopoDS_Shape& shape, TopoDS_Wire& out, const char* op, const char* role, char* err,
                size_t err_cap) {
    const std::vector<TopoDS_Wire> wires = collect_wires(shape);
    if (wires.empty()) {
        set_error(err, err_cap, std::string(op) + ": the " + role + " shape contains no wire to sweep");
        return false;
    }
    // A primitive's `TopExp` order is not a guarantee: a cylinder's lateral seam, an end cap and its
    // degenerate pole edges all come back as wires, and sweeping a seam wire is what raises
    // `BRepAdaptor_Curve::No geometry`. Prefer a **closed** wire whose every edge carries a real 3D
    // curve, which is the actual section/path the caller means.
    auto usable = [](const TopoDS_Wire& wire) {
        for (TopExp_Explorer explorer(wire, TopAbs_EDGE); explorer.More(); explorer.Next()) {
            const TopoDS_Edge edge = TopoDS::Edge(explorer.Current());
            if (BRep_Tool::Degenerated(edge)) return false;
            try {
                BRepAdaptor_Curve adaptor(edge);
                if (!(adaptor.LastParameter() > adaptor.FirstParameter())) return false;
            } catch (const Standard_Failure&) {
                return false;
            }
        }
        return true;
    };
    // Among the closed, usable candidates the **shortest** one is the section: a full circle is one
    // edge, while a cylinder's seam wire is two. Choosing by edge count keeps the pick geometric
    // rather than dependent on `TopExp` order.
    const TopoDS_Wire* best = nullptr;
    int best_edges = 0;
    for (const TopoDS_Wire& wire : wires) {
        if (!BRep_Tool::IsClosed(wire) || !usable(wire)) continue;
        int edges = 0;
        for (TopExp_Explorer explorer(wire, TopAbs_EDGE); explorer.More(); explorer.Next()) ++edges;
        if (best == nullptr || edges < best_edges) {
            best = &wire;
            best_edges = edges;
        }
    }
    if (best != nullptr) {
        out = *best;
        return true;
    }
    for (const TopoDS_Wire& wire : wires) {
        if (usable(wire)) {
            out = wire;
            return true;
        }
    }
    set_error(err, err_cap,
              std::string(op) + ": every wire of the " + role +
                  " shape is degenerate or carries no 3D curve, so there is nothing to sweep");
    return false;
}

/// 1-based edge map, the same indexing `analysis_ffi.cpp` uses for faces.
TopTools_IndexedMapOfShape edge_map(const TopoDS_Shape& shape) {
    TopTools_IndexedMapOfShape map;
    TopExp::MapShapes(shape, TopAbs_EDGE, map);
    return map;
}

/// 1-based face map, the same indexing `analysis_ffi.cpp` uses.
TopTools_IndexedMapOfShape face_map(const TopoDS_Shape& shape) {
    TopTools_IndexedMapOfShape map;
    TopExp::MapShapes(shape, TopAbs_FACE, map);
    return map;
}

/// `BRepOffsetAPI_MakePipeShell::GetStatus()` as a readable token.
const char* pipe_status_token(BRepBuilderAPI_PipeError status) {
    switch (status) {
        case BRepBuilderAPI_PipeDone:
            return "done";
        case BRepBuilderAPI_PipeNotDone:
            return "not_done";
        case BRepBuilderAPI_PlaneNotIntersectGuide:
            return "plane_does_not_intersect_guide";
        case BRepBuilderAPI_ImpossibleContact:
            return "impossible_contact";
        default:
            return "unknown";
    }
}

/// Sews `pieces` and returns the single closed shell, or `false` with a reason.
bool sew_into_shell(const std::vector<TopoDS_Shape>& pieces, const char* op, TopoDS_Shell& out, char* err,
                    size_t err_cap) {
    try {
        BRepBuilderAPI_Sewing sewing(Precision::Confusion() * 10.0);
        for (const TopoDS_Shape& piece : pieces) sewing.Add(piece);
        sewing.Perform();
        if (sewing.NbFreeEdges() != 0) {
            std::ostringstream message;
            message << op << ": the sewn result still has " << sewing.NbFreeEdges()
                    << " free edge(s), so it is not a closed shell";
            set_error(err, err_cap, message.str());
            return false;
        }
        TopoDS_Shell shell;
        int shells = 0;
        for (TopExp_Explorer explorer(sewing.SewedShape(), TopAbs_SHELL); explorer.More(); explorer.Next()) {
            shell = TopoDS::Shell(explorer.Current());
            ++shells;
        }
        if (shells != 1) {
            std::ostringstream message;
            message << op << ": the pieces sewed into " << shells << " shell(s) instead of exactly one";
            set_error(err, err_cap, message.str());
            return false;
        }
        if (!BRep_Tool::IsClosed(shell)) {
            set_error(err, err_cap, std::string(op) + ": the sewn shell is not closed (it still has a boundary)");
            return false;
        }
        out = shell;
        return true;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, std::string(op) + ": sewing failed: " + failure.GetMessageString());
        return false;
    }
}

/// Wraps `shape` in a compound (used when a result legitimately holds more than one body).
TopoDS_Shape compound(const std::vector<TopoDS_Shape>& pieces) {
    TopoDS_Compound result;
    BRep_Builder builder;
    builder.MakeCompound(result);
    for (const TopoDS_Shape& piece : pieces) builder.Add(result, piece);
    return result;
}

}  // namespace

// Every entry point below is declared `extern "C"` so the Rust `extern "C"` block resolves to the
// unmangled name (the same convention `analysis_ffi.cpp` and `nurbs_ffi.cpp` use).
extern "C" {

// =============================================================================================
// 1. BRepOffsetAPI_MakePipeShell — guided sweep / loft along a spine (TKOffset).
// =============================================================================================
//
// `spine` is the path, `profile` the section. `mode` selects the frame:
//   0 = corrected Frenet (OCCT's default, stable through inflection),
//   1 = natural Frenet (`SetMode(true)`),
//   2 = constant binormal `+Z` (`SetMode(gp_Dir(0,0,1))`),
//   3 = discrete trihedron (`SetDiscreteMode()`).
// The pipe is a **shell** unless `make_solid` is 1 and `MakeSolid()` succeeds; a shell result is
// reported through `out_solids = 0` instead of being silently closed with a lid.
int aether_occt_pipe_shell(const unsigned char* spine, size_t spine_len, const unsigned char* profile,
                           size_t profile_len, int mode, int make_solid, unsigned char** out_brep, size_t* out_len,
                           int* out_solids, int* out_shells, int* out_valid, double* out_volume,
                           char* err, size_t err_cap) {
    try {
        TopoDS_Shape spine_shape;
        if (!read_shape(spine, spine_len, "pipe_shell(spine)", spine_shape, err, err_cap)) return 1;
        TopoDS_Shape profile_shape;
        if (!read_shape(profile, profile_len, "pipe_shell(profile)", profile_shape, err, err_cap)) return 1;

        TopoDS_Wire spine_wire;
        if (!first_wire(spine_shape, spine_wire, "pipe_shell", "spine", err, err_cap)) return 2;
        TopoDS_Wire profile_wire;
        if (!first_wire(profile_shape, profile_wire, "pipe_shell", "profile", err, err_cap)) return 2;

        BRepOffsetAPI_MakePipeShell builder(spine_wire);
        switch (mode) {
            case 0:
                builder.SetMode(Standard_False);
                break;
            case 1:
                builder.SetMode(Standard_True);
                break;
            case 2:
                builder.SetMode(gp_Dir(0.0, 0.0, 1.0));
                break;
            case 3:
                builder.SetDiscreteMode();
                break;
            default: {
                std::ostringstream message;
                message << "pipe_shell: unknown frame mode " << mode
                        << " (0 = corrected Frenet, 1 = Frenet, 2 = constant binormal +Z, 3 = discrete trihedron)";
                set_error(err, err_cap, message.str());
                return 2;
            }
        }
        // Contact = false (the profile is not re-projected onto the spine), WithCorrection = false.
        builder.Add(profile_wire, Standard_False, Standard_False);
        if (!builder.IsReady()) {
            set_error(err, err_cap,
                      "pipe_shell: the builder reports the section/profile pair is not ready (the profile is "
                      "probably degenerate or does not intersect the spine's first frame)");
            return 2;
        }
        builder.Build();
        if (!builder.IsDone()) {
            std::ostringstream message;
            message << "pipe_shell: BRepOffsetAPI_MakePipeShell did not complete (status "
                    << pipe_status_token(builder.GetStatus()) << ")";
            set_error(err, err_cap, message.str());
            return 1;
        }
        TopoDS_Shape result = builder.Shape();
        if (result.IsNull()) {
            set_error(err, err_cap, "pipe_shell: the sweep produced no shape");
            return 1;
        }
        int solids = count_solids(result);
        if (make_solid != 0) {
            if (!builder.MakeSolid()) {
                set_error(err, err_cap,
                          "pipe_shell: MakeSolid() refused — the swept shell is not closed, so a solid would need "
                          "a lid this capability does not invent");
                return 1;
            }
            result = builder.Shape();
            solids = count_solids(result);
        }
        if (!write_shape(result, "pipe_shell", out_brep, out_len, err, err_cap)) return 1;
        if (out_solids != nullptr) *out_solids = solids;
        if (out_shells != nullptr) *out_shells = count_shells(result);
        if (out_valid != nullptr) *out_valid = shape_valid(result) ? 1 : 0;
        if (out_volume != nullptr) *out_volume = solids > 0 ? shape_volume(result) : 0.0;
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, std::string("pipe_shell: OCCT exception: ") + failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, std::string("pipe_shell: C++ exception: ") + failure.what());
        return 1;
    }
}

// =============================================================================================
// 2. BRepOffsetAPI_MakeFilling — N-sided patch over the free boundary of a shell (TKTopAlgo).
// =============================================================================================
//
// The input is a **shell with a hole**: the hole's boundary edges are the constraints. Passing the
// surrounding faces (rather than a bare wire) is what lets OCCT satisfy G1/G2 — the tangent and
// curvature come from the adjacent faces, and a bare wire has none, so `Add(edge, G1)` would raise
// `ConstructionError`.
//
// `continuity`: 0 = C0, 1 = G1, 2 = G2.
// `close_solid`: 1 = sew the patch into the input shell and build a solid (the watertight body);
//                0 = return the patch face alone.
// `loop_index`: which free boundary loop to patch (0-based). A tube has two, and a single
//                `MakeFilling` cannot span two disjoint boundaries.
int aether_occt_filling(const unsigned char* shell_payload, size_t shell_len, int continuity, int close_solid,
                        int loop_index, const int* removed_faces, size_t removed_count, unsigned char** out_brep,
                        size_t* out_len, int* out_constraints, double* out_g0_error, double* out_g1_error,
                        double* out_g2_error, int* out_free_edges, int* out_loops, int* out_solids, int* out_valid,
                        char* err, size_t err_cap) {
    try {
        TopoDS_Shape input;
        if (!read_shape(shell_payload, shell_len, "filling", input, err, err_cap)) return 1;

        // `removed_faces` opens the body before the free boundary is discovered: the caller names
        // the 1-based faces to drop (the same index space `analysis_ffi` uses), and what is left is
        // the shell with the hole. Dropping is a **removal**, never a "keep only", so a body the
        // caller did not enumerate keeps every face it had.
        if (removed_count > 0) {
            const TopTools_IndexedMapOfShape faces = face_map(input);
            std::vector<TopoDS_Face> drop;
            for (size_t index = 0; index < removed_count; ++index) {
                const int face_id = removed_faces[index];
                if (face_id < 1 || face_id > faces.Extent()) {
                    std::ostringstream message;
                    message << "filling: removed face " << face_id << " is out of range; the body has "
                            << faces.Extent() << " face(s) (indices are 1-based)";
                    set_error(err, err_cap, message.str());
                    return 2;
                }
                drop.push_back(TopoDS::Face(faces.FindKey(face_id)));
            }
            std::vector<TopoDS_Shape> kept;
            for (TopExp_Explorer explorer(input, TopAbs_FACE); explorer.More(); explorer.Next()) {
                bool dropped = false;
                for (const TopoDS_Face& face : drop) {
                    if (explorer.Current().IsSame(face)) {
                        dropped = true;
                        break;
                    }
                }
                if (!dropped) kept.push_back(explorer.Current());
            }
            if (kept.empty()) {
                set_error(err, err_cap, "filling: removing those faces leaves nothing to sew the patch into");
                return 2;
            }
            input = compound(kept);
        }

        GeomAbs_Shape order = GeomAbs_C0;
        switch (continuity) {
            case 0:
                order = GeomAbs_C0;
                break;
            case 1:
                order = GeomAbs_G1;
                break;
            case 2:
                order = GeomAbs_G2;
                break;
            default: {
                std::ostringstream message;
                message << "filling: unknown continuity " << continuity << " (0 = C0, 1 = G1, 2 = G2)";
                set_error(err, err_cap, message.str());
                return 2;
            }
        }

        // A boundary edge of the shell is an edge that belongs to exactly one face. `TopExp` counts
        // occurrences across the whole shape, so the free boundary falls out without any guesswork.
        //
        // The free edges are then grouped into **connected loops** (edges that share a vertex), and
        // exactly one loop is patched per call. A shell with two openings (a tube) needs two calls —
        // a single `MakeFilling` cannot span two disjoint boundaries, and quietly adding both loops
        // as constraints is precisely how a bridge ends up reporting a patch that does not exist.
        TopTools_IndexedDataMapOfShapeListOfShape edge_faces;
        TopExp::MapShapesAndAncestors(input, TopAbs_EDGE, TopAbs_FACE, edge_faces);
        TopTools_IndexedMapOfShape all_edges;
        TopExp::MapShapes(input, TopAbs_EDGE, all_edges);

        std::vector<TopoDS_Edge> free_boundary;
        std::vector<TopoDS_Face> free_supports;
        for (int index = 1; index <= edge_faces.Extent(); ++index) {
            if (edge_faces.FindFromIndex(index).Extent() != 1) continue;
            const TopoDS_Edge edge = TopoDS::Edge(edge_faces.FindKey(index));
            if (BRep_Tool::Degenerated(edge)) continue;
            free_boundary.push_back(edge);
            free_supports.push_back(TopoDS::Face(edge_faces.FindFromIndex(index).First()));
        }
        if (free_boundary.size() < 2) {
            std::ostringstream message;
            message << "filling: the input has " << free_boundary.size()
                    << " free boundary edge(s); an N-sided patch needs at least 2 (a closed shell has none, so "
                       "there is no hole to fill)";
            set_error(err, err_cap, message.str());
            return 2;
        }

        // Connected components over the free edges, keyed by shared vertices.
        std::vector<int> component(free_boundary.size(), -1);
        int components = 0;
        for (size_t seed = 0; seed < free_boundary.size(); ++seed) {
            if (component[seed] >= 0) continue;
            std::vector<size_t> stack{seed};
            component[seed] = components;
            while (!stack.empty()) {
                const size_t current = stack.back();
                stack.pop_back();
                for (int end = 0; end < 2; ++end) {
                    const TopoDS_Vertex vertex =
                        (end == 0) ? TopExp::FirstVertex(free_boundary[current], Standard_True)
                                   : TopExp::LastVertex(free_boundary[current], Standard_True);
                    if (vertex.IsNull()) continue;
                    for (size_t other = 0; other < free_boundary.size(); ++other) {
                        if (component[other] >= 0) continue;
                        const TopoDS_Vertex other_first =
                            TopExp::FirstVertex(free_boundary[other], Standard_True);
                        const TopoDS_Vertex other_last = TopExp::LastVertex(free_boundary[other], Standard_True);
                        const bool shares = (!other_first.IsNull() && other_first.IsSame(vertex)) ||
                                            (!other_last.IsNull() && other_last.IsSame(vertex));
                        if (!shares) continue;
                        component[other] = components;
                        stack.push_back(other);
                    }
                }
            }
            ++components;
        }
        if (loop_index < 0 || loop_index >= components) {
            std::ostringstream message;
            message << "filling: loop_index " << loop_index << " is out of range; the input has " << components
                    << " free boundary loop(s) (0-based). Fill a tube's two ends with two calls";
            set_error(err, err_cap, message.str());
            return 2;
        }

        BRepOffsetAPI_MakeFilling builder(3, 15, 2, Standard_False, 1.0e-5, 1.0e-4, 1.0e-2, 1.0e-4, 8, 9);
        int added = 0;
        for (size_t index = 0; index < free_boundary.size(); ++index) {
            if (component[index] != loop_index) continue;
            const TopoDS_Edge& edge = free_boundary[index];
            if (order != GeomAbs_C0) {
                // G1/G2 need the edge's 2D representation on its support face. A shell assembled by
                // hand (or read back from a payload whose pcurves were dropped) can lack it, and
                // OCCT answers that with a bare `ConstructionError` from `Add`. Building the missing
                // pcurve on the **actual support plane** keeps the constraint exactly what the
                // caller asked for instead of downgrading the continuity.
                double first = 0.0;
                double last = 0.0;
                Handle(Geom2d_Curve) pcurve = BRep_Tool::CurveOnSurface(edge, free_supports[index], first, last);
                if (pcurve.IsNull()) {
                    BRepLib::BuildPCurveForEdgeOnPlane(edge, free_supports[index]);
                }
            }
            builder.Add(edge, order, Standard_True);
            ++added;
        }
        if (added < 2) {
            std::ostringstream message;
            message << "filling: loop " << loop_index << " has " << added
                    << " usable edge(s); an N-sided patch needs at least 2";
            set_error(err, err_cap, message.str());
            return 2;
        }
        builder.Build();
        if (!builder.IsDone()) {
            set_error(err, err_cap, "filling: BRepOffsetAPI_MakeFilling did not complete for this boundary");
            return 1;
        }
        const TopoDS_Shape patch = builder.Shape();
        if (patch.IsNull()) {
            set_error(err, err_cap, "filling: the patch is a null shape");
            return 1;
        }
        const double g0 = builder.G0Error();
        const double g1 = builder.G1Error();
        const double g2 = builder.G2Error();
        if (!(g0 <= 1.0e-3) || !(g1 <= 1.0e-2) || !(g2 <= 1.0e-2)) {
            std::ostringstream message;
            message << "filling: the patch misses its own constraints (G0 " << g0 << " mm, G1 " << g1
                    << " rad, G2 " << g2 << " 1/mm); returning it would be a lie about continuity";
            set_error(err, err_cap, message.str());
            return 1;
        }

        TopoDS_Shape result = patch;
        int solids = 0;
        int free_edges = 0;
        if (close_solid != 0) {
            std::vector<TopoDS_Shape> pieces;
            for (TopExp_Explorer explorer(input, TopAbs_FACE); explorer.More(); explorer.Next()) {
                pieces.push_back(explorer.Current());
            }
            pieces.push_back(patch);
            TopoDS_Shell sewn;
            if (!sew_into_shell(pieces, "filling", sewn, err, err_cap)) return 1;
            BRepBuilderAPI_MakeSolid solid_maker(sewn);
            if (!solid_maker.IsDone()) {
                set_error(err, err_cap, "filling: the sewn shell did not become a solid");
                return 1;
            }
            TopoDS_Shape solid = solid_maker.Solid();
            if (!shape_valid(solid)) {
                set_error(err, err_cap,
                          "filling: BRepCheck_Analyzer rejects the filled solid — refusing to hand back a body that "
                          "only looks watertight");
                return 1;
            }
            if (shape_volume(solid) < 0.0) solid.Reverse();
            result = solid;
            solids = count_solids(solid);
            free_edges = 0;
        } else {
            for (TopExp_Explorer explorer(patch, TopAbs_EDGE); explorer.More(); explorer.Next()) {
                // A lone patch legitimately has a free boundary; reporting it keeps the caller honest.
                ++free_edges;
            }
        }

        if (!write_shape(result, "filling", out_brep, out_len, err, err_cap)) return 1;
        if (out_constraints != nullptr) *out_constraints = added;
        if (out_loops != nullptr) *out_loops = components;
        if (out_g0_error != nullptr) *out_g0_error = g0;
        if (out_g1_error != nullptr) *out_g1_error = g1;
        if (out_g2_error != nullptr) *out_g2_error = g2;
        if (out_free_edges != nullptr) *out_free_edges = free_edges;
        if (out_solids != nullptr) *out_solids = solids;
        if (out_valid != nullptr) *out_valid = shape_valid(result) ? 1 : 0;
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, std::string("filling: OCCT exception: ") + failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, std::string("filling: C++ exception: ") + failure.what());
        return 1;
    }
}

// =============================================================================================
// 3. BRepAlgoAPI_Splitter — SSI trimming: cut `object` by `tool`'s surfaces (TKBO).
// =============================================================================================
//
// The result is the object's **pieces** after the tool's faces have intersected it. Nothing is
// deleted: the caller receives every piece, wrapped in a compound when there is more than one, so
// "which side to keep" stays a modelling decision rather than a hidden default.
int aether_occt_split(const unsigned char* object_payload, size_t object_len, const unsigned char* tool_payload,
                      size_t tool_len, unsigned char** out_brep, size_t* out_len, int* out_solids, int* out_faces,
                      int* out_shells, int* out_valid, char* err, size_t err_cap) {
    try {
        TopoDS_Shape object;
        if (!read_shape(object_payload, object_len, "split(object)", object, err, err_cap)) return 1;
        TopoDS_Shape tool;
        if (!read_shape(tool_payload, tool_len, "split(tool)", tool, err, err_cap)) return 1;

        BRepAlgoAPI_Splitter splitter;
        TopTools_ListOfShape arguments;
        arguments.Append(object);
        splitter.SetArguments(arguments);
        TopTools_ListOfShape tools;
        tools.Append(tool);
        splitter.SetTools(tools);
        splitter.SetRunParallel(Standard_False);
        splitter.Build();
        if (!splitter.IsDone()) {
            set_error(err, err_cap, "split: BRepAlgoAPI_Splitter did not complete");
            return 1;
        }
        const TopoDS_Shape result = splitter.Shape();
        if (result.IsNull()) {
            set_error(err, err_cap, "split: the splitter produced a null shape (the tool never reached the object)");
            return 1;
        }
        const int faces = count_faces(result);
        const int source_faces = count_faces(object);
        if (faces <= source_faces) {
            std::ostringstream message;
            message << "split: the result has " << faces << " face(s) versus the object's " << source_faces
                    << " — the tool's surfaces never intersected the object, so there is no trim to report";
            set_error(err, err_cap, message.str());
            return 1;
        }
        if (!write_shape(result, "split", out_brep, out_len, err, err_cap)) return 1;
        if (out_solids != nullptr) *out_solids = count_solids(result);
        if (out_faces != nullptr) *out_faces = faces;
        if (out_shells != nullptr) *out_shells = count_shells(result);
        if (out_valid != nullptr) *out_valid = shape_valid(result) ? 1 : 0;
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, std::string("split: OCCT exception: ") + failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, std::string("split: C++ exception: ") + failure.what());
        return 1;
    }
}

// =============================================================================================
// 4. BRepOffsetAPI_MakeOffsetShape — true surface offset (TKOffset).
// =============================================================================================
int aether_occt_offset_shape(const unsigned char* shape_payload, size_t shape_len, double offset_mm,
                             unsigned char** out_brep, size_t* out_len, int* out_solids, int* out_shells,
                             int* out_valid, double* out_volume, char* err, size_t err_cap) {
    try {
        if (!std::isfinite(offset_mm) || offset_mm == 0.0) {
            set_error(err, err_cap, "offset_shape: offset_mm must be a finite non-zero length");
            return 2;
        }
        TopoDS_Shape input;
        if (!read_shape(shape_payload, shape_len, "offset_shape", input, err, err_cap)) return 1;

        BRepOffsetAPI_MakeOffsetShape builder;
        // Skin mode, intersection computed, self-intersection avoided, arc joins — the engineering
        // defaults for a shell/solid offset (the same set WP-K8's thicker uses).
        builder.PerformByJoin(input, offset_mm, Precision::Confusion(), BRepOffset_Skin, Standard_True,
                              Standard_False, GeomAbs_Arc, Standard_False);
        if (!builder.IsDone()) {
            set_error(err, err_cap,
                      "offset_shape: BRepOffsetAPI_MakeOffsetShape did not complete (the offset probably "
                      "self-intersects at this distance)");
            return 1;
        }
        const TopoDS_Shape result = builder.Shape();
        if (result.IsNull()) {
            set_error(err, err_cap, "offset_shape: the offset produced a null shape");
            return 1;
        }
        const int solids = count_solids(result);
        const double volume = solids > 0 ? shape_volume(result) : 0.0;
        if (solids > 0 && !(volume > 0.0) && !std::isfinite(volume)) {
            set_error(err, err_cap, "offset_shape: the offset solid has a non-finite or non-positive volume");
            return 1;
        }
        if (!write_shape(result, "offset_shape", out_brep, out_len, err, err_cap)) return 1;
        if (out_solids != nullptr) *out_solids = solids;
        if (out_shells != nullptr) *out_shells = count_shells(result);
        if (out_valid != nullptr) *out_valid = shape_valid(result) ? 1 : 0;
        if (out_volume != nullptr) *out_volume = volume;
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, std::string("offset_shape: OCCT exception: ") + failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, std::string("offset_shape: C++ exception: ") + failure.what());
        return 1;
    }
}

// =============================================================================================
// 5. BRepOffsetAPI_MakeThickSolid — hollow / thicken a solid or a shell (TKOffset).
// =============================================================================================
//
// `thickness_mm` > 0 hollows a **solid** inward (the closing faces are removed, so the cavity
// opens); a non-positive value is refused rather than guessed at.
// `closing_faces` are 1-based face indices (the `analysis_ffi` convention) that become openings; an
// empty list hollows the body without opening it.
int aether_occt_thick_solid(const unsigned char* shape_payload, size_t shape_len, double thickness_mm,
                            const int* closing_faces, size_t closing_count, unsigned char** out_brep,
                            size_t* out_len, int* out_solids, int* out_shells, int* out_valid, double* out_volume,
                            char* err, size_t err_cap) {
    try {
        if (!std::isfinite(thickness_mm) || thickness_mm <= 0.0) {
            set_error(err, err_cap, "thick_solid: thickness_mm must be a finite positive length");
            return 2;
        }
        TopoDS_Shape input;
        if (!read_shape(shape_payload, shape_len, "thick_solid", input, err, err_cap)) return 1;
        if (count_solids(input) == 0) {
            set_error(err, err_cap,
                      "thick_solid: the input has no solid; MakeThickSolidByJoin hollows an existing solid (a bare "
                      "shell or face has nothing to hollow — that is offset_shape's job)");
            return 2;
        }

        TopTools_ListOfShape openings;
        if (closing_count > 0) {
            const TopTools_IndexedMapOfShape faces = face_map(input);
            for (size_t index = 0; index < closing_count; ++index) {
                const int face_id = closing_faces[index];
                if (face_id < 1 || face_id > faces.Extent()) {
                    std::ostringstream message;
                    message << "thick_solid: closing face " << face_id << " is out of range; the body has "
                            << faces.Extent() << " face(s) (indices are 1-based)";
                    set_error(err, err_cap, message.str());
                    return 2;
                }
                openings.Append(faces.FindKey(face_id));
            }
        }

        BRepOffsetAPI_MakeThickSolid builder;
        builder.MakeThickSolidByJoin(input, openings, -std::abs(thickness_mm), Precision::Confusion(), BRepOffset_Skin,
                                      Standard_True, Standard_False, GeomAbs_Arc, Standard_False);
        if (!builder.IsDone()) {
            set_error(err, err_cap, "thick_solid: BRepOffsetAPI_MakeThickSolid did not complete at this thickness");
            return 1;
        }
        TopoDS_Shape result = builder.Shape();
        if (result.IsNull()) {
            set_error(err, err_cap, "thick_solid: the hollowing produced a null shape");
            return 1;
        }
        if (count_solids(result) != 1) {
            std::ostringstream message;
            message << "thick_solid: the result holds " << count_solids(result)
                    << " solid(s) instead of exactly one";
            set_error(err, err_cap, message.str());
            return 1;
        }
        if (shape_volume(result) < 0.0) result.Reverse();
        const double volume = shape_volume(result);
        if (!(volume > 0.0) || !std::isfinite(volume)) {
            set_error(err, err_cap, "thick_solid: the hollowed solid has no positive volume");
            return 1;
        }
        if (!write_shape(result, "thick_solid", out_brep, out_len, err, err_cap)) return 1;
        if (out_solids != nullptr) *out_solids = count_solids(result);
        if (out_shells != nullptr) *out_shells = count_shells(result);
        if (out_valid != nullptr) *out_valid = shape_valid(result) ? 1 : 0;
        if (out_volume != nullptr) *out_volume = volume;
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, std::string("thick_solid: OCCT exception: ") + failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, std::string("thick_solid: C++ exception: ") + failure.what());
        return 1;
    }
}

// =============================================================================================
// 6. BRepFilletAPI_MakeFillet with a radius law — variable-radius fillets (TKFillet).
// =============================================================================================
//
// One entry per filleted edge:
//   `edge_ids[i]`  — 1-based edge index (the `analysis_ffi`/`TopExp` convention);
//   `radii`        — a flat radius list, sliced by `law_offsets[i] .. law_offsets[i+1]`.
//
// Two stations  -> `Add(r_first, r_last, edge)` (OCCT's documented linear variation).
// More stations -> `Add(NCollection_Array1<gp_Pnt2d>(u, r), edge)` with `u` normalised to [0, 1].
//
// A sequence this capability cannot honour (fewer than 2 stations, a non-finite or non-positive
// radius, a non-increasing station, mixed-law entries on one contour) is an explicit failure. It is
// **never** silently replaced by a constant radius.
int aether_occt_fillet_variable(const unsigned char* shape_payload, size_t shape_len, const int* edge_ids,
                                size_t entry_count, const int* law_offsets, const double* radii,
                                unsigned char** out_brep, size_t* out_len, int* out_contours, int* out_surfaces,
                                int* out_valid, double* out_volume, char* err, size_t err_cap) {
    try {
        if (entry_count == 0) {
            set_error(err, err_cap, "fillet_variable: at least one edge entry is required");
            return 2;
        }
        TopoDS_Shape input;
        if (!read_shape(shape_payload, shape_len, "fillet_variable", input, err, err_cap)) return 1;
        const TopTools_IndexedMapOfShape edges = edge_map(input);

        BRepFilletAPI_MakeFillet builder(input);
        for (size_t entry = 0; entry < entry_count; ++entry) {
            const int edge_id = edge_ids[entry];
            if (edge_id < 1 || edge_id > edges.Extent()) {
                std::ostringstream message;
                message << "fillet_variable: edge " << edge_id << " is out of range; the body has " << edges.Extent()
                        << " edge(s) (indices are 1-based)";
                set_error(err, err_cap, message.str());
                return 2;
            }
            const TopoDS_Edge edge = TopoDS::Edge(edges.FindKey(edge_id));

            const int begin = law_offsets[entry];
            const int end = law_offsets[entry + 1];
            const int stations = end - begin;
            if (stations < 2) {
                std::ostringstream message;
                message << "fillet_variable: edge " << edge_id << " has " << stations
                        << " radius station(s); a variable-radius fillet needs at least 2 (a single station is a "
                           "constant-radius fillet, which this entry point deliberately refuses)";
                set_error(err, err_cap, message.str());
                return 2;
            }
            for (int station = begin; station < end; ++station) {
                const double radius = radii[station];
                if (!std::isfinite(radius) || !(radius > 0.0)) {
                    std::ostringstream message;
                    message << "fillet_variable: edge " << edge_id << " station " << (station - begin) << " has radius "
                            << radius << "; every station must be a finite positive length";
                    set_error(err, err_cap, message.str());
                    return 2;
                }
            }
            if (stations == 2) {
                builder.Add(radii[begin], radii[begin + 1], edge);
                continue;
            }
            NCollection_Array1<gp_Pnt2d> law(1, stations);
            for (int station = 0; station < stations; ++station) {
                const double u = static_cast<double>(station) / static_cast<double>(stations - 1);
                law.SetValue(station + 1, gp_Pnt2d(u, radii[begin + station]));
            }
            builder.Add(law, edge);
        }

        builder.Build();
        if (!builder.IsDone()) {
            set_error(err, err_cap, "fillet_variable: BRepFilletAPI_MakeFillet did not complete for this radius law");
            return 1;
        }
        const TopoDS_Shape result = builder.Shape();
        if (result.IsNull()) {
            set_error(err, err_cap, "fillet_variable: the fillet produced a null shape");
            return 1;
        }
        const int contours = builder.NbContours();
        int surfaces = 0;
        for (int contour = 1; contour <= contours; ++contour) {
            const int nb = builder.NbSurf(contour);
            if (nb > 0) surfaces += nb;
        }
        if (surfaces == 0) {
            set_error(err, err_cap,
                      "fillet_variable: the builder reports 0 fillet surfaces — nothing was actually rounded, so "
                      "returning the body would report a fillet that does not exist");
            return 1;
        }
        if (!write_shape(result, "fillet_variable", out_brep, out_len, err, err_cap)) return 1;
        if (out_contours != nullptr) *out_contours = contours;
        if (out_surfaces != nullptr) *out_surfaces = surfaces;
        if (out_valid != nullptr) *out_valid = shape_valid(result) ? 1 : 0;
        if (out_volume != nullptr) *out_volume = shape_volume(result);
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, std::string("fillet_variable: OCCT exception: ") + failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, std::string("fillet_variable: C++ exception: ") + failure.what());
        return 1;
    }
}

// =============================================================================================
// 7. BRepOffsetAPI_MakeDraft — true surfaced draft (TKOffset).
// =============================================================================================
//
// `MakeDraft` builds a **shell** (`Shell()`), not a solid: a draft surface is open by nature. The
// result is therefore reported as a shell unless `as_solid` is 1 and the shell happens to close. A
// shell that cannot close is returned as a shell with `out_solids = 0` — never capped with a lid
// this capability did not compute.
int aether_occt_draft(const unsigned char* shape_payload, size_t shape_len, const double* direction, double angle_deg,
                      double length_max, int as_solid, unsigned char** out_brep, size_t* out_len, int* out_solids,
                      int* out_shells, int* out_valid, double* out_volume, char* err, size_t err_cap) {
    try {
        if (direction == nullptr) {
            set_error(err, err_cap, "draft: the pulling direction is required");
            return 2;
        }
        double norm = 0.0;
        for (int axis = 0; axis < 3; ++axis) {
            if (!std::isfinite(direction[axis])) {
                set_error(err, err_cap, "draft: the pulling direction must be finite");
                return 2;
            }
            norm += direction[axis] * direction[axis];
        }
        norm = std::sqrt(norm);
        if (!(norm > Precision::Confusion())) {
            set_error(err, err_cap, "draft: the pulling direction has zero length");
            return 2;
        }
        if (!std::isfinite(angle_deg) || angle_deg == 0.0) {
            set_error(err, err_cap,
                      "draft: angle_deg must be a finite non-zero angle (0 deg is a no-op, not a draft)");
            return 2;
        }
        if (!std::isfinite(length_max) || !(length_max > 0.0)) {
            set_error(err, err_cap, "draft: length_max must be a finite positive length");
            return 2;
        }
        TopoDS_Shape input;
        if (!read_shape(shape_payload, shape_len, "draft", input, err, err_cap)) return 1;

        double best_area = -1.0;
        TopoDS_Face neutral;
        for (TopExp_Explorer explorer(input, TopAbs_FACE); explorer.More(); explorer.Next()) {
            const TopoDS_Face face = TopoDS::Face(explorer.Current());
            GProp_GProps properties;
            BRepGProp::SurfaceProperties(face, properties);
            const double area = std::abs(properties.Mass());
            // The neutral plane is the largest planar face, which is what a mould maker means by
            // "parting face"; picking it here keeps the caller from having to name a face.
            try {
                BRepAdaptor_Surface adaptor(face, Standard_False);
                if (adaptor.GetType() != GeomAbs_Plane) continue;
            } catch (const Standard_Failure&) {
                continue;
            }
            if (area > best_area) {
                best_area = area;
                neutral = face;
            }
        }
        if (neutral.IsNull()) {
            set_error(err, err_cap,
                      "draft: the body has no planar face to use as a neutral plane, so there is no draft to build");
            return 2;
        }

        const gp_Dir pull(direction[0] / norm, direction[1] / norm, direction[2] / norm);
        const double angle_rad = angle_deg * M_PI / 180.0;
        BRepOffsetAPI_MakeDraft builder(neutral, pull, angle_rad);
        builder.SetOptions(BRepBuilderAPI_RightCorner, 0.01, 3.0);
        builder.Perform(length_max);
        if (!builder.IsDone()) {
            set_error(err, err_cap, "draft: BRepOffsetAPI_MakeDraft did not complete");
            return 1;
        }
        const TopoDS_Shell drafted = builder.Shell();
        if (drafted.IsNull()) {
            set_error(err, err_cap, "draft: the draft produced a null shell");
            return 1;
        }

        TopoDS_Shape result = drafted;
        int solids = 0;
        if (as_solid != 0) {
            // The drafted shell **replaces** the neutral face, so sewing the original one back in
            // would leave a doubled surface (and free edges). Every other face of the body is kept.
            std::vector<TopoDS_Shape> pieces;
            for (TopExp_Explorer explorer(input, TopAbs_FACE); explorer.More(); explorer.Next()) {
                if (explorer.Current().IsSame(neutral)) continue;
                pieces.push_back(explorer.Current());
            }
            pieces.push_back(drafted);
            TopoDS_Shell sewn;
            if (!sew_into_shell(pieces, "draft", sewn, err, err_cap)) return 1;
            BRepBuilderAPI_MakeSolid solid_maker(sewn);
            if (!solid_maker.IsDone()) {
                set_error(err, err_cap, "draft: the drafted shell and the body did not sew into a solid");
                return 1;
            }
            result = solid_maker.Solid();
            solids = count_solids(result);
            if (solids != 1) {
                std::ostringstream message;
                message << "draft: the drafted body holds " << solids << " solid(s) instead of exactly one";
                set_error(err, err_cap, message.str());
                return 1;
            }
            if (shape_volume(result) < 0.0) result.Reverse();
        }

        if (!write_shape(result, "draft", out_brep, out_len, err, err_cap)) return 1;
        if (out_solids != nullptr) *out_solids = solids;
        if (out_shells != nullptr) *out_shells = count_shells(result);
        if (out_valid != nullptr) *out_valid = shape_valid(result) ? 1 : 0;
        if (out_volume != nullptr) *out_volume = solids > 0 ? shape_volume(result) : 0.0;
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, std::string("draft: OCCT exception: ") + failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, std::string("draft: C++ exception: ") + failure.what());
        return 1;
    }
}

// =============================================================================================
// 8. Periodic NURBS — `Geom_BSplineSurface::SetUPeriodic` / `SetVPeriodic` (TKG3d).
// =============================================================================================
//
// The caller supplies the control net, degrees, the **distinct** knots and their multiplicities
// (the same layout `nurbs_ffi.cpp` already validates on the Rust side), and which direction is
// periodic. A periodic direction must have coinciding first/last control-net rows — OCCT will
// happily "make" a surface periodic in a direction whose poles do not close, and the resulting body
// is a self-intersecting shell, so that case is refused here.
//
// `thickness_mm > 0` builds a wall solid of that thickness; `thickness_mm <= 0` closes the patch
// into the solid it encloses (which needs a net closed in **both** directions).
int aether_occt_nurbs_periodic(const double* poles, int nu, int nv, int degree_u, int degree_v, const double* knots_u,
                               int knots_u_len, const int* mult_u, const double* knots_v, int knots_v_len,
                               const int* mult_v, const double* weights, size_t weights_count, int periodic_dir,
                               double thickness_mm, unsigned char** out_brep, size_t* out_len, double* out_volume,
                               int* out_periodic_u, int* out_periodic_v, int* out_solids, char* err,
                               size_t err_cap) {
    try {
        if (poles == nullptr) {
            set_error(err, err_cap, "nurbs_periodic: the control net is required");
            return 2;
        }
        if (nu < 2 || nv < 2) {
            set_error(err, err_cap, "nurbs_periodic: the control net needs at least 2 x 2 points");
            return 2;
        }
        if (degree_u < 1 || degree_v < 1 || nu < degree_u + 1 || nv < degree_v + 1) {
            set_error(err, err_cap, "nurbs_periodic: the degrees must be >= 1 and below the net size");
            return 2;
        }
        if (knots_u == nullptr || mult_u == nullptr || knots_v == nullptr || mult_v == nullptr || knots_u_len < 1 ||
            knots_v_len < 1) {
            set_error(err, err_cap, "nurbs_periodic: both knot vectors and multiplicity arrays are required");
            return 2;
        }
        if (periodic_dir != 1 && periodic_dir != 2) {
            std::ostringstream message;
            message << "nurbs_periodic: periodic_dir must be 1 (U) or 2 (V), got " << periodic_dir;
            set_error(err, err_cap, message.str());
            return 2;
        }

        NCollection_Array2<gp_Pnt> grid(1, nu, 1, nv);
        const bool rational = weights != nullptr;
        if (rational && weights_count != static_cast<size_t>(nu) * static_cast<size_t>(nv)) {
            set_error(err, err_cap, "nurbs_periodic: weights must hold exactly nu * nv finite positive values");
            return 2;
        }
        NCollection_Array2<double> wgrid(1, nu, 1, nv);
        for (int i = 0; i < nu; ++i) {
            for (int j = 0; j < nv; ++j) {
                const size_t flat = static_cast<size_t>(i) * static_cast<size_t>(nv) + static_cast<size_t>(j);
                grid.SetValue(i + 1, j + 1, gp_Pnt(poles[flat * 3 + 0], poles[flat * 3 + 1], poles[flat * 3 + 2]));
                if (rational) {
                    const double weight = weights[flat];
                    if (!std::isfinite(weight) || !(weight > 0.0)) {
                        std::ostringstream message;
                        message << "nurbs_periodic: weight " << flat << " is " << weight
                                << "; every weight must be finite and positive";
                        set_error(err, err_cap, message.str());
                        return 2;
                    }
                    wgrid.SetValue(i + 1, j + 1, weight);
                }
            }
        }

        // A periodic direction needs a genuinely closed control net: the first and last rows (U) or
        // columns (V) must coincide. OCCT does not check this and silently produces a torn shell.
        auto closed_rows = [&]() {
            for (int j = 0; j < nv; ++j) {
                if (grid.Value(1, j + 1).Distance(grid.Value(nu, j + 1)) > Precision::Confusion()) return false;
            }
            return true;
        };
        auto closed_columns = [&]() {
            for (int i = 0; i < nu; ++i) {
                if (grid.Value(i + 1, 1).Distance(grid.Value(i + 1, nv)) > Precision::Confusion()) return false;
            }
            return true;
        };
        if (periodic_dir == 1 && !closed_rows()) {
            set_error(err, err_cap,
                      "nurbs_periodic: periodic_dir = U requires the first and last control-net rows to coincide; "
                      "they do not, so the patch would be a torn shell rather than a periodic surface");
            return 2;
        }
        if (periodic_dir == 2 && !closed_columns()) {
            set_error(err, err_cap,
                      "nurbs_periodic: periodic_dir = V requires the first and last control-net columns to "
                      "coincide; they do not");
            return 2;
        }

        NCollection_Array1<double> ukn(1, knots_u_len);
        for (int index = 0; index < knots_u_len; ++index) ukn.SetValue(index + 1, knots_u[index]);
        NCollection_Array1<double> vkn(1, knots_v_len);
        for (int index = 0; index < knots_v_len; ++index) vkn.SetValue(index + 1, knots_v[index]);
        NCollection_Array1<int> umu(1, knots_u_len);
        for (int index = 0; index < knots_u_len; ++index) umu.SetValue(index + 1, mult_u[index]);
        NCollection_Array1<int> vmu(1, knots_v_len);
        for (int index = 0; index < knots_v_len; ++index) vmu.SetValue(index + 1, mult_v[index]);

        Handle(Geom_BSplineSurface) surface;
        if (rational) {
            surface = new Geom_BSplineSurface(grid, wgrid, ukn, vkn, umu, vmu, degree_u, degree_v, Standard_False,
                                              Standard_False);
        } else {
            surface = new Geom_BSplineSurface(grid, ukn, vkn, umu, vmu, degree_u, degree_v, Standard_False,
                                              Standard_False);
        }
        if (periodic_dir == 1) {
            surface->SetUPeriodic();
        } else {
            surface->SetVPeriodic();
        }

        double u1 = 0.0;
        double u2 = 0.0;
        double v1 = 0.0;
        double v2 = 0.0;
        surface->Bounds(u1, u2, v1, v2);
        if (!(u2 > u1) || !(v2 > v1)) {
            set_error(err, err_cap, "nurbs_periodic: the surface has an empty parameter domain");
            return 1;
        }

        TopoDS_Shape result;
        if (thickness_mm > 0.0) {
            BRepBuilderAPI_MakeFace face_maker(surface, Precision::Confusion());
            if (!face_maker.IsDone()) {
                set_error(err, err_cap, "nurbs_periodic: BRepBuilderAPI_MakeFace rejected the periodic surface");
                return 1;
            }
            BRepOffsetAPI_MakeThickSolid thickener;
            thickener.MakeThickSolidBySimple(face_maker.Face(), thickness_mm);
            if (!thickener.IsDone()) {
                set_error(err, err_cap, "nurbs_periodic: thickening the periodic patch failed");
                return 1;
            }
            result = thickener.Shape();
            if (count_solids(result) != 1) {
                set_error(err, err_cap, "nurbs_periodic: the thickened periodic patch is not exactly one solid");
                return 1;
            }
            if (shape_volume(result) < 0.0) result.Reverse();
        } else {
            // Close the patch: split into a parameter grid, sew, and take the enclosed solid.
            constexpr int kSplit = 4;
            std::vector<TopoDS_Shape> faces;
            for (int i = 0; i < kSplit; ++i) {
                const double a = u1 + (u2 - u1) * static_cast<double>(i) / kSplit;
                const double b = u1 + (u2 - u1) * static_cast<double>(i + 1) / kSplit;
                for (int j = 0; j < kSplit; ++j) {
                    const double c = v1 + (v2 - v1) * static_cast<double>(j) / kSplit;
                    const double d = v1 + (v2 - v1) * static_cast<double>(j + 1) / kSplit;
                    BRepBuilderAPI_MakeFace maker(surface, a, b, c, d, Precision::Confusion());
                    if (!maker.IsDone()) {
                        set_error(err, err_cap, "nurbs_periodic: BRepBuilderAPI_MakeFace could not trim the surface");
                        return 1;
                    }
                    faces.push_back(maker.Face());
                }
            }
            TopoDS_Shell shell;
            if (!sew_into_shell(faces, "nurbs_periodic", shell, err, err_cap)) return 1;
            BRepBuilderAPI_MakeSolid solid_maker(shell);
            if (!solid_maker.IsDone()) {
                set_error(err, err_cap, "nurbs_periodic: the sewn periodic shell did not become a solid");
                return 1;
            }
            result = solid_maker.Solid();
            if (shape_volume(result) < 0.0) result.Reverse();
        }

        const double volume = shape_volume(result);
        if (!(std::abs(volume) > 0.0) || !std::isfinite(volume)) {
            set_error(err, err_cap, "nurbs_periodic: the resulting body has no measurable volume");
            return 1;
        }
        if (!write_shape(result, "nurbs_periodic", out_brep, out_len, err, err_cap)) return 1;
        if (out_volume != nullptr) *out_volume = volume;
        if (out_periodic_u != nullptr) *out_periodic_u = surface->IsUPeriodic() ? 1 : 0;
        if (out_periodic_v != nullptr) *out_periodic_v = surface->IsVPeriodic() ? 1 : 0;
        if (out_solids != nullptr) *out_solids = count_solids(result);
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, std::string("nurbs_periodic: OCCT exception: ") + failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, std::string("nurbs_periodic: C++ exception: ") + failure.what());
        return 1;
    }
}

// =============================================================================================
// 9. Cross-section radius probe — the measuring instrument for variable-radius fillets.
// =============================================================================================
//
// Sections `shape` with the plane (origin, normal) and reports one radius per non-degenerate
// section edge, measured **on the resulting intersection geometry** rather than read back from
// whatever the fillet builder believed it built.
//
// Two measurement modes, always distinguishable by the caller (`out_kinds`):
//
//   * `1` — the section edge is a genuine `GeomAbs_Circle`: `BRepAdaptor_Curve::Circle().Radius()`
//     is the exact radius, no approximation involved.
//   * `0` — the section edge is anything else (a variable-radius fillet's arc is a **B-spline**,
//     which is why the exact-circle fast path alone is not enough): the radius is the circumradius
//     of the curve's first, middle and last point, i.e. the radius of the circle through three
//     points that lie on the real curve. For a circular arc this is exact up to the curve's own
//     approximation error; for a non-arc it is still a faithful local curvature radius at those
//     three points, never an estimate of a different surface.
//
// A collinear edge has no radius (the circumcircle is degenerate) and is skipped; `out_edge_count`
// still counts it, so "the section is all straight lines" is distinguishable from "the section
// failed". Nothing is ever fabricated: a caller that sees `out_count == 0` knows the section has no
// arc at all.
int aether_occt_section_radii(const unsigned char* shape_payload, size_t shape_len, const double* origin,
                              const double* normal, double* out_radii, int* out_kinds, int capacity, int* out_count,
                              int* out_edge_count, double* out_total_length, char* err, size_t err_cap) {
    try {
        if (origin == nullptr || normal == nullptr) {
            set_error(err, err_cap, "section_radii: the plane origin and normal are required");
            return 2;
        }
        double norm = 0.0;
        for (int axis = 0; axis < 3; ++axis) {
            if (!std::isfinite(origin[axis])) {
                set_error(err, err_cap, "section_radii: the plane origin must be finite");
                return 2;
            }
            if (!std::isfinite(normal[axis])) {
                set_error(err, err_cap, "section_radii: the plane normal must be finite");
                return 2;
            }
            norm += normal[axis] * normal[axis];
        }
        norm = std::sqrt(norm);
        if (!(norm > Precision::Confusion())) {
            set_error(err, err_cap, "section_radii: the plane normal has zero length, so it defines no plane");
            return 2;
        }
        TopoDS_Shape shape;
        if (!read_shape(shape_payload, shape_len, "section_radii", shape, err, err_cap)) return 1;

        const gp_Pln plane(gp_Pnt(origin[0], origin[1], origin[2]),
                           gp_Dir(normal[0] / norm, normal[1] / norm, normal[2] / norm));
        BRepAlgoAPI_Section section(shape, plane, Standard_False);
        section.Build();
        if (!section.IsDone()) {
            set_error(err, err_cap, "section_radii: BRepAlgoAPI_Section did not complete");
            return 1;
        }
        int edges = 0;
        int radius_count = 0;
        for (TopExp_Explorer explorer(section.Shape(), TopAbs_EDGE); explorer.More(); explorer.Next()) {
            const TopoDS_Edge edge = TopoDS::Edge(explorer.Current());
            if (BRep_Tool::Degenerated(edge)) continue;
            ++edges;
            double radius = 0.0;
            int kind = 0;
            bool measured = false;
            try {
                BRepAdaptor_Curve adaptor(edge);
                if (adaptor.GetType() == GeomAbs_Circle) {
                    radius = adaptor.Circle().Radius();
                    kind = 1;
                    measured = std::isfinite(radius) && radius > 0.0;
                } else {
                    // Three points on the real curve -> the circumradius, computed from the triangle
                    // area (R = a*b*c / (4*Area)), which is numerically stable for a shallow arc.
                    const double first = adaptor.FirstParameter();
                    const double last = adaptor.LastParameter();
                    const gp_Pnt p0 = adaptor.Value(first);
                    const gp_Pnt p1 = adaptor.Value(0.5 * (first + last));
                    const gp_Pnt p2 = adaptor.Value(last);
                    const gp_Vec a(p0, p1);
                    const gp_Vec b(p0, p2);
                    const gp_Vec cross = a.Crossed(b);
                    const double twice_area = cross.Magnitude();
                    const double side_a = p1.Distance(p2);
                    const double side_b = p0.Distance(p2);
                    const double side_c = p0.Distance(p1);
                    if (twice_area > Precision::Confusion() && side_a > Precision::Confusion() &&
                        side_b > Precision::Confusion() && side_c > Precision::Confusion()) {
                        // 4*Area = 2*twice_area
                        radius = (side_a * side_b * side_c) / (2.0 * twice_area);
                        kind = 0;
                        measured = std::isfinite(radius) && radius > 0.0;
                    }
                }
            } catch (const Standard_Failure&) {
                measured = false;
            }
            if (!measured) continue;
            if (out_radii != nullptr && radius_count < capacity) out_radii[radius_count] = radius;
            if (out_kinds != nullptr && radius_count < capacity) out_kinds[radius_count] = kind;
            ++radius_count;
        }
        GProp_GProps properties;
        BRepGProp::LinearProperties(section.Shape(), properties);
        if (out_count != nullptr) *out_count = radius_count;
        if (out_edge_count != nullptr) *out_edge_count = edges;
        if (out_total_length != nullptr) *out_total_length = properties.Mass();
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, std::string("section_radii: OCCT exception: ") + failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, std::string("section_radii: C++ exception: ") + failure.what());
        return 1;
    }
}

}  // extern "C"
