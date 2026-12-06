//! The catalog: dimension tables, query API and the two part emitters.
//!
//! The catalog is loaded from `data/standards.json`, which is compiled into the library. Loading
//! validates every row by building its recipe, so a catalog instance is a promise that **every**
//! part it hands out has a constructible parametric recipe — an unbuildable size can never reach a
//! caller.
//!
//! A [`StandardPart`] is never a stored model. `recipe()` regenerates its operations from the row's
//! dimensions on every call, and the geometry is produced either through the kernel trait
//! ([`StandardPart::build_handle`]) or as an `.aether` fragment ([`StandardPart::aether_module_source`])
//! that an ordinary `part(...)` declaration can reference.

use std::collections::BTreeMap;

use serde::Deserialize;

use aether_contracts::GeometryKernelTrait;
use aether_kernel::brep::BRepSolid;
use aether_kernel::tessellator::HybridGeometryKernel;

use crate::error::{Result, StandardsError};
use crate::generators::{build_recipe, GENERATOR_NAMES};
use crate::recipe::PartRecipe;

/// The four kinds of thing the library ships.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    /// Screws, bolts, nuts, washers.
    Fastener,
    /// RHS / SHS / CHS structural hollow sections.
    Profile,
    /// Bearing envelopes.
    Bearing,
    /// Angle brackets and plates that join other parts.
    Connector,
}

impl Category {
    /// Every category, in catalog order.
    pub const ALL: [Category; 4] = [
        Category::Fastener,
        Category::Profile,
        Category::Bearing,
        Category::Connector,
    ];

    /// The stable lower-case name used by the data file and the query API.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fastener => "fastener",
            Self::Profile => "profile",
            Self::Bearing => "bearing",
            Self::Connector => "connector",
        }
    }

    /// Parse the data-file spelling, refusing anything else with the list of valid names.
    pub fn parse(name: &str) -> Result<Self> {
        let normalised = name.trim().to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|category| category.as_str() == normalised)
            .ok_or_else(|| StandardsError::UnknownCategory {
                category: name.to_string(),
                available: Self::ALL.iter().map(|c| c.as_str().to_string()).collect(),
            })
    }
}

