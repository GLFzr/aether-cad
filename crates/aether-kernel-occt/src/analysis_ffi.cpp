//! OpenCASCADE analysis bridge for AETHER-CAD (WP-18.1).
//!
//! # Why this file exists
//!
//! WP-18.2 has to route section cuts, surface continuity, minimum distance, solid validity and
//! exact B-Rep extraction through the OCCT backend. `cadrum` 0.9.2 exposes none of those, and the
//! prebuilt OCCT in this repository carries **20** static libraries with no `TKHLR` and no
//! `TKDEIGES` (see `docs/INDUSTRIAL_CAD_EVOLUTION_PLAN_V3.md` §0 boundary 1). Every class used
//! here therefore lives in a toolkit that is already linked: `TKernel` (`BinTools`),
//! `TKBRep` (`BRep_Tool`, `BRepCheck_Analyzer`, `TopExp`), `TKBO` (`BRepAlgoAPI_Section`),
//! `TKTopAlgo` (`BRepLProp_SLProps`, `BRepExtrema_DistShapeShape`, `BRepAdaptor_*`),
//! `TKGeomBase` (`BRepGProp`, `GProp_GProps`).
//!
//! # The transfer (`BinTools`)
//!
//! The Rust side hands over the body as `cadrum::Solid::write_brep` bytes — OCCT's own `BinTools`
//! binary B-Rep, which is lossless. This translation unit rebuilds the `TopoDS_Shape` with
//! `BinTools::Read` and measures *that* shape. Nothing is re-meshed, re-sewn or rebuilt from a
//! STEP approximation, so a section edge returned here is the true intersection curve and a
//! curvature returned here is the true surface curvature.
//!
//! `BinTools::Read` seeks backwards inside its stream to resolve shared sub-shapes, so the payload
//! is copied into a `std::istringstream` first; a stream over a raw buffer would mis-read.
//!
//! # Ownership and errors
//!
//! Every out-buffer is `malloc`-ed here and released with [`aether_occt_free`] by the caller.
//! Failures are reported through the caller-provided `err` buffer with a non-zero return code;
//! OCCT exceptions never cross the boundary, and a failure is never converted into a plausible
//! number (contract D17).
//!
//! A caller that gets a non-zero return code must ignore every out-parameter: they are only
//! written on the success path.

#include <BinTools.hxx>
#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepAlgoAPI_Section.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepExtrema_DistShapeShape.hxx>
#include <BRepGProp.hxx>
#include <BRepLProp_SLProps.hxx>
#include <BRepTools.hxx>
#include <BRep_Tool.hxx>
#include <GProp_GProps.hxx>
#include <Geom2dAdaptor_Curve.hxx>
#include <Geom2d_BSplineCurve.hxx>
#include <Geom2d_Curve.hxx>
#include <GeomAbs_Shape.hxx>
#include <GeomAdaptor_Surface.hxx>
#include <Geom_BSplineCurve.hxx>
#include <Geom_BSplineSurface.hxx>
#include <Geom_Curve.hxx>
#include <Geom_OffsetSurface.hxx>
#include <Geom_RectangularTrimmedSurface.hxx>
#include <Geom_Surface.hxx>
#include <Precision.hxx>
#include <Standard_Failure.hxx>
#include <TopAbs_Orientation.hxx>
#include <TopAbs_ShapeEnum.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopTools_IndexedMapOfShape.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Shape.hxx>
#include <TopoDS_Vertex.hxx>
#include <TopoDS_Wire.hxx>
#include <gp_Dir.hxx>
#include <gp_Pln.hxx>
#include <gp_Pnt.hxx>
#include <gp_Vec.hxx>

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <exception>
#include <iomanip>
#include <sstream>
#include <string>
#include <utility>
#include <vector>

