// SPDX-License-Identifier: GPL-3.0-or-later
//! Offline pose probe: cargo run -p dungeon-render --example skin_lab -- model.glb 0.5
//! For JSON glTF supply the single .bin path after the time. No URI loading.
//! First clip, first skinned primitive, world-space positions, four influences.
//! Supports dense F32 TRS tracks (LINEAR/STEP), F32 or normalized U8/U16 weights,
//! and U8/U16 joint IDs.
use gltf::{
    accessor::DataType,
    animation::{Interpolation, Property},
    scene::Transform,
    Accessor, Gltf,
};
use std::{array, io::Read};

type Matrix = [[f32; 4]; 4];
type Probe<T> = Result<T, &'static str>;
const LIMIT: usize = 16 * 1024 * 1024;

fn apply(m: Matrix, v: [f32; 4]) -> [f32; 4] {
    array::from_fn(|i| (0..4).map(|j| m[j][i] * v[j]).sum())
}

fn element<'a>(a: &Accessor<'_>, bin: &'a [u8], i: usize) -> Probe<&'a [u8]> {
    let view = a.view().ok_or("missing view")?;
    let stride = view.stride().unwrap_or(a.size());
    if a.sparse().is_some() || i >= a.count() || stride < a.size() || view.buffer().index() != 0 {
        return Err("invalid or unsupported accessor");
    }
    let offset = i
        .checked_mul(stride)
        .and_then(|s| s.checked_add(a.offset()))
        .ok_or("invalid offset")?;
    bin.get(view.offset()..)
        .and_then(|b| b.get(..view.length()))
        .and_then(|b| b.get(offset..))
        .and_then(|b| b.get(..a.size()))
        .ok_or("truncated buffer")
}

fn floats<const N: usize>(a: &Accessor<'_>, bin: &[u8], i: usize) -> Probe<[f32; N]> {
    if a.data_type() != DataType::F32 || a.size() != 4 * N {
        return Err("expected float accessor");
    }
    let data = element(a, bin, i)?;
    let mut out = [0.; N];
    for (v, b) in out.iter_mut().zip(data.chunks_exact(4)) {
        *v = f32::from_le_bytes(b.try_into().map_err(|_| "float")?);
        if !v.is_finite() {
            return Err("non-finite value");
        }
    }
    Ok(out)
}

fn skin_weights(a: &Accessor<'_>, bin: &[u8], i: usize) -> Probe<[f32; 4]> {
    if a.dimensions() != gltf::accessor::Dimensions::Vec4 {
        return Err("expected four weights");
    }
    match (a.data_type(), a.normalized()) {
        (DataType::F32, false) => floats(a, bin, i),
        (DataType::U8, true) => {
            let bytes = element(a, bin, i)?;
            Ok(array::from_fn(|k| f32::from(bytes[k]) / 255.))
        }
        (DataType::U16, true) => {
            let bytes = element(a, bin, i)?;
            Ok(array::from_fn(|k| {
                let pair = [bytes[2 * k], bytes[2 * k + 1]];
                f32::from(u16::from_le_bytes(pair)) / 65535.
            }))
        }
        _ => Err("unsupported weight format"),
    }
}

fn mix<const N: usize>(
    a: &Accessor<'_>,
    bin: &[u8],
    lo: usize,
    hi: usize,
    t: f32,
) -> Probe<[f32; N]> {
    let x = floats::<N>(a, bin, lo)?;
    let mut y = floats::<N>(a, bin, hi)?;
    let (mut left, mut right) = (1. - t, t);
    if N == 4 {
        let mut dot: f32 = x.iter().zip(y).map(|(a, b)| a * b).sum();
        if dot < 0. {
            y = y.map(|v| -v);
            dot = -dot;
        }
        if dot < 0.9995 {
            let angle = dot.acos();
            left = (left * angle).sin() / angle.sin();
            right = (right * angle).sin() / angle.sin();
        }
    }
    let mut out = array::from_fn(|i| left * x[i] + right * y[i]);
    if N == 4 {
        let length = out.iter().map(|v| v * v).sum::<f32>().sqrt();
        if length < 1e-6 || !length.is_finite() {
            return Err("invalid rotation");
        }
        out = out.map(|v| v / length);
    }
    Ok(out)
}

