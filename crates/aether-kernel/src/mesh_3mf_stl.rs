use aether_contracts::TessellatedSolidContract;
use crc32fast::Hasher;
use std::fmt::Write;

/// Export a tessellated solid to ASCII STL.
pub fn export_ascii_stl(name: &str, mesh: &TessellatedSolidContract) -> String {
    let mut out = String::with_capacity(mesh.indices.len() * 48);
    writeln!(out, "solid {}", name).unwrap();
    for tri in mesh.indices.as_chunks::<3>().0 {
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        let nx = mesh.normals[i0 * 3];
        let ny = mesh.normals[i0 * 3 + 1];
        let nz = mesh.normals[i0 * 3 + 2];
        writeln!(out, "  facet normal {:.6} {:.6} {:.6}", nx, ny, nz).unwrap();
        writeln!(out, "    outer loop").unwrap();
        for idx in [i0, i1, i2] {
            writeln!(
                out,
                "      vertex {:.6} {:.6} {:.6}",
                mesh.positions[idx * 3],
                mesh.positions[idx * 3 + 1],
                mesh.positions[idx * 3 + 2]
            )
            .unwrap();
        }
        writeln!(out, "    endloop").unwrap();
        writeln!(out, "  endfacet").unwrap();
    }
    writeln!(out, "endsolid {}", name).unwrap();
    out
}

/// Export a tessellated solid to an ISO/IEC 25422 compliant `.3mf` OPC ZIP container (STORED compression).
pub fn export_3mf_bytes(name: &str, mesh: &TessellatedSolidContract) -> Vec<u8> {
    let content_types = r#"<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/>
</Types>"#;

    let rels = r#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>
</Relationships>"#;

    let mut model_xml = String::with_capacity(mesh.positions.len() * 16 + 1024);
    writeln!(model_xml, r#"<?xml version="1.0" encoding="UTF-8"?>"#).unwrap();
    writeln!(
        model_xml,
        r#"<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">"#
    )
    .unwrap();
    writeln!(model_xml, r#"  <resources>"#).unwrap();
    writeln!(
        model_xml,
        r#"    <object id="1" name="{}" type="model">"#,
        name
    )
    .unwrap();
    writeln!(model_xml, r#"      <mesh>"#).unwrap();
    writeln!(model_xml, r#"        <vertices>"#).unwrap();
    for v in mesh.positions.as_chunks::<3>().0 {
        writeln!(
            model_xml,
            r#"          <vertex x="{:.6}" y="{:.6}" z="{:.6}"/>"#,
            v[0], v[1], v[2]
        )
        .unwrap();
    }
    writeln!(model_xml, r#"        </vertices>"#).unwrap();
    writeln!(model_xml, r#"        <triangles>"#).unwrap();
    for tri in mesh.indices.as_chunks::<3>().0 {
        writeln!(
            model_xml,
            r#"          <triangle v1="{}" v2="{}" v3="{}"/>"#,
            tri[0], tri[1], tri[2]
        )
        .unwrap();
    }
    writeln!(model_xml, r#"        </triangles>"#).unwrap();
    writeln!(model_xml, r#"      </mesh>"#).unwrap();
    writeln!(model_xml, r#"    </object>"#).unwrap();
    writeln!(model_xml, r#"  </resources>"#).unwrap();
    writeln!(model_xml, r#"  <build><item objectid="1"/></build>"#).unwrap();
    writeln!(model_xml, r#"</model>"#).unwrap();

    build_stored_zip(&[
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", rels.as_bytes()),
        ("3D/3dmodel.model", model_xml.as_bytes()),
    ])
}

fn build_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut cd = Vec::new();
    for &(name, data) in entries {
        let local_offset = out.len() as u32;
        let mut hasher = Hasher::new();
        hasher.update(data);
        let crc = hasher.finalize();
        let size = data.len() as u32;
        let name_bytes = name.as_bytes();
        let name_len = name_bytes.len() as u16;

        // Local file header
        out.extend_from_slice(&0x04034b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // stored
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory header
        cd.extend_from_slice(&0x02014b50u32.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&crc.to_le_bytes());
        cd.extend_from_slice(&size.to_le_bytes());
        cd.extend_from_slice(&size.to_le_bytes());
        cd.extend_from_slice(&name_len.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(&local_offset.to_le_bytes());
        cd.extend_from_slice(name_bytes);
    }

    let cd_offset = out.len() as u32;
    let cd_size = cd.len() as u32;
    out.extend_from_slice(&cd);

    // End of central directory
    let count = entries.len() as u16;
    out.extend_from_slice(&0x06054b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}