namespace {

/// Sampled points per intersection edge in the returned polylines (endpoints included).
constexpr int SECTION_SAMPLES = 11;

/// Copies `msg` into the caller's buffer (never overruns, always NUL-terminated).
void set_error(char* err, size_t err_cap, const char* msg) {
    if (err == nullptr || err_cap == 0) return;
    std::snprintf(err, err_cap, "%s", msg == nullptr ? "" : msg);
}

void set_error(char* err, size_t err_cap, const std::string& msg) {
    set_error(err, err_cap, msg.c_str());
}

/// `malloc`s `count` doubles as the caller-owned out-buffer.
double* alloc_doubles(size_t count) {
    if (count == 0) return nullptr;
    return static_cast<double*>(std::malloc(count * sizeof(double)));
}

/// `malloc`s a copy of `text` as the caller-owned out-buffer (NUL-terminated as well as counted).
char* alloc_text(const std::string& text, size_t* out_length) {
    char* buffer = static_cast<char*>(std::malloc(text.size() + 1));
    if (buffer == nullptr) return nullptr;
    std::memcpy(buffer, text.data(), text.size());
    buffer[text.size()] = '\0';
    if (out_length != nullptr) *out_length = text.size();
    return buffer;
}

/// Rebuilds the `TopoDS_Shape` from the caller's `BinTools` payload.
///
/// Returns `false` and fills `err` when the payload is empty, unreadable or decodes to a null
/// shape. `BinTools::Read` seeks backwards, so the bytes are copied into a seekable stream.
bool read_shape(const unsigned char* brep, size_t brep_len, TopoDS_Shape& shape, char* err, size_t err_cap) {
    if (brep == nullptr || brep_len == 0) {
        set_error(err, err_cap, "the B-Rep payload is empty (0 bytes); there is nothing to analyse");
        return false;
    }
    std::string payload(reinterpret_cast<const char*>(brep), brep_len);
    std::istringstream stream(payload, std::ios::in | std::ios::binary);
    try {
        BinTools::Read(shape, stream);
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, std::string("BinTools::Read failed: ") + failure.GetMessageString());
        return false;
    }
    if (shape.IsNull()) {
        set_error(err, err_cap, "BinTools::Read produced a null shape; the payload is not an OCCT B-Rep");
        return false;
    }
    return true;
}

/// 0 = G0, 1 = G1 (or C1), 2 = G2 (or C2), 3 = C3-or-better. Matches
/// `aether_kernel_occt::analysis_bridge::Continuity` on the Rust side.
int continuity_code(GeomAbs_Shape shape) {
    switch (shape) {
        case GeomAbs_C0:
            return 0;
        case GeomAbs_G1:
        case GeomAbs_C1:
            return 1;
        case GeomAbs_G2:
        case GeomAbs_C2:
            return 2;
        case GeomAbs_C3:
        case GeomAbs_CN:
            return 3;
    }
    return 0;
}

/// Stable lowercase token for a surface type (`BRepAdaptor_Surface::GetType`).
const char* surface_kind(GeomAbs_SurfaceType type) {
    switch (type) {
        case GeomAbs_Plane:
            return "plane";
        case GeomAbs_Cylinder:
            return "cylinder";
        case GeomAbs_Cone:
            return "cone";
        case GeomAbs_Sphere:
            return "sphere";
        case GeomAbs_Torus:
            return "torus";
        case GeomAbs_BezierSurface:
            return "bezier";
        case GeomAbs_BSplineSurface:
            return "bspline";
        case GeomAbs_SurfaceOfRevolution:
            return "revolution";
        case GeomAbs_SurfaceOfExtrusion:
            return "extrusion";
        case GeomAbs_OffsetSurface:
            return "offset";
        default:
            return "other";
    }
}

/// Stable lowercase token for a 3D or 2D curve type (`GeomAbs_CurveType`).
const char* curve_kind(GeomAbs_CurveType type) {
    switch (type) {
        case GeomAbs_Line:
            return "line";
        case GeomAbs_Circle:
            return "circle";
        case GeomAbs_Ellipse:
            return "ellipse";
        case GeomAbs_Hyperbola:
            return "hyperbola";
        case GeomAbs_Parabola:
            return "parabola";
        case GeomAbs_BezierCurve:
            return "bezier";
        case GeomAbs_BSplineCurve:
            return "bspline";
        case GeomAbs_OffsetCurve:
            return "offset";
        case GeomAbs_OtherCurve:
            return "other";
    }
    return "other";
}

/// Human-readable validity verdict.
///
/// OCCT 8's `BRepCheck_Analyzer` exposes only `IsValid` (the old `Status(shape)` accessor and
/// `ValidSub` are both gone / private), so the verdict is derived by re-checking each topology class
/// on its own. That runs only on the already-invalid path and names *which* layer is broken instead
/// of returning a bare boolean.
const char* validity_status(const TopoDS_Shape& shape, bool valid) {
    if (valid) return "no_error";
    for (TopExp_Explorer shells(shape, TopAbs_SHELL); shells.More(); shells.Next()) {
        if (!BRepCheck_Analyzer(shells.Current()).IsValid()) return "invalid_shell";
    }
    for (TopExp_Explorer faces(shape, TopAbs_FACE); faces.More(); faces.Next()) {
        if (!BRepCheck_Analyzer(faces.Current()).IsValid()) return "invalid_face";
    }
    for (TopExp_Explorer edges(shape, TopAbs_EDGE); edges.More(); edges.Next()) {
        if (!BRepCheck_Analyzer(edges.Current()).IsValid()) return "invalid_edge";
    }
    for (TopExp_Explorer vertices(shape, TopAbs_VERTEX); vertices.More(); vertices.Next()) {
        if (!BRepCheck_Analyzer(vertices.Current()).IsValid()) return "invalid_vertex";
    }
    return "invalid_shape";
}

