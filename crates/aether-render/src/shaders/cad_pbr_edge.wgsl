struct CameraUniforms {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    hover_face_id: u32,
    selected_face_id: u32,
    pad0: u32,
    pad1: u32,
};

@group(0) @binding(0)
var<uniform> cam: CameraUniforms;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) dist_to_intersection: f32,
    @location(3) face_id: u32,
};

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) @interpolate(flat) face_id: u32,
};

@vertex
fn vs_main(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    out.clip_pos = cam.view_proj * vec4<f32>(in.position, 1.0);
    out.world_pos = in.position;
    out.world_normal = normalize(in.normal);
    out.face_id = in.face_id;
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let n = normalize(in.world_normal);
    let l1 = normalize(vec3<f32>(0.5, 0.7, 0.9));
    let l2 = normalize(vec3<f32>(-0.6, -0.4, 0.3));
    let v = normalize(cam.camera_pos.xyz - in.world_pos);
    let h = normalize(l1 + v);

    let diff = max(dot(n, l1), 0.0) * 0.75 + max(dot(n, l2), 0.0) * 0.25 + 0.15;
    let spec = pow(max(dot(n, h), 0.0), 48.0) * 0.45;
    var base = vec3<f32>(0.68, 0.73, 0.80);

    if (in.face_id == cam.hover_face_id && cam.hover_face_id != 0u) {
        base = vec3<f32>(0.15, 0.85, 0.98);
    } else if (in.face_id == cam.selected_face_id && cam.selected_face_id != 0u) {
        base = vec3<f32>(0.98, 0.68, 0.15);
    }

    let color = base * diff + vec3<f32>(spec);
    return vec4<f32>(color, 1.0);
}
