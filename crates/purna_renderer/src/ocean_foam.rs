//! Adapted from AntiPedro/Water crate/src/render/foam.rs and geom.rs.
//! Procedural foam texture (lace + noise + bubbles) with a CPU built mip chain.
fn lcg(seed: u64) -> impl FnMut() -> f64 {
    let mut s = seed;
    move || {
        s = s * 16807 % 2147483647;
        (s - 1) as f64 / 2147483646.0
    }
}
use super::ocean_gpu as gpu;
use purna_gfx::wgpu::*;

pub fn foam_texture(d: &Device, q: &Queue) -> TextureView {
    const S: usize = 512;
    static FOAM: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(|| {
        let mut rnd = lcg(7);
        let mut worley = |cells: usize| {
            let pts: Vec<[f64; 2]> = (0..cells * cells).map(|_| [rnd(), rnd()]).collect();
            (cells, pts)
        };
        let w1 = worley(14);
        let w2 = worley(36);
        let w3 = worley(80);
        let octaves: Vec<(usize, Vec<f64>)> = [6, 13, 29, 61, 128]
            .iter()
            .map(|&c| (c, (0..c * c).map(|_| rnd()).collect()))
            .collect();

        let cell = |w: &(usize, Vec<[f64; 2]>), u: f64, v: f64| {
            let n = w.0 as i64;
            let (x, y) = (u * n as f64, v * n as f64);
            let (xi, yi) = (x.floor() as i64, y.floor() as i64);
            let (mut f1, mut f2) = (9.0f64, 9.0f64);
            for j in -1..=1 {
                for i in -1..=1 {
                    let p = w.1[(((yi + j + n) % n) * n + ((xi + i + n) % n)) as usize];
                    let d = ((xi + i) as f64 + p[0] - x).hypot((yi + j) as f64 + p[1] - y);
                    if d < f1 {
                        f2 = f1;
                        f1 = d;
                    } else if d < f2 {
                        f2 = d;
                    }
                }
            }
            (f1, f2 - f1)
        };
        let value = |o: &(usize, Vec<f64>), u: f64, v: f64| {
            let n = o.0;
            let (x, y) = (u * n as f64, v * n as f64);
            let (xi, yi) = (x.floor() as usize, y.floor() as usize);
            let (fx, fy) = (x - xi as f64, y - yi as f64);
            let (fx, fy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
            let at = |i: usize, j: usize| o.1[(j % n) * n + (i % n)];
            let a = at(xi, yi) + (at(xi + 1, yi) - at(xi, yi)) * fx;
            let b = at(xi, yi + 1) + (at(xi + 1, yi + 1) - at(xi, yi + 1)) * fx;
            a + (b - a) * fy
        };
        let mut data = vec![0u8; S * S * 4];
        for y in 0..S {
            for x in 0..S {
                let (u, v) = (x as f64 / S as f64, y as f64 / S as f64);
                let (mut n, mut a) = (0.0, 0.5);
                for o in &octaves {
                    n += value(o, u, v) * a;
                    a *= 0.55;
                }
                let wu = (u + value(&octaves[1], u, v) * 0.04) % 1.0;
                let wv = (v + value(&octaves[2], u, v) * 0.04) % 1.0;
                let lace = 1.0 - (cell(&w1, wu, wv).1 * 1.8).min(1.0);
                let lace2 = 1.0 - (cell(&w2, wu, wv).1 * 1.8).min(1.0);
                let bubbles = cell(&w3, u, v).0.min(1.0);
                let i = (y * S + x) * 4;
                data[i] = ((lace * 0.55 + lace2 * 0.45) * 255.0).min(255.0) as u8;
                data[i + 1] = (n * 255.0).min(255.0) as u8;
                data[i + 2] = (bubbles * 255.0) as u8;
                data[i + 3] = 255;
            }
        }
        data
    });
    let mut data = (*FOAM).clone();
    let mips = 10;
    let t = gpu::texture(
        d,
        S as u32,
        S as u32,
        1,
        mips,
        TextureFormat::Rgba8Unorm,
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
    );
    let mut size = S;
    for level in 0..mips {
        q.write_texture(
            TexelCopyTextureInfo {
                texture: &t,
                mip_level: level,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            &data,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size as u32 * 4),
                rows_per_image: None,
            },
            Extent3d {
                width: size as u32,
                height: size as u32,
                depth_or_array_layers: 1,
            },
        );
        let half = (size / 2).max(1);
        let mut next = vec![0u8; half * half * 4];
        if size > 1 {
            for y in 0..half {
                for x in 0..half {
                    for c in 0..4 {
                        let at = |dx: usize, dy: usize| {
                            data[((y * 2 + dy) * size + x * 2 + dx) * 4 + c] as u32
                        };
                        next[(y * half + x) * 4 + c] =
                            ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                    }
                }
            }
        }
        data = next;
        size = half;
    }
    gpu::view(&t)
}