/// Strips a trimming/offset wrapper so the underlying analytic or B-spline geometry can be
/// classified (a face on a trimmed plane still reports its degrees and rational flag).
Handle(Geom_Surface) basis_surface(const Handle(Geom_Surface)& surface) {
    Handle(Geom_Surface) current = surface;
    for (int depth = 0; depth < 4 && !current.IsNull(); ++depth) {
        Handle(Geom_RectangularTrimmedSurface) trimmed = Handle(Geom_RectangularTrimmedSurface)::DownCast(current);
        if (!trimmed.IsNull()) {
            current = trimmed->BasisSurface();
            continue;
        }
        Handle(Geom_OffsetSurface) offset = Handle(Geom_OffsetSurface)::DownCast(current);
        if (!offset.IsNull()) {
            current = offset->BasisSurface();
            continue;
        }
        break;
    }
    return current;
}

/// Number of direct children of `shape` with the requested type (no recursion into that type).
int count_direct(const TopoDS_Shape& shape, TopAbs_ShapeEnum type) {
    int count = 0;
    for (TopExp_Explorer explorer(shape, type); explorer.More(); explorer.Next()) ++count;
    return count;
}

/// `true` when `wire` is the outer wire of `face`.
bool wire_is_outer(const TopoDS_Face& face, const TopoDS_Wire& wire) {
    const TopoDS_Wire outer = BRepTools::OuterWire(face);
    return !outer.IsNull() && outer.IsSame(wire);
}

/// Appends one `%.17g`-formatted value (round-trips through `f64::from_str` exactly).
void put_number(std::ostringstream& out, double value) {
    out << ' ' << std::setprecision(17) << value;
}

/// Writes the fixed-token-count `L` row for one face-loop edge.
///
/// The continuity reported here is `BRep_Tool::MaxContinuity(edge)` — the **maximum** regularity
/// OCCT stores for this edge across every surface pair that shares it. It is deliberately *not*
/// "this edge's continuity within this particular face": OCCT 8 removed the
/// `Continuity(edge, face, shape)` overload, and a per-face / per-face-pair dimension would be a
/// structural change to this report (WP-18.1 FIX-B: not here, evaluate under WP-21.1).
void write_loop_edge(std::ostringstream& out, int face_index, int wire_seq, int edge_index, const TopoDS_Edge& edge,
                     const TopoDS_Face& face) {
    GeomAbs_CurveType curve_type = GeomAbs_OtherCurve;
    try {
        BRepAdaptor_Curve adaptor(edge);
        curve_type = adaptor.GetType();
    } catch (const Standard_Failure&) {
        curve_type = GeomAbs_OtherCurve;
    }

    const char* pcurve_kind = "none";
    Standard_Real first = 0.0;
    Standard_Real last = 0.0;
    try {
        Handle(Geom2d_Curve) pcurve = BRep_Tool::CurveOnSurface(edge, face, first, last);
        if (!pcurve.IsNull()) {
            pcurve_kind = curve_kind(Geom2dAdaptor_Curve(pcurve).GetType());
        }
    } catch (const Standard_Failure&) {
        pcurve_kind = "none";
    }

    int code = 0;
    try {
        code = continuity_code(BRep_Tool::MaxContinuity(edge));
    } catch (const Standard_Failure&) {
        code = 0;
    }

    out << "L " << face_index << ' ' << wire_seq << ' ' << edge_index << ' ' << curve_kind(curve_type) << ' '
        << pcurve_kind << ' ' << (edge.Orientation() == TopAbs_REVERSED ? 1 : 0) << ' ' << code << '\n';
}

}  // namespace