fn pose(doc: &Gltf, bin: &[u8], time: f32) -> Probe<Vec<[f32; 3]>> {
    let n = doc.nodes().len();
    if n > 1024 || !time.is_finite() || doc.buffers().len() != 1 {
        return Err("unsupported scene");
    }
    let mut local: Vec<_> = doc.nodes().map(|v| v.transform()).collect();
    let mut parents = vec![None; n];
    for node in doc.nodes() {
        for child in node.children() {
            if parents[child.index()].replace(node.index()).is_some() {
                return Err("multiple parents");
            }
        }
    }
    let clip = doc.animations().next().ok_or("missing animation")?;
    let mut budget = 1_000_000usize;
    for ch in clip.channels() {
        let s = ch.sampler();
        let times = s.input();
        let values = s.output();
        budget = budget.checked_sub(times.count()).ok_or("clip too large")?;
        if times.count() == 0
            || times.count() != values.count()
            || s.interpolation() == Interpolation::CubicSpline
        {
            return Err("invalid or cubic sampler");
        }
        let mut ts = Vec::with_capacity(times.count());
        for i in 0..times.count() {
            let [key] = floats(&times, bin, i)?;
            if key < 0. || ts.last().is_some_and(|v| *v >= key) {
                return Err("invalid timeline");
            }
            ts.push(key);
        }
        let lo = ts.partition_point(|v| *v <= time).saturating_sub(1);
        let hi = (lo + 1).min(ts.len() - 1);
        let t = if lo == hi || s.interpolation() == Interpolation::Step {
            0.
        } else {
            ((time - ts[lo]) / (ts[hi] - ts[lo])).clamp(0., 1.)
        };
        let Transform::Decomposed {
            translation,
            rotation,
            scale,
        } = &mut local[ch.target().node().index()]
        else {
            return Err("animated matrix");
        };
        match ch.target().property() {
            Property::Translation => *translation = mix(&values, bin, lo, hi, t)?,
            Property::Rotation => *rotation = mix(&values, bin, lo, hi, t)?,
            Property::Scale => *scale = mix(&values, bin, lo, hi, t)?,
            _ => return Err("morph track"),
        }
    }
    let (skin, mesh) = doc
        .nodes()
        .find_map(|v| v.skin().zip(v.mesh()))
        .ok_or("no skinned mesh")?;
    if skin.joints().len() > 256 {
        return Err("joint budget");
    }
    let matrices: Vec<_> = local.into_iter().map(Transform::matrix).collect();
    let mut palette = Vec::new();
    for (i, joint) in skin.joints().enumerate() {
        let mut m = if let Some(a) = skin.inverse_bind_matrices() {
            let raw = floats::<16>(&a, bin, i)?;
            array::from_fn(|c| array::from_fn(|r| raw[c * 4 + r]))
        } else {
            array::from_fn(|c| array::from_fn(|r| if c == r { 1. } else { 0. }))
        };
        let mut current = Some(joint.index());
        let mut depth = 0;
        while let Some(j) = current {
            depth += 1;
            if depth > n {
                return Err("joint cycle");
            }
            m = m.map(|col| apply(matrices[j], col));
            current = parents[j];
        }
        palette.push(m);
    }
    use gltf::Semantic::*;
    let p = mesh.primitives().next().ok_or("missing primitive")?;
    let pos = p.get(&Positions).ok_or("positions")?;
    let ids = p.get(&Joints(0)).ok_or("joints")?;
    let weights = p.get(&Weights(0)).ok_or("weights")?;
    if pos.count() > 250_000
        || pos.count() == 0
        || ids.count() != pos.count()
        || weights.count() != pos.count()
        || p.get(&Joints(1)).is_some()
        || p.morph_targets().len() != 0
    {
        return Err("unsupported primitive");
    }
    let mut result = Vec::with_capacity(pos.count());
    for i in 0..pos.count() {
        let [x, y, z] = floats(&pos, bin, i)?;
        let w = skin_weights(&weights, bin, i)?;
        let total: f32 = w.iter().sum();
        if !(0.98..=1.02).contains(&total) || w.iter().any(|v| *v < 0.) {
            return Err("bad weights");
        }
        let bytes = element(&ids, bin, i)?;
        let mut v = [0.; 3];
        for (k, weight) in w.iter().enumerate() {
            let id = match ids.data_type() {
                DataType::U8 if bytes.len() == 4 => bytes[k] as usize,
                DataType::U16 if bytes.len() == 8 => {
                    u16::from_le_bytes([bytes[k * 2], bytes[k * 2 + 1]]) as usize
                }
                _ => return Err("joint format"),
            };
            let point = apply(*palette.get(id).ok_or("invalid joint")?, [x, y, z, 1.]);
            for axis in 0..3 {
                v[axis] += point[axis] * weight / total;
            }
        }
        if !v.iter().all(|x| x.is_finite()) {
            return Err("invalid output");
        }
        result.push(v);
    }
    Ok(result)
}

