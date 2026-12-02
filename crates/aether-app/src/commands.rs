use aether_contracts::{ConstructiveStepSnapshot, TessellatedSolidContract};
use bytemuck::{Pod, Zeroable};

/// 64-byte aligned Zero-Copy Binary Mesh Header for Tauri / WebSocket IPC.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct BinaryMeshPacketHeader {
    pub magic: u32,   // 0x41455448 ("AETH")
    pub version: u32, // 1
    pub step_index: u32,
    pub vertex_count: u32,
    pub index_count: u32,
    pub triangle_count: u32,
    pub edge_polyline_float_count: u32,
    pub has_ghost_mesh: u32, // 0 or 1
    pub ghost_vertex_count: u32,
    pub ghost_index_count: u32,
    pub volume_after_mm3: f64,
    pub volume_delta_mm3: f64,
    pub reserved_padding: [u32; 2], // Exact 64-byte alignment
}

const _: () = assert!(std::mem::size_of::<BinaryMeshPacketHeader>() == 64);

/// Clear every heavy tessellation array of one solid while keeping its metadata slot.
fn clear_mesh_arrays(mesh: &mut TessellatedSolidContract) {
    mesh.positions.clear();
    mesh.normals.clear();
    mesh.dist_to_intersection.clear();
    mesh.indices.clear();
    mesh.triangle_face_ids.clear();
    mesh.edge_polylines.clear();
}

/// Strip the heavy `TessellatedSolidContract` arrays from a snapshot timeline.
///
/// Used by `POST /api/evaluate` when the caller passes `"include_mesh": false`:
/// the constructive metadata (step index, volumes, bbox, faces, edges, healing
/// warnings) stays intact so the timeline UI still works, while the bulk mesh
/// payload is dropped because the client pulls each step on demand from
/// `GET /api/snapshot/:i/binary`.
pub fn strip_snapshot_mesh_arrays(snapshots: &mut [ConstructiveStepSnapshot]) {
    for snap in snapshots.iter_mut() {
        clear_mesh_arrays(&mut snap.main_solid_mesh);
        if let Some(ghost) = snap.ghost_tool_mesh.as_mut() {
            clear_mesh_arrays(ghost);
        }
    }
}

pub fn pack_snapshot_to_binary_buffer(snap: &ConstructiveStepSnapshot) -> Vec<u8> {
    let m = &snap.main_solid_mesh;
    let v_count = (m.positions.len() / 3) as u32;
    let i_count = m.indices.len() as u32;
    let t_count = m.triangle_face_ids.len() as u32;
    let e_count = m.edge_polylines.len() as u32;

    let (has_ghost, gv_count, gi_count) = if let Some(g) = &snap.ghost_tool_mesh {
        (1u32, (g.positions.len() / 3) as u32, g.indices.len() as u32)
    } else {
        (0u32, 0u32, 0u32)
    };

    let header = BinaryMeshPacketHeader {
        magic: 0x41455448,
        version: 1,
        step_index: snap.step_index as u32,
        vertex_count: v_count,
        index_count: i_count,
        triangle_count: t_count,
        edge_polyline_float_count: e_count,
        has_ghost_mesh: has_ghost,
        ghost_vertex_count: gv_count,
        ghost_index_count: gi_count,
        volume_after_mm3: snap.volume_after_mm3,
        volume_delta_mm3: snap.volume_delta_mm3,
        reserved_padding: [0, 0],
    };

    let mut buf = Vec::with_capacity(64 + m.positions.len() * 12 + m.indices.len() * 4);
    buf.extend_from_slice(bytemuck::bytes_of(&header));
    buf.extend_from_slice(bytemuck::cast_slice(&m.positions));
    buf.extend_from_slice(bytemuck::cast_slice(&m.normals));
    buf.extend_from_slice(bytemuck::cast_slice(&m.dist_to_intersection));
    buf.extend_from_slice(bytemuck::cast_slice(&m.indices));
    buf.extend_from_slice(bytemuck::cast_slice(&m.triangle_face_ids));
    buf.extend_from_slice(bytemuck::cast_slice(&m.edge_polylines));

    if let Some(g) = &snap.ghost_tool_mesh {
        buf.extend_from_slice(bytemuck::cast_slice(&g.positions));
        buf.extend_from_slice(bytemuck::cast_slice(&g.normals));
        buf.extend_from_slice(bytemuck::cast_slice(&g.dist_to_intersection));
        buf.extend_from_slice(bytemuck::cast_slice(&g.indices));
    }
    buf
}