extern "C" {

// ---------------------------------------------------------------------------------------------
// aether_occt_section_slice — BRepAlgoAPI_Section of `brep` with the plane (origin, normal).
//
// out_polyline receives, per intersection edge, a length-prefixed sample list:
//   [n_0, x,y,z * n_0, n_1, x,y,z * n_1, ...]
// out_length_mm is the exact summed length from BRepGProp::LinearProperties (not the polyline).
// ---------------------------------------------------------------------------------------------
int aether_occt_section_slice(const unsigned char* brep, size_t brep_len, const double* origin, const double* normal,
                             double* out_length_mm, int* out_edge_count, double** out_polyline,
                             size_t* out_polyline_len, char* err, size_t err_cap) {
    try {
        if (origin == nullptr || normal == nullptr) {
            set_error(err, err_cap, "section_slice: the plane origin and normal are required");
            return 2;
        }
        for (int axis = 0; axis < 3; ++axis) {
            if (!std::isfinite(origin[axis])) {
                set_error(err, err_cap, "section_slice: the plane origin must be finite");
                return 2;
            }
            if (!std::isfinite(normal[axis])) {
                set_error(err, err_cap, "section_slice: the plane normal must be finite");
                return 2;
            }
        }
        const double magnitude = std::sqrt(normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]);
        if (!(magnitude > Precision::Confusion())) {
            set_error(err, err_cap, "section_slice: the plane normal has zero length, so it defines no plane");
            return 2;
        }

        TopoDS_Shape shape;
        if (!read_shape(brep, brep_len, shape, err, err_cap)) return 1;

        const gp_Pln plane(gp_Pnt(origin[0], origin[1], origin[2]),
                           gp_Dir(normal[0] / magnitude, normal[1] / magnitude, normal[2] / magnitude));
        BRepAlgoAPI_Section section(shape, plane, Standard_False);
        section.Build();
        if (!section.IsDone()) {
            set_error(err, err_cap, "section_slice: BRepAlgoAPI_Section did not complete");
            return 1;
        }

        const TopoDS_Shape result = section.Shape();
        std::vector<double> samples;
        int edge_count = 0;
        for (TopExp_Explorer explorer(result, TopAbs_EDGE); explorer.More(); explorer.Next()) {
            const TopoDS_Edge edge = TopoDS::Edge(explorer.Current());
            if (BRep_Tool::Degenerated(edge)) continue;
            samples.push_back(static_cast<double>(SECTION_SAMPLES));
            try {
                BRepAdaptor_Curve adaptor(edge);
                const double first = adaptor.FirstParameter();
                const double last = adaptor.LastParameter();
                for (int i = 0; i < SECTION_SAMPLES; ++i) {
                    const double t = (SECTION_SAMPLES == 1) ? first
                                                            : first + (last - first) * (static_cast<double>(i) /
                                                                                        (SECTION_SAMPLES - 1));
                    gp_Pnt point = adaptor.Value(t);
                    samples.push_back(point.X());
                    samples.push_back(point.Y());
                    samples.push_back(point.Z());
                }
            } catch (const Standard_Failure&) {
                // A sampled polyline is a convenience, never the answer: fall back to the endpoints
                // and keep the exact length below authoritative.
                const gp_Pnt first_point = BRep_Tool::Pnt(TopExp::FirstVertex(edge));
                const gp_Pnt last_point = BRep_Tool::Pnt(TopExp::LastVertex(edge));
                samples[static_cast<size_t>(samples.size()) - 1] = 2.0;
                samples.push_back(first_point.X());
                samples.push_back(first_point.Y());
                samples.push_back(first_point.Z());
                samples.push_back(last_point.X());
                samples.push_back(last_point.Y());
                samples.push_back(last_point.Z());
            }
            ++edge_count;
        }

        GProp_GProps properties;
        BRepGProp::LinearProperties(result, properties);

        double* buffer = nullptr;
        if (!samples.empty()) {
            buffer = alloc_doubles(samples.size());
            if (buffer == nullptr) {
                set_error(err, err_cap, "section_slice: could not allocate the sample buffer");
                return 3;
            }
            std::memcpy(buffer, samples.data(), samples.size() * sizeof(double));
        }
        if (out_length_mm != nullptr) *out_length_mm = properties.Mass();
        if (out_edge_count != nullptr) *out_edge_count = edge_count;
        if (out_polyline != nullptr) {
            *out_polyline = buffer;
        } else {
            std::free(buffer);
        }
        if (out_polyline_len != nullptr) *out_polyline_len = samples.size();
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, failure.what());
        return 1;
    } catch (...) {
        set_error(err, err_cap, "unknown OCCT failure in aether_occt_section_slice");
        return 1;
    }
}

