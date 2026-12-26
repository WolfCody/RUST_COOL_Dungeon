// SPDX-License-Identifier: GPL-3.0-or-later
//! Index the original packed vertices on the host. Attribute bytes, seams,
//! winding and triangle order are part of the animation contract.
use std::{collections::HashMap, env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    for (name, source, stride, triangles, header) in [
        ("sword", "berserk/vertices.bin", 14, 7208, &[][..]),
        ("jack", "jack_the_ripper/vertices.bin", 12, 7718, &[]),
        ("katana", "moon_katana/katana_vertices.bin", 20, 1728, &[]),
        (
            "body",
            "black_Wolf_Dzek/body.bin",
            10,
            7318,
            b"DWB1\x96\x1c\0\0",
        ),
        (
            "arms",
            "black_Wolf_Dzek/arms.bin",
            10,
            880,
            b"DWZ2\xb8\x01\xb8\x01",
        ),
    ] {
        let path = format!("assets/models/{source}");
        println!("cargo:rerun-if-changed={path}");
        let bytes = fs::read(&path)?;
        assert!(bytes.starts_with(header), "bad header in {source}");
        let vertices = &bytes[header.len()..];
        assert_eq!(vertices.len(), triangles * 3 * stride, "{source}");
        let mut ids = HashMap::new();
        let mut table = Vec::new();
        let mut indices = Vec::with_capacity(triangles * 6);
        // Adjacent corners often use the previous vertex or the next one.
        // Wrapping differences allow both directions with a fixed two bytes.
        let mut previous = 0_u16;
        for vertex in vertices.chunks_exact(stride) {
            // First occurrence determines the index, independent of map order.
            let id = ids.entry(vertex).or_insert_with(|| {
                let id = u16::try_from(table.len() / stride).expect("vertex table exceeds u16");
                table.extend_from_slice(vertex);
                id
            });
            indices.extend_from_slice(&id.wrapping_sub(previous).to_le_bytes());
            previous = *id;
        }
        fs::write(out.join(format!("{name}.indices")), indices)?;
        fs::write(out.join(format!("{name}.table")), table)?;
    }
    Ok(())
}
