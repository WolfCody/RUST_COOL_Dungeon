// SPDX-License-Identifier: GPL-3.0-or-later
//! Read directly from immutable library data. No expanded byte buffer is
//! needed between the host indexer and the existing GPU vertex writers.

pub(crate) struct PackedMesh {
    table: &'static [u8],
    indices: &'static [u8],
    stride: usize,
}

macro_rules! mesh {
    ($id:ident, $test:ident, $name:literal, $stride:literal, $count:literal, $src:literal, $skip:literal) => {
        pub(crate) const $id: PackedMesh = PackedMesh {
            table: include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".table")),
            indices: include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".indices"))
                as &[u8; $count * 6],
            stride: $stride,
        };
        #[cfg(test)]
        mod $test {
            #[test]
            fn original_order_and_all_attributes_round_trip() {
                let source = &include_bytes!(concat!("../assets/models/", $src))[$skip..];
                let mesh = &super::$id;
                assert!(mesh.table.len() + mesh.indices.len() < source.len());
                assert!(mesh.vertices().eq(source.chunks_exact($stride)));
                assert!(mesh.triangles().flatten().eq(source.chunks_exact($stride)));
            }
        }
    };
}

mesh!(SWORD, sword, "sword", 14, 7208, "berserk/vertices.bin", 0);
mesh!(
    JACK,
    jack,
    "jack",
    12,
    7718,
    "jack_the_ripper/vertices.bin",
    0
);
mesh!(
    KATANA,
    katana,
    "katana",
    20,
    1728,
    "moon_katana/katana_vertices.bin",
    0
);
mesh!(BODY, body, "body", 10, 7318, "black_Wolf_Dzek/body.bin", 8);
mesh!(ARMS, arms, "arms", 10, 880, "black_Wolf_Dzek/arms.bin", 8);

impl PackedMesh {
    fn vertex(&self, previous: &mut u16, delta: &[u8]) -> &'static [u8] {
        *previous = previous.wrapping_add(u16::from_le_bytes([delta[0], delta[1]]));
        let start = usize::from(*previous) * self.stride;
        &self.table[start..start + self.stride]
    }

    pub(crate) fn vertices(&self) -> impl Iterator<Item = &'static [u8]> + '_ {
        let mut previous = 0;
        self.indices
            .chunks_exact(2)
            .map(move |d| self.vertex(&mut previous, d))
    }

    pub(crate) fn triangles(&self) -> impl Iterator<Item = [&'static [u8]; 3]> + '_ {
        let mut previous = 0;
        self.indices.chunks_exact(6).map(move |triangle| {
            std::array::from_fn(|corner| self.vertex(&mut previous, &triangle[corner * 2..]))
        })
    }
}