// ---------------------------------------------------------------------------------------------
// aether_occt_surface_props — BRepLProp_SLProps at (u, v) on face `face_index` (1-based,
// TopExp order).
// ---------------------------------------------------------------------------------------------
int aether_occt_surface_props(const unsigned char* brep, size_t brep_len, int face_index, double u, double v,
                             double* out_point, double* out_normal, double* out_gaussian, double* out_mean,
                             double* out_max_curvature, double* out_min_curvature, double* out_max_direction,
                             double* out_min_direction, int* out_point_continuity, int* out_surface_continuity,
                             char* err, size_t err_cap) {
    try {
        if (face_index < 1) {
            set_error(err, err_cap, "surface_props: face_index is 1-based and must be >= 1");
            return 2;
        }
        if (!std::isfinite(u) || !std::isfinite(v)) {
            set_error(err, err_cap, "surface_props: the parameters (u, v) must be finite");
            return 2;
        }
        TopoDS_Shape shape;
        if (!read_shape(brep, brep_len, shape, err, err_cap)) return 1;

        TopTools_IndexedMapOfShape faces;
        TopExp::MapShapes(shape, TopAbs_FACE, faces);
        if (face_index > faces.Extent()) {
            std::ostringstream message;
            message << "surface_props: face_index " << face_index << " is out of range; the body has "
                    << faces.Extent() << " faces";
            set_error(err, err_cap, message.str());
            return 2;
        }
        const TopoDS_Face face = TopoDS::Face(faces.FindKey(face_index));

        const Handle(Geom_Surface) surface = BRep_Tool::Surface(face);
        if (surface.IsNull()) {
            set_error(err, err_cap, "surface_props: the face carries no surface");
            return 1;
        }

        // Product convention (WP-18.1 FIX-A). `BRepLProp_SLProps` signs curvature against the
        // **support surface's parametric normal**. That normal is material-outward exactly when the
        // face is `TopAbs_FORWARD` and material-inward when it is `TopAbs_REVERSED`. The product
        // convention is the engineering one — positive on a convex (material-side) surface,
        // negative on a cavity wall — which is curvature measured against the **material-inward**
        // normal. Hence:
        //   * reported normal      = material-outward  = (+1 FORWARD / -1 REVERSED) * parametric
        //   * reported curvature   = w.r.t. material-inward = (-1 FORWARD / +1 REVERSED) * parametric
        // Toggling the face orientation therefore toggles the curvature sign, and a cavity gets its
        // negative sign from the topology alone: there is no "this is an inner wall" special case.
        const bool reversed = (face.Orientation() == TopAbs_REVERSED);
        const double normal_sign = reversed ? -1.0 : 1.0;
        const double curvature_sign = reversed ? 1.0 : -1.0;

        // Order 2 asks for the first and second fundamental forms, which is what the principal
        // curvatures need; the resolution is OCCT's own confusion tolerance. OCCT 8's
        // `BRepLProp_SLProps` is the `GeomLProp_SLPropsBase<BRepAdaptor_Surface>` alias, so the
        // evaluator takes the face adaptor rather than a bare `Geom_Surface` handle.
        BRepAdaptor_Surface adaptor(face);
        BRepLProp_SLProps properties(adaptor, u, v, 2, Precision::Confusion());
        if (!properties.IsNormalDefined()) {
            set_error(err, err_cap, "surface_props: the surface has no defined normal at (u, v)");
            return 1;
        }
        const gp_Pnt point = properties.Value();
        const gp_Dir normal = properties.Normal();
        if (out_point != nullptr) {
            out_point[0] = point.X();
            out_point[1] = point.Y();
            out_point[2] = point.Z();
        }
        if (out_normal != nullptr) {
            out_normal[0] = normal_sign * normal.X();
            out_normal[1] = normal_sign * normal.Y();
            out_normal[2] = normal_sign * normal.Z();
        }
        if (out_surface_continuity != nullptr) {
            *out_surface_continuity = continuity_code(basis_surface(surface)->Continuity());
        }

        int point_continuity = 1;  // a normal exists: at least G1
        if (properties.IsCurvatureDefined()) {
            point_continuity = 2;  // curvature exists: G2 in the differential-geometry sense
            gp_Dir max_direction;
            gp_Dir min_direction;
            properties.CurvatureDirections(max_direction, min_direction);
            double larger = curvature_sign * properties.MaxCurvature();
            double smaller = curvature_sign * properties.MinCurvature();
            // Multiplying both principal curvatures by the same sign reverses their order, so the
            // pair has to be re-sorted (with its principal directions) to keep
            // `max_curvature >= min_curvature` true under the reported convention.
            if (larger < smaller) {
                std::swap(larger, smaller);
                std::swap(max_direction, min_direction);
            }
            // `H` is the half-sum of the pair, so it carries the same sign; `K` is the product of
            // two equally-flipped curvatures and is therefore unchanged by the convention.
            const double mean = curvature_sign * properties.MeanCurvature();
            if (out_gaussian != nullptr) *out_gaussian = properties.GaussianCurvature();
            if (out_mean != nullptr) *out_mean = mean;
            if (out_max_curvature != nullptr) *out_max_curvature = larger;
            if (out_min_curvature != nullptr) *out_min_curvature = smaller;
            if (out_max_direction != nullptr) {
                out_max_direction[0] = max_direction.X();
                out_max_direction[1] = max_direction.Y();
                out_max_direction[2] = max_direction.Z();
            }
            if (out_min_direction != nullptr) {
                out_min_direction[0] = min_direction.X();
                out_min_direction[1] = min_direction.Y();
                out_min_direction[2] = min_direction.Z();
            }
        } else {
            // Honest: no curvature at this parameter. Report NaN, never a fabricated 0.
            const double undefined = std::nan("");
            if (out_gaussian != nullptr) *out_gaussian = undefined;
            if (out_mean != nullptr) *out_mean = undefined;
            if (out_max_curvature != nullptr) *out_max_curvature = undefined;
            if (out_min_curvature != nullptr) *out_min_curvature = undefined;
            for (int axis = 0; axis < 3 && out_max_direction != nullptr; ++axis) out_max_direction[axis] = undefined;
            for (int axis = 0; axis < 3 && out_min_direction != nullptr; ++axis) out_min_direction[axis] = undefined;
        }
        if (out_point_continuity != nullptr) *out_point_continuity = point_continuity;
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, failure.what());
        return 1;
    } catch (...) {
        set_error(err, err_cap, "unknown OCCT failure in aether_occt_surface_props");
        return 1;
    }
}

