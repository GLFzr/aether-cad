struct GhostUniforms {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    time_sec: f32,
    is_union_op: u32,
    pad0: u32,
    pad1: u32,
};

@group(0) @binding(0)
var<uniform> ghost: GhostUniforms;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) dist_to_intersection: f32,
};

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) dist_to_edge: f32,
};

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip_pos = ghost.view_proj * vec4<f32>(in.position, 1.0);
    out.world_pos = in.position;
    out.world_normal = normalize(in.normal);
    out.dist_to_edge = in.dist_to_intersection;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let v = normalize(ghost.camera_pos.xyz - in.world_pos);
    let fresnel = pow(1.0 - abs(dot(n, v)), 2.2);

    var tint = vec3<f32>(0.92, 0.12, 0.30); // Crimson subtract ghost
    if (ghost.is_union_op != 0u) {
        tint = vec3<f32>(0.12, 0.85, 0.45); // Emerald union ghost
    }

    let pulse = 0.5 + 0.5 * sin(ghost.time_sec * 4.0);
    let seam_glow = smoothstep(1.5, 0.0, in.dist_to_edge) * (0.65 + 0.35 * pulse);
    let col = mix(tint, vec3<f32>(1.0, 0.68, 0.25), seam_glow);
    let alpha = clamp(0.28 + 0.48 * fresnel + 0.4 * seam_glow, 0.15, 0.92);
    return vec4<f32>(col, alpha);
}