fn read(path: String) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut data)?;
    if data.len() > LIMIT {
        return Err("file exceeds 16 MiB".into());
    }
    Ok(data)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let doc = Gltf::from_slice(&read(args.next().ok_or("model path")?)?)?;
    let time = args.next().ok_or("sample seconds")?.parse()?;
    let external = args.next().map(read).transpose()?;
    let bin = doc
        .blob
        .as_deref()
        .or(external.as_deref())
        .ok_or("missing binary buffer")?;
    let points = pose(&doc, bin, time)?;
    println!(
        "{} vertices at {time}s, first positions {:?}",
        points.len(),
        &points[..points.len().min(4)]
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture_bytes() -> (Vec<u8>, Vec<u8>) {
        let mut data = Vec::new();
        for v in [1f32, 0., 0.] {
            data.extend(v.to_le_bytes());
        }
        data.extend([0, 1, 0, 0]);
        for v in [0.5f32, 0.5, 0., 0., 0., 1., 0., 0., 0., 4., 0., 0.] {
            data.extend(v.to_le_bytes());
        }
        let json=br#"{
        "asset":{"version":"2.0"},
        "buffers":[{"byteLength":64,"uri":"model.bin"}],
        "bufferViews":[{"buffer":0,"byteLength":64}],
        "accessors":[
        {"bufferView":0,"componentType":5126,"type":"VEC3","count":1,"min":[1,0,0],"max":[1,0,0]},
        {"bufferView":0,"byteOffset":12,"componentType":5121,"type":"VEC4","count":1},
        {"bufferView":0,"byteOffset":16,"componentType":5126,"type":"VEC4","count":1},
        {"bufferView":0,"byteOffset":32,"componentType":5126,"type":"SCALAR","count":2,"min":[0],"max":[1]},
        {"bufferView":0,"byteOffset":40,"componentType":5126,"type":"VEC3","count":2}],
        "nodes":[{"mesh":0,"skin":0},{"translation":[0,2,0],"children":[2]},{}],
        "meshes":[{"primitives":[{"mode":0,"attributes":{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2}}]}],
        "skins":[{"joints":[1,2]}],
        "animations":[{"channels":[{"sampler":0,"target":{"node":2,"path":"translation"}}],
        "samplers":[{"input":3,"output":4}]}]
        }"#;
        (json.to_vec(), data)
    }

    fn fixture() -> (Gltf, Vec<u8>) {
        let (json, data) = fixture_bytes();
        (Gltf::from_slice(&json).unwrap(), data)
    }

    #[test]
    fn embedded_glb_step_holds_until_key() {
        let (json, data) = fixture_bytes();
        let mut root: serde_json::Value = serde_json::from_slice(&json).unwrap();
        root["buffers"][0].as_object_mut().unwrap().remove("uri");
        root["animations"][0]["samplers"][0]["interpolation"] = "STEP".into();
        let mut json = serde_json::to_vec(&root).unwrap();
        while json.len() % 4 != 0 {
            json.push(b' ');
        }
        let mut glb = b"glTF".to_vec();
        glb.extend(2u32.to_le_bytes());
        glb.extend(((28 + json.len() + data.len()) as u32).to_le_bytes());
        for (tag, chunk) in [(b"JSON", json), (b"BIN\0", data)] {
            glb.extend((chunk.len() as u32).to_le_bytes());
            glb.extend(tag);
            glb.extend(chunk);
        }
        let doc = Gltf::from_slice(&glb).unwrap();
        let bin = doc.blob.as_deref().unwrap();
        assert_eq!(pose(&doc, bin, 0.999).unwrap(), [[1., 2., 0.]]);
        assert_eq!(pose(&doc, bin, 1.).unwrap(), [[3., 2., 0.]]);
    }
    #[test]
    fn child_translation_blends_in_parent_space() {
        let (doc, data) = fixture();
        for (time, x) in [(-1., 1.), (0.5, 2.), (3., 3.)] {
            assert_eq!(pose(&doc, &data, time).unwrap(), [[x, 2., 0.]]);
        }
    }
    #[test]
    fn packed_weights_preserve_motion_and_require_normalization() {
        let (json, mut data) = fixture_bytes();
        for (kind, max) in [(5121, 255u32), (5123, 65535)] {
            let mut root: serde_json::Value = serde_json::from_slice(&json).unwrap();
            root["accessors"][2]["componentType"] = kind.into();
            root["accessors"][2]["normalized"] = true.into();
            data[16..32].fill(0);
            if kind == 5121 {
                data[16..18].copy_from_slice(&[127, 128]);
            } else {
                data[16..20].copy_from_slice(&[255, 127, 0, 128]);
            }
            let doc = Gltf::from_slice(&serde_json::to_vec(&root).unwrap()).unwrap();
            let x = pose(&doc, &data, 1.).unwrap()[0][0];
            let expected = 1. + 4. * (max / 2 + 1) as f32 / max as f32;
            assert!((x - expected).abs() < 1e-5);
            root["accessors"][2]["normalized"] = false.into();
            let doc = Gltf::from_slice(&serde_json::to_vec(&root).unwrap()).unwrap();
            assert!(pose(&doc, &data, 1.).is_err());
        }
    }

    #[test]
    #[ignore = "manual CPU benchmark including hierarchy and sampling"]
    fn skin_pose_bench() {
        use std::hint::black_box;
        let (doc, data) = fixture();
        let start = std::time::Instant::now();
        for i in 0..10_000 {
            black_box(pose(&doc, &data, black_box((i % 120) as f32 / 120.)).unwrap());
        }
        eprintln!("10k two-joint poses: {:?}", start.elapsed());
    }

    #[test]
    fn malformed_skin_is_rejected() {
        let (doc, mut data) = fixture();
        assert!(pose(&doc, &data[..60], 0.).is_err());
        assert!(pose(&doc, &data, f32::NAN).is_err());
        data[13] = 2;
        assert!(pose(&doc, &data, 0.).is_err());
    }
}