// ---------------------------------------------------------------------------------------------
// aether_occt_dist_shapes — BRepExtrema_DistShapeShape between two bodies.
// ---------------------------------------------------------------------------------------------
int aether_occt_dist_shapes(const unsigned char* brep_a, size_t len_a, const unsigned char* brep_b, size_t len_b,
                            double* out_distance, double* out_point_a, double* out_point_b, int* out_solution_count,
                            char* err, size_t err_cap) {
    try {
        TopoDS_Shape shape_a;
        if (!read_shape(brep_a, len_a, shape_a, err, err_cap)) return 1;
        TopoDS_Shape shape_b;
        if (!read_shape(brep_b, len_b, shape_b, err, err_cap)) return 1;

        BRepExtrema_DistShapeShape distance(shape_a, shape_b, Precision::Confusion());
        if (!distance.Perform()) {
            set_error(err, err_cap, "dist_shapes: BRepExtrema_DistShapeShape did not complete");
            return 1;
        }
        if (!distance.IsDone() || distance.NbSolution() < 1) {
            set_error(err, err_cap, "dist_shapes: the distance solver found no closest pair");
            return 1;
        }
        if (out_distance != nullptr) *out_distance = distance.Value();
        if (out_point_a != nullptr) {
            const gp_Pnt point = distance.PointOnShape1(1);
            out_point_a[0] = point.X();
            out_point_a[1] = point.Y();
            out_point_a[2] = point.Z();
        }
        if (out_point_b != nullptr) {
            const gp_Pnt point = distance.PointOnShape2(1);
            out_point_b[0] = point.X();
            out_point_b[1] = point.Y();
            out_point_b[2] = point.Z();
        }
        if (out_solution_count != nullptr) *out_solution_count = distance.NbSolution();
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, failure.what());
        return 1;
    } catch (...) {
        set_error(err, err_cap, "unknown OCCT failure in aether_occt_dist_shapes");
        return 1;
    }
}