impl std::fmt::Display for Category {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

// ---------------------------------------------------------------------------
// Data file
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct StandardsFile {
    #[allow(dead_code)]
    schema: String,
    #[allow(dead_code)]
    note: Option<String>,
    families: Vec<FamilyRow>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct FamilyRow {
    pub(crate) family: String,
    pub(crate) category: String,
    pub(crate) subcategory: String,
    pub(crate) standard: String,
    pub(crate) title: String,
    pub(crate) material: Option<String>,
    #[serde(default)]
    pub(crate) part_number_prefix: Option<String>,
    pub(crate) generator: String,
    pub(crate) sizes: Vec<SizeRow>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SizeRow {
    pub(crate) designation: String,
    #[serde(flatten)]
    pub(crate) dimensions: BTreeMap<String, f64>,
}

/// The embedded dimension table (compiled into the binary; no runtime file dependency).
pub const EMBEDDED_DIMENSION_TABLE: &str = include_str!("../data/standards.json");

// ---------------------------------------------------------------------------
// Standard part
// ---------------------------------------------------------------------------

/// One standard part: a family identity plus one row of its dimension series.
#[derive(Debug, Clone)]
pub struct StandardPart {
    catalog_id: String,
    family: String,
    category: Category,
    subcategory: String,
    standard: String,
    title: String,
    material: Option<String>,
    generator: String,
    designation: String,
    dimensions: BTreeMap<String, f64>,
}

impl StandardPart {
    /// The catalog identity, `FAMILY-DESIGNATION` (e.g. `ISO4762-M8x30`). This is also the part
    /// number written into an assembly BOM.
    pub fn catalog_id(&self) -> &str {
        &self.catalog_id
    }

    /// The family key (e.g. `iso4762`).
    pub fn family(&self) -> &str {
        &self.family
    }

    /// The category this part belongs to.
    pub fn category(&self) -> Category {
        self.category
    }

    /// The family's sub-category (e.g. `socket_head_cap_screw`).
    pub fn subcategory(&self) -> &str {
        &self.subcategory
    }

    /// The governing standard, as written in the tables (e.g. `ISO 4762`).
    pub fn standard(&self) -> &str {
        &self.standard
    }

    /// The human-readable family title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The declared material, when the family names one.
    pub fn material(&self) -> Option<&str> {
        self.material.as_deref()
    }

    /// The size designation inside the family (e.g. `M8x30`).
    pub fn designation(&self) -> &str {
        &self.designation
    }

    /// The row's dimensions, mm.
    pub fn dimensions(&self) -> &BTreeMap<String, f64> {
        &self.dimensions
    }

    /// The parametric shape of this part, regenerated from its dimension row.
    pub fn recipe(&self) -> Result<PartRecipe> {
        build_recipe(&self.generator, &self.family, &self.designation, &self.dimensions)
    }

    /// Build the part through the kernel trait and return the solid handle.
    ///
    /// The excited geometry is real B-Rep: an extruded profile or cylinder, cut/united by the
    /// kernel's exact booleans. It is never a bounding box.
    pub fn build_handle(&self, kernel: &dyn GeometryKernelTrait) -> Result<u64> {
        let recipe = self.recipe()?;
        recipe.execute(kernel).map_err(|reason| StandardsError::Geometry {
            family: self.family.clone(),
            designation: self.designation.clone(),
            reason,
        })
    }

    /// Build the part and return its solid (geometry plus the kernel's volume/surface/bbox).
    pub fn build_solid(&self, kernel: &HybridGeometryKernel) -> Result<BRepSolid> {
        let handle = self.build_handle(kernel)?;
        let state = kernel.get_solid(handle).map_err(|reason| StandardsError::Geometry {
            family: self.family.clone(),
            designation: self.designation.clone(),
            reason,
        })?;
        Ok(state.solid.clone())
    }

    /// Emit the part as a standalone `.aether` module that declares it through `part(...)`.
    ///
    /// This is what makes a library part a first-class model element: the fragment is the same
    /// sketches/`let` pipeline a hand-written model would use, and the trailing `part(...)` is the
    /// ordinary WP-D2 entry with the catalog id as its part number.
    pub fn aether_module_source(&self) -> Result<String> {
        let mut source = String::new();
        let solid = self.emit_geometry(&self.catalog_id, &mut source)?;
        source.push_str(&self.part_declaration(&solid, "part_1"));
        Ok(source)
    }

    /// Emit just the `sketch`/`let` pipelines of this part and return the final solid variable.
    ///
    /// `namespace` keeps names unique when several standard parts share one assembly module.
    pub fn emit_geometry(&self, namespace: &str, out: &mut String) -> Result<String> {
        self.recipe()?.emit_dsl(namespace, out)
    }

    /// The `part("...", solid = ...)` declaration referencing an emitted solid variable.
    pub fn part_declaration(&self, solid_var: &str, instance_name: &str) -> String {
        let mut declaration = format!(
            "part(\"{}\", solid = {solid_var}, part_number = \"{}\"",
            instance_name, self.catalog_id
        );
        if let Some(material) = &self.material {
            declaration.push_str(&format!(", material = \"{material}\""));
        }
        declaration.push_str(");\n");
        declaration
    }
}

// ---------------------------------------------------------------------------
// Catalog
// ---------------------------------------------------------------------------

/// The loaded standard-part library.
#[derive(Debug, Clone)]
pub struct Catalog {
    parts: Vec<StandardPart>,
}

impl Catalog {
    /// Parse the embedded dimension table and validate every row.
    ///
    /// Validation is not cosmetic: it builds each part's recipe, so a malformed row or an
    /// unimplemented generator is an explicit load error instead of a part that fails later inside
    /// an assembly.
    pub fn load() -> Result<Self> {
        Self::from_json(EMBEDDED_DIMENSION_TABLE)
    }

    /// Load a catalog from `standards.json` text (the embedded table in production; a fixture in
    /// tests that must prove malformed data is refused).
    pub fn from_json(json: &str) -> Result<Self> {
        let file: StandardsFile = serde_json::from_str(json)
            .map_err(|error| StandardsError::Metadata(format!("cannot parse the dimension table: {error}")))?;
        let mut parts = Vec::new();
        for family in &file.families {
            let category = Category::parse(&family.category)?;
            if !GENERATOR_NAMES.contains(&family.generator.as_str()) {
                return Err(StandardsError::UnknownGenerator {
                    family: family.family.clone(),
                    generator: family.generator.clone(),
                });
            }
            if family.sizes.is_empty() {
                return Err(StandardsError::Metadata(format!(
                    "family '{}' declares no sizes",
                    family.family
                )));
            }
            let prefix = family
                .part_number_prefix
                .clone()
                .unwrap_or_else(|| family.family.to_ascii_uppercase());
            for size in &family.sizes {
                // A size designation that already carries the family prefix (profiles: `CHS42.4x3.2`)
                // is the part number as written; otherwise the prefix qualifies it (`ISO4762-M8x30`).
                let catalog_id = if size.designation.starts_with(&prefix) {
                    size.designation.clone()
                } else {
                    format!("{prefix}-{}", size.designation)
                };
                let part = StandardPart {
                    catalog_id,
                    family: family.family.clone(),
                    category,
                    subcategory: family.subcategory.clone(),
                    standard: family.standard.clone(),
                    title: family.title.clone(),
                    material: family.material.clone(),
                    generator: family.generator.clone(),
                    designation: size.designation.clone(),
                    dimensions: size.dimensions.clone(),
                };
                // Fail closed: an unbuildable row is a broken catalog, not a part that errors on use.
                part.recipe()?;
                parts.push(part);
            }
        }
        if parts.is_empty() {
            return Err(StandardsError::Metadata(
                "the dimension table contains no parts".to_string(),
            ));
        }
        Ok(Self { parts })
    }

    /// Every part, in table order (families in file order, sizes in series order).
    pub fn parts(&self) -> &[StandardPart] {
        &self.parts
    }

    /// Number of parts in the catalog.
    pub fn len(&self) -> usize {
        self.parts.len()
    }

    /// True when the catalog is empty (never true for a successfully loaded catalog).
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// Every part of one category, in table order.
    pub fn by_category(&self, category: Category) -> Vec<&StandardPart> {
        self.parts.iter().filter(|part| part.category() == category).collect()
    }

    /// The family names in table order, without duplicates.
    pub fn families(&self) -> Vec<&str> {
        let mut seen: Vec<&str> = Vec::new();
        for part in &self.parts {
            if !seen.contains(&part.family()) {
                seen.push(part.family());
            }
        }
        seen
    }

    /// Every part of one family, or [`StandardsError::UnknownFamily`] naming the known families.
    pub fn by_family(&self, family: &str) -> Result<Vec<&StandardPart>> {
        let needle = family.trim().to_ascii_lowercase();
        let parts: Vec<&StandardPart> = self
            .parts
            .iter()
            .filter(|part| part.family().eq_ignore_ascii_case(&needle))
            .collect();
        if parts.is_empty() {
            return Err(StandardsError::UnknownFamily {
                family: family.to_string(),
                available: self.families().into_iter().map(str::to_string).collect(),
            });
        }
        Ok(parts)
    }

    /// Look one size up inside a family.
    ///
    /// An unknown family and an unknown designation are distinct errors: the first names the
    /// families that exist, the second names the sizes the family has.
    pub fn find(&self, family: &str, designation: &str) -> Result<&StandardPart> {
        let family_parts = self.by_family(family)?;
        let normalised = designation.trim().to_ascii_lowercase();
        family_parts
            .iter()
            .copied()
            .find(|part| part.designation().eq_ignore_ascii_case(&normalised))
            .ok_or_else(|| StandardsError::UnknownSize {
                family: family.to_string(),
                designation: designation.to_string(),
                available: family_parts.iter().map(|part| part.designation().to_string()).collect(),
            })
    }

    /// Look a part up by its catalog id (`ISO4762-M8x30`), or refuse with the known ids of its family.
    pub fn find_id(&self, catalog_id: &str) -> Result<&StandardPart> {
        if let Some(part) = self
            .parts
            .iter()
            .find(|part| part.catalog_id().eq_ignore_ascii_case(catalog_id.trim()))
        {
            return Ok(part);
        }
        let family = catalog_id.split('-').next().unwrap_or_default().to_ascii_lowercase();
        let available = self
            .by_family(&family)
            .map(|parts| {
                parts
                    .iter()
                    .map(|part| part.catalog_id().to_string())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(|_| self.parts.iter().map(|part| part.catalog_id().to_string()).collect());
        Err(StandardsError::UnknownSize {
            family,
            designation: catalog_id.to_string(),
            available,
        })
    }

    /// Substring search over family, standard, designation and title (case-insensitive).
    ///
    /// This is the "find me something like M8" query; it never invents a part, it only ranks the
    /// catalog rows that already exist.
    pub fn search(&self, query: &str) -> Vec<&StandardPart> {
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return self.parts.iter().collect();
        }
        self.parts
            .iter()
            .filter(|part| {
                part.family().to_ascii_lowercase().contains(&needle)
                    || part.designation().to_ascii_lowercase().contains(&needle)
                    || part.standard().to_ascii_lowercase().contains(&needle)
                    || part.title().to_ascii_lowercase().contains(&needle)
                    || part.subcategory().to_ascii_lowercase().contains(&needle)
            })
            .collect()
    }

    /// A one-line-per-part listing, used by the evidence log of the catalog witness.
    pub fn summary(&self) -> Vec<String> {
        self.parts
            .iter()
            .map(|part| {
                let dimensions = part
                    .dimensions()
                    .iter()
                    .map(|(key, value)| format!("{key}={}", crate::recipe::num(*value)))
                    .collect::<Vec<_>>()
                    .join(" ");
                format!(
                    "{} [{}] {} | {} {} | {}",
                    part.catalog_id(),
                    part.category(),
                    part.standard(),
                    part.subcategory(),
                    part.designation(),
                    dimensions
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_loads_and_every_row_builds_a_recipe() {
        let catalog = Catalog::load().expect("the embedded dimension table must load");
        assert!(
            catalog.len() >= 50,
            "the library must ship at least 50 standard parts, got {}",
            catalog.len()
        );
        for part in catalog.parts() {
            part.recipe()
                .unwrap_or_else(|error| panic!("part {} must have a constructible recipe: {error}", part.catalog_id()));
        }
    }

    #[test]
    fn unknown_family_size_and_category_are_explicit_errors() {
        let catalog = Catalog::load().expect("catalog");
        let error = catalog.find("iso9999", "M8").unwrap_err();
        assert!(matches!(error, StandardsError::UnknownFamily { .. }), "{error}");
        let error = catalog.find("iso4762", "M99x10").unwrap_err();
        match &error {
            StandardsError::UnknownSize { available, .. } => {
                assert!(available.iter().any(|size| size == "M8x30"));
            }
            other => panic!("expected UnknownSize, got {other}"),
        }
        let error = Category::parse("consumable").unwrap_err();
        assert!(matches!(error, StandardsError::UnknownCategory { .. }), "{error}");
    }

    #[test]
    fn a_dimension_row_with_a_non_positive_value_is_refused() {
        let json = r#"{
            "schema": "aether-standards/1.0",
            "families": [{
                "family": "broken",
                "category": "fastener",
                "subcategory": "plain_washer",
                "standard": "none",
                "title": "broken washer",
                "material": "steel",
                "generator": "plain_washer",
                "sizes": [{ "designation": "X1", "d1": 8.0, "d2": -16.0, "h": 1.6 }]
            }]
        }"#;
        let error = Catalog::from_json(json).unwrap_err();
        assert!(
            matches!(error, StandardsError::InvalidParameter { ref parameter, .. } if parameter == "d2"),
            "{error}"
        );
    }

    #[test]
    fn a_physically_impossible_size_is_refused_not_silently_built() {
        let json = r#"{
            "schema": "aether-standards/1.0",
            "families": [{
                "family": "broken",
                "category": "profile",
                "subcategory": "square_hollow_section",
                "standard": "none",
                "title": "impossible tube",
                "material": "steel",
                "generator": "square_hollow_section",
                "sizes": [{ "designation": "X1", "w": 40.0, "h": 40.0, "t": 25.0, "L": 100.0 }]
            }]
        }"#;
        let error = Catalog::from_json(json).unwrap_err();
        assert!(matches!(error, StandardsError::InconsistentSize { .. }), "{error}");
    }
}
