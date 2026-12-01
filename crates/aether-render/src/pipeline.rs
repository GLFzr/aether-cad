use naga::valid::{Capabilities, ValidationFlags, Validator};

pub const CAD_PBR_EDGE_WGSL: &str = include_str!("shaders/cad_pbr_edge.wgsl");
pub const GHOST_BOOLEAN_WGSL: &str = include_str!("shaders/ghost_boolean.wgsl");
pub const ZEBRA_CURVATURE_WGSL: &str = include_str!("shaders/zebra_curvature.wgsl");

pub fn validate_wgsl_shader(source: &str, name: &str) -> Result<(), String> {
    let module = naga::front::wgsl::parse_str(source)
        .map_err(|e| format!("WGSL parse error in {}: {}", name, e.emit_to_string(source)))?;
    let mut validator = Validator::new(ValidationFlags::all(), Capabilities::all());
    validator
        .validate(&module)
        .map_err(|e| format!("WGSL validation error in {}: {:?}", name, e))?;
    Ok(())
}

pub fn validate_all_shaders() -> Result<(), String> {
    validate_wgsl_shader(CAD_PBR_EDGE_WGSL, "cad_pbr_edge.wgsl")?;
    validate_wgsl_shader(GHOST_BOOLEAN_WGSL, "ghost_boolean.wgsl")?;
    validate_wgsl_shader(ZEBRA_CURVATURE_WGSL, "zebra_curvature.wgsl")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wgsl_shader_validation() {
        validate_all_shaders().expect("All 3 WGSL shaders must pass naga validation");
    }
}