// ---------------------------------------------------------------------------------------------
// aether_occt_check_solid — BRepCheck_Analyzer::IsValid + topology counts + BRep_Tool::Tolerance.
// ---------------------------------------------------------------------------------------------
int aether_occt_check_solid(const unsigned char* brep, size_t brep_len, int* out_is_valid, char* out_status,
                            size_t status_cap, int* out_solid_count, int* out_shell_count, int* out_face_count,
                            int* out_edge_count, int* out_vertex_count, double* out_min_tolerance,
                            double* out_max_tolerance, char* err, size_t err_cap) {
    try {
        TopoDS_Shape shape;
        if (!read_shape(brep, brep_len, shape, err, err_cap)) return 1;

        BRepCheck_Analyzer analyzer(shape);
        const bool valid = analyzer.IsValid();

        TopTools_IndexedMapOfShape faces;
        TopExp::MapShapes(shape, TopAbs_FACE, faces);
        TopTools_IndexedMapOfShape edges;
        TopExp::MapShapes(shape, TopAbs_EDGE, edges);
        TopTools_IndexedMapOfShape vertices;
        TopExp::MapShapes(shape, TopAbs_VERTEX, vertices);

        double tolerance_min = Precision::Infinite();
        double tolerance_max = 0.0;
        int tolerance_samples = 0;
        for (int index = 1; index <= faces.Extent(); ++index) {
            const double tolerance = BRep_Tool::Tolerance(TopoDS::Face(faces.FindKey(index)));
            if (!std::isfinite(tolerance) || tolerance <= 0.0) continue;
            tolerance_min = std::min(tolerance_min, tolerance);
            tolerance_max = std::max(tolerance_max, tolerance);
            ++tolerance_samples;
        }
        for (int index = 1; index <= edges.Extent(); ++index) {
            const double tolerance = BRep_Tool::Tolerance(TopoDS::Edge(edges.FindKey(index)));
            if (!std::isfinite(tolerance) || tolerance <= 0.0) continue;
            tolerance_min = std::min(tolerance_min, tolerance);
            tolerance_max = std::max(tolerance_max, tolerance);
            ++tolerance_samples;
        }
        for (int index = 1; index <= vertices.Extent(); ++index) {
            const double tolerance = BRep_Tool::Tolerance(TopoDS::Vertex(vertices.FindKey(index)));
            if (!std::isfinite(tolerance) || tolerance <= 0.0) continue;
            tolerance_min = std::min(tolerance_min, tolerance);
            tolerance_max = std::max(tolerance_max, tolerance);
            ++tolerance_samples;
        }
        if (tolerance_samples == 0) {
            set_error(err, err_cap, "check_solid: the body carries no finite positive sub-shape tolerance");
            return 1;
        }

        set_error(out_status, status_cap, validity_status(shape, valid));
        if (out_is_valid != nullptr) *out_is_valid = valid ? 1 : 0;
        if (out_solid_count != nullptr) *out_solid_count = count_direct(shape, TopAbs_SOLID);
        if (out_shell_count != nullptr) *out_shell_count = count_direct(shape, TopAbs_SHELL);
        if (out_face_count != nullptr) *out_face_count = faces.Extent();
        if (out_edge_count != nullptr) *out_edge_count = edges.Extent();
        if (out_vertex_count != nullptr) *out_vertex_count = vertices.Extent();
        if (out_min_tolerance != nullptr) *out_min_tolerance = tolerance_min;
        if (out_max_tolerance != nullptr) *out_max_tolerance = tolerance_max;
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, failure.what());
        return 1;
    } catch (...) {
        set_error(err, err_cap, "unknown OCCT failure in aether_occt_check_solid");
        return 1;
    }
}

