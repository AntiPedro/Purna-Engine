//! Layer-local material filtering. Packed channels are A.rgb/R and N.xy/O/M.
use purna_gfx::wgpu::{Queue, TexelCopyBufferLayout, Texture};
const SIDE: usize = 128;
pub(super) const LEVELS: u32 = SIDE.ilog2() + 1;
fn prepare(bytes: &mut [u8], names: &[&str]) {
    let plane = SIDE * SIDE * 4;
    for (pair, name) in bytes.chunks_exact_mut(2 * plane).zip(names) {
        let (base, surface) = pair.split_at_mut(plane);
        for (i, pixel) in surface.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            pixel[2] = 255;
            if *name != "CeramicTiles" {
                continue;
            }
            let x = i % 32;
            let y = (i / SIDE) % 32;
            let edge = x.min(31 - x).min(y.min(31 - y));
            let shade = match edge {
                0 => 125,
                1 => 211,
                _ => 245,
            };
            base[4 * i..4 * i + 4].copy_from_slice(&[
                shade,
                shade,
                shade,
                if edge == 0 { 220 } else { 57 },
            ]);
            let slope = |n| match n {
                1 => 72,
                30 => 184,
                _ => 128,
            };
            *pixel = [slope(x), slope(y), if edge == 0 { 155 } else { 255 }, 0];
        }
    }
}
fn reduce(src: &[u8], side: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len() / 4);
    for (layer, pixels) in src.chunks_exact(side * side * 4).enumerate() {
        for y in (0..side).step_by(2) {
            for x in (0..side).step_by(2) {
                let start = (y * side + x) * 4;
                for channel in 0..4 {
                    let values = [0, 4, 4 * side, 4 * side + 4]
                        .map(|offset| f32::from(pixels[start + offset + channel]));
                    // Approximate gamma 2 for albedo only. Other channels are linear.
                    let average = if layer % 2 == 0 && channel < 3 {
                        (values.map(|v| v * v).iter().sum::<f32>() * 0.25).sqrt()
                    } else {
                        values.iter().sum::<f32>() * 0.25
                    };
                    out.push(average.round() as u8);
                }
            }
        }
    }
    out
}
pub(super) fn upload(q: &Queue, texture: &Texture) -> purna_gfx::Result<()> {
    let mut bytes = image::load_from_memory(include_bytes!("../../../data/materials/pbr.png"))?
        .into_rgba8()
        .into_raw();
    let names = purna_core::MATERIALS;
    if bytes.len() != names.len() * SIDE * SIDE * 8 {
        return Err("Unexpected material atlas size".into());
    }
    prepare(&mut bytes, names);
    for level in 0..LEVELS {
        let side = SIDE >> level;
        let mut dst = texture.as_image_copy();
        dst.mip_level = level;
        let mut size = texture.size();
        size.width = side as u32;
        size.height = size.width;
        q.write_texture(
            dst,
            &bytes,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.width * 4),
                rows_per_image: Some(size.height),
            },
            size,
        );
        if side > 1 {
            bytes = reduce(&bytes, side);
        }
    }
    Ok(())
}
#[test]
fn preserves_layer_boundaries() {
    let mut bytes = vec![0; SIDE * SIDE * 8];
    prepare(&mut bytes, &["Plastic"]);
    for level in 1..LEVELS {
        bytes = reduce(&bytes, SIDE >> (level - 1));
    }
    assert_eq!(bytes, [0, 0, 0, 0, 0, 0, 255, 0]);
}
