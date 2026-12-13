//! WP-20.3 shared fixtures.
//!
//! Kept in a subdirectory so Cargo does not compile it as its own test target; both the acceptance
//! suite and the measurement producer include it with
//! `#[path = "support/wp203_fixtures.rs"] mod fixtures;`, so there is exactly **one** copy of the
//! fixture and therefore exactly one byte count to quote in the report.

/// The lossless-rewriter fixture: comments, a blank line, a tab-indented pipe, a trailing comment
/// on a step's line and a trailing comment at the end of the file. Everything a naive "print the AST
/// again" rewriter would get wrong.
pub const WORKSHOP: &str = r#"// WP-20.3 lossless fixture - comments and formatting must survive
@param(group = "Body", min = 40mm, max = 300mm)
param plate_len = 120.0mm;

/* A block comment that a naive
   re-printer would chew up. */
let plate = extrude(width = plate_len, depth = 90.0mm, distance = 20.0mm)
    |> drill_hole(center = [60.0mm, 45.0mm, 0.0mm], diameter = 24.0mm, depth = 20.0mm)   // bore
	|> drill_hole(center = [20.0mm, 20.0mm, 0.0mm], diameter = 8.0mm, depth = 20.0mm)
    |> fillet(target = edges(convex && axis_max(+Z)), radius = 3.0mm);

// trailing comment at end of file, followed by a blank line
"#;