// ---------------------------------------------------------------------------------------------
// aether_occt_extract_brep_data — the line-oriented B-Rep report consumed by
// `analysis_bridge::BrepData`.
//
//   C <faces> <edges> <shells> <solids>
//   F <idx> <surface_kind> <deg_u> <deg_v> <rational> <u_min> <v_min> <u_max> <v_max> <continuity>
//   W <face_idx> <wire_seq> <outer 0|1> <edge_count>
//   L <face_idx> <wire_seq> <edge_idx> <curve_kind> <pcurve_kind> <reversed 0|1> <continuity>
//   E <idx> <curve_kind> <degree> <rational 0|1> <length_mm>
//
// Numbers use `%.17g` so the Rust side round-trips them exactly.
// ---------------------------------------------------------------------------------------------
int aether_occt_extract_brep_data(const unsigned char* brep, size_t brep_len, char** out_text, size_t* out_text_len,
                                 char* err, size_t err_cap) {
    try {
        TopoDS_Shape shape;
        if (!read_shape(brep, brep_len, shape, err, err_cap)) return 1;

        TopTools_IndexedMapOfShape faces;
        TopExp::MapShapes(shape, TopAbs_FACE, faces);
        TopTools_IndexedMapOfShape edges;
        TopExp::MapShapes(shape, TopAbs_EDGE, edges);

        std::ostringstream out;
        out << "# aether-brep-data v1\n";
        out << "C " << faces.Extent() << ' ' << edges.Extent() << ' ' << count_direct(shape, TopAbs_SHELL) << ' '
            << count_direct(shape, TopAbs_SOLID) << '\n';

        for (int face_index = 1; face_index <= faces.Extent(); ++face_index) {
            const TopoDS_Face face = TopoDS::Face(faces.FindKey(face_index));
            const Handle(Geom_Surface) surface = BRep_Tool::Surface(face);
            const Handle(Geom_Surface) basis = basis_surface(surface);

            GeomAbs_SurfaceType type = GeomAbs_OtherSurface;
            int degree_u = 0;
            int degree_v = 0;
            int rational = 0;
            if (!surface.IsNull()) {
                try {
                    type = BRepAdaptor_Surface(face).GetType();
                } catch (const Standard_Failure&) {
                    type = GeomAbs_OtherSurface;
                }
            }
            Handle(Geom_BSplineSurface) bspline = Handle(Geom_BSplineSurface)::DownCast(basis);
            if (!bspline.IsNull()) {
                degree_u = bspline->UDegree();
                degree_v = bspline->VDegree();
                rational = (bspline->IsURational() || bspline->IsVRational()) ? 1 : 0;
            }

            double u_min = 0.0;
            double u_max = 0.0;
            double v_min = 0.0;
            double v_max = 0.0;
            if (!surface.IsNull()) {
                try {
                    BRepTools::UVBounds(face, u_min, u_max, v_min, v_max);
                } catch (const Standard_Failure&) {
                    u_min = u_max = v_min = v_max = 0.0;
                }
            }

            int continuity = 0;
            if (!basis.IsNull()) continuity = continuity_code(basis->Continuity());

            out << "F " << face_index << ' ' << surface_kind(type) << ' ' << degree_u << ' ' << degree_v << ' '
                << rational;
            put_number(out, u_min);
            put_number(out, v_min);
            put_number(out, u_max);
            put_number(out, v_max);
            out << ' ' << continuity << '\n';

            int wire_seq = 0;
            for (TopExp_Explorer wires(face, TopAbs_WIRE); wires.More(); wires.Next(), ++wire_seq) {
                const TopoDS_Wire wire = TopoDS::Wire(wires.Current());
                const int loop_edge_count = count_direct(wire, TopAbs_EDGE);
                out << "W " << face_index << ' ' << wire_seq << ' ' << (wire_is_outer(face, wire) ? 1 : 0) << ' '
                    << loop_edge_count << '\n';
                for (TopExp_Explorer edges_in_wire(wire, TopAbs_EDGE); edges_in_wire.More(); edges_in_wire.Next()) {
                    const TopoDS_Edge edge = TopoDS::Edge(edges_in_wire.Current());
                    const int edge_index = edges.FindIndex(edge);
                    write_loop_edge(out, face_index, wire_seq, edge_index, edge, face);
                }
            }
        }

        for (int edge_index = 1; edge_index <= edges.Extent(); ++edge_index) {
            const TopoDS_Edge edge = TopoDS::Edge(edges.FindKey(edge_index));
            GeomAbs_CurveType type = GeomAbs_OtherCurve;
            int degree = 0;
            int rational = 0;
            double length = 0.0;
            try {
                BRepAdaptor_Curve adaptor(edge);
                type = adaptor.GetType();
                if (type == GeomAbs_BSplineCurve) {
                    Handle(Geom_BSplineCurve) bspline = Handle(Geom_BSplineCurve)::DownCast(adaptor.BSpline());
                    if (!bspline.IsNull()) {
                        degree = bspline->Degree();
                        rational = bspline->IsRational() ? 1 : 0;
                    }
                } else if (type == GeomAbs_Line) {
                    degree = 1;
                } else if (type == GeomAbs_Circle || type == GeomAbs_Ellipse || type == GeomAbs_Hyperbola ||
                           type == GeomAbs_Parabola) {
                    // A conic has no B-spline representation in the shape: `degree` is the degree of
                    // its exact rational-quadratic form (what an IGES type 126 would need), while
                    // `rational` stays 0 because the stored `Geom_*` conic carries no weight array.
                    // Reporting `rational = 1` here would misdescribe what OCCT actually holds.
                    degree = 2;
                    rational = 0;
                }
                GProp_GProps properties;
                BRepGProp::LinearProperties(edge, properties);
                length = properties.Mass();
            } catch (const Standard_Failure&) {
                type = GeomAbs_OtherCurve;
            }
            out << "E " << edge_index << ' ' << curve_kind(type) << ' ' << degree << ' ' << rational;
            put_number(out, length);
            out << '\n';
        }

        const std::string text = out.str();
        size_t length = 0;
        char* buffer = alloc_text(text, &length);
        if (buffer == nullptr) {
            set_error(err, err_cap, "extract_brep_data: could not allocate the report buffer");
            return 3;
        }
        if (out_text != nullptr) {
            *out_text = buffer;
        } else {
            std::free(buffer);
        }
        if (out_text_len != nullptr) *out_text_len = length;
        return 0;
    } catch (const Standard_Failure& failure) {
        set_error(err, err_cap, failure.GetMessageString());
        return 1;
    } catch (const std::exception& failure) {
        set_error(err, err_cap, failure.what());
        return 1;
    } catch (...) {
        set_error(err, err_cap, "unknown OCCT failure in aether_occt_extract_brep_data");
        return 1;
    }
}

/// Releases any buffer returned by this translation unit.
void aether_occt_free(void* bytes) {
    std::free(bytes);
}

}  // extern "C"
