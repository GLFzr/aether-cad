struct ZebraUniforms {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    stripe_freq: f32,
    mode_curvature: u32,
    pad0: u32,
    pad1: u32,
};

@group(0) @binding(0)
var<uniform> zbuf: ZebraUniforms;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) curvature: f32,
};

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) curvature: f32,
};

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip_pos = zbuf.view_proj * vec4<f32>(in.position, 1.0);
    out.world_pos = in.position;
    out.world_normal = normalize(in.normal);
    out.curvature = in.curvature;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let v = normalize(zbuf.camera_pos.xyz - in.world_pos);
    let refl = reflect(-v, n);

    if (zbuf.mode_curvature != 0u) {
        let t = clamp(in.curvature * 0.5 + 0.5, 0.0, 1.0);
        let r = clamp(1.5 - abs(4.0 * t - 3.0), 0.0, 1.0);
        let g = clamp(1.5 - abs(4.0 * t - 2.0), 0.0, 1.0);
        let b = clamp(1.5 - abs(4.0 * t - 1.0), 0.0, 1.0);
        return vec4<f32>(r, g, b, 1.0);
    }

    let band = sin(refl.y * zbuf.stripe_freq * 6.2831853);
    let stripe = smoothstep(-0.08, 0.08, band);
    let c = mix(vec3<f32>(0.08, 0.10, 0.13), vec3<f32>(0.96, 0.98, 1.0), stripe);
    return vec4<f32>(c, 1.0);
}
