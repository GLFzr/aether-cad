//! AETHER-CAD standard-part / structural-profile library (WP-I6, register M25, 档 2).
//!
//! The library ships a **dimension-table-driven** catalog of at least 50 assemblable standard
//! parts: metric fasteners, RHS/SHS/CHS structural hollow sections, bearing envelopes and
//! connectors. It is explicitly *not* 50 hand-written models: each family has one parametric
//! generator ([`generators`]) and the library is the series of rows in `data/standards.json`.
//!
//! Three things are deliberately separated, so that "the catalog says this part is 1,247 mm³" and
//! "the assembly's `part(...)` says this part is 1,247 mm³" cannot drift apart:
//!
//! 1. **The rule** — [`recipe`]: a family generator returns an ordered list of kernel operations
//!    ([`recipe::Op`]). It is the single source of truth for the shape.
//! 2. **The geometry** — [`recipe::PartRecipe::execute`] drives `GeometryKernelTrait` directly, so a
//!    catalog entry produces a real exact B-Rep solid ([`StandardPart::build_solid`]). Nothing here
//!    is a bounding box or a stand-in mesh.
//! 3. **The model text** — [`recipe::PartRecipe::emit_dsl`] writes the equivalent `.aether`
//!    `sketch`/`let` pipelines, so the very same part is referenced by an ordinary
//!    `part("...", solid = <let>)` declaration and assembled by the WP-D2 entry
//!    ([`assembly_spec::assembly_module_source`]).
//!
//! # Query API
//!
//! ```
//! use aether_standards::{Catalog, Category};
//!
//! let catalog = Catalog::load().expect("the embedded dimension table must load");
//! assert!(catalog.len() >= 50);
//!
//! // by category
//! let fasteners = catalog.by_category(Category::Fastener);
//! assert!(!fasteners.is_empty());
//!
//! // by family + size
//! let screw = catalog.find("iso4762", "M8x30").expect("ISO 4762 M8x30 is in the series");
//! assert_eq!(screw.catalog_id(), "ISO4762-M8x30");
//!
//! // a size that is not in the tables is an explicit Err naming the sizes that are
//! let error = catalog.find("iso4762", "M7x30").unwrap_err();
//! assert!(error.to_string().contains("M8x30"));
//! ```
//!
//! # Known limitations (stated, not hidden)
//!
//! * **Threads are not modelled** (WP-I8 owns them): a screw's shaft is the nominal major diameter
//!   and a nut's bore is the approximate coarse-thread tapping-drill diameter (about `0.85 d`).
//! * **Hollow sections are square-cornered envelopes**: the outer corner radius and the wall
//!   thickness tolerance of EN 10219 are not modelled.
//! * **Bearings are envelopes**: one ring between bore and outside diameter; races and rolling
//!   elements are absent. Register M25 lists 「轴承仅包络」 as a gap and this library does **not**
//!   close it — the report books that item as `not_covered`. There is likewise no weld model and
//!   no structural analysis (M25's third item, also `not_covered`).
//! * **No DOF solver**: assembling is WP-D2's `part()`/`mate()` entry, which *measures* mates on the
//!   declared placements; moving parts to satisfy a mate belongs to WP-I3.

pub mod assembly_spec;
pub mod catalog;
pub mod error;
pub mod generators;
pub mod recipe;

pub use assembly_spec::{assembly_module_source, StandardMateSpec, StandardPartInstance};
pub use catalog::{Catalog, Category, StandardPart, EMBEDDED_DIMENSION_TABLE};
pub use error::{Result, StandardsError};
pub use recipe::{Op, PartRecipe};
