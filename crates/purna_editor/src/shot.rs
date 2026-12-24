//! TEMPORARY visual harness (not committed): CPU-rasterises egui output to PNG.
use super::*;
use egui::epaint::Primitive;
use std::collections::HashMap;

struct Tex {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

fn blit(textures: &mut HashMap<egui::TextureId, Tex>, delta: &egui::TexturesDelta) {
    for (id, d) in &delta.set {
        let (w, h, colors): (usize, usize, Vec<egui::Color32>) = match &d.image {
            egui::ImageData::Color(img) => (img.size[0], img.size[1], img.pixels.clone()),
            egui::ImageData::Font(f) => (f.size[0], f.size[1], f.srgba_pixels(None).collect()),
        };
        let conv: Vec<[f32; 4]> = colors
            .iter()
            .map(|c| {
                [
                    c.r() as f32 / 255.,
                    c.g() as f32 / 255.,
                    c.b() as f32 / 255.,
                    c.a() as f32 / 255.,
                ]
            })
            .collect();
        match d.pos {
            None => {
                textures.insert(*id, Tex { w, h, px: conv });
            }
            Some([x0, y0]) => {
                if let Some(t) = textures.get_mut(id) {
                    for y in 0..h {
                        for x in 0..w {
                            t.px[(y0 + y) * t.w + x0 + x] = conv[y * w + x];
                        }
                    }
                }
            }
        }
    }
}

#[allow(clippy::chunks_exact_to_as_chunks)]
fn raster(
    textures: &HashMap<egui::TextureId, Tex>,
    prims: &[egui::ClippedPrimitive],
    w: usize,
    h: usize,
    bg: [f32; 3],
) -> Vec<u8> {
    let mut fb = vec![[bg[0], bg[1], bg[2], 1.0f32]; w * h];
    for prim in prims {
        let Primitive::Mesh(mesh) = &prim.primitive else {
            continue;
        };
        let Some(tex) = textures.get(&mesh.texture_id) else {
            continue;
        };
        let clip = prim.clip_rect;
        for tri in mesh.indices.chunks_exact(3) {
            let v = [
                mesh.vertices[tri[0] as usize],
                mesh.vertices[tri[1] as usize],
                mesh.vertices[tri[2] as usize],
            ];
            let minx = v.iter().map(|v| v.pos.x).fold(f32::MAX, f32::min);
            let maxx = v.iter().map(|v| v.pos.x).fold(f32::MIN, f32::max);
            let miny = v.iter().map(|v| v.pos.y).fold(f32::MAX, f32::min);
            let maxy = v.iter().map(|v| v.pos.y).fold(f32::MIN, f32::max);
            let x0 = minx.max(clip.min.x).max(0.).floor() as i32;
            let x1 = maxx.min(clip.max.x).min(w as f32).ceil() as i32;
            let y0 = miny.max(clip.min.y).max(0.).floor() as i32;
            let y1 = maxy.min(clip.max.y).min(h as f32).ceil() as i32;
            let (a, b, c) = (v[0].pos, v[1].pos, v[2].pos);
            let den = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
            if den.abs() < 1e-9 {
                continue;
            }
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let l0 = ((b.y - c.y) * (px - c.x) + (c.x - b.x) * (py - c.y)) / den;
                    let l1 = ((c.y - a.y) * (px - c.x) + (a.x - c.x) * (py - c.y)) / den;
                    let l2 = 1. - l0 - l1;
                    let e = -0.02;
                    if l0 < e || l1 < e || l2 < e {
                        continue;
                    }
                    let u = l0 * v[0].uv.x + l1 * v[1].uv.x + l2 * v[2].uv.x;
                    let vv = l0 * v[0].uv.y + l1 * v[1].uv.y + l2 * v[2].uv.y;
                    // bilinear
                    let fx = u * tex.w as f32 - 0.5;
                    let fy = vv * tex.h as f32 - 0.5;
                    let (ix, iy) = (fx.floor(), fy.floor());
                    let (tx, ty) = (fx - ix, fy - iy);
                    let get = |xx: f32, yy: f32| {
                        let xx = (xx.max(0.) as usize).min(tex.w - 1);
                        let yy = (yy.max(0.) as usize).min(tex.h - 1);
                        tex.px[yy * tex.w + xx]
                    };
                    let (p00, p10, p01, p11) = (
                        get(ix, iy),
                        get(ix + 1., iy),
                        get(ix, iy + 1.),
                        get(ix + 1., iy + 1.),
                    );
                    let mut t = [0f32; 4];
                    for k in 0..4 {
                        t[k] = (p00[k] * (1. - tx) + p10[k] * tx) * (1. - ty)
                            + (p01[k] * (1. - tx) + p11[k] * tx) * ty;
                    }
                    let col = |f: fn(egui::epaint::Vertex) -> u8| {
                        (l0 * f(v[0]) as f32 + l1 * f(v[1]) as f32 + l2 * f(v[2]) as f32) / 255.
                    };
                    let vc = [
                        col(|v| v.color.r()),
                        col(|v| v.color.g()),
                        col(|v| v.color.b()),
                        col(|v| v.color.a()),
                    ];
                    let src = [t[0] * vc[0], t[1] * vc[1], t[2] * vc[2], t[3] * vc[3]];
                    let dst = &mut fb[y as usize * w + x as usize];
                    for k in 0..3 {
                        dst[k] = src[k] + dst[k] * (1. - src[3]);
                    }
                    dst[3] = 1.;
                }
            }
        }
    }
    fb.iter()
        .flat_map(|p| [p[0], p[1], p[2]].map(|c| (c.clamp(0., 1.) * 255.) as u8))
        .collect()
}

fn shot(
    name: &str,
    light: bool,
    setup: impl FnOnce(&mut Editor, &mut DockState<Panel>, &egui::Context),
) {
    let (w, h) = (1440usize, 810usize);
    let ctx = egui::Context::default();
    theme::apply(&ctx, light);
    theme::restore_for_test(light);
    let mut editor = Editor::default();
    let mut dock = layout();
    setup(&mut editor, &mut dock, &ctx);
    let mut textures = HashMap::new();
    let mut last = None;
    for frame in 0..6 {
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(w as f32, h as f32),
                )),
                time: Some(frame as f64 * 0.1),
                ..Default::default()
            },
            |ctx| editor.frame(ctx, &mut dock),
        );
        blit(&mut textures, &out.textures_delta);
        last = Some(ctx.tessellate(out.shapes, 1.0));
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
    let p = theme::Pal::new(!light);
    let rgb = raster(
        &textures,
        &last.unwrap(),
        w,
        h,
        [
            p.bg.r() as f32 / 255.,
            p.bg.g() as f32 / 255.,
            p.bg.b() as f32 / 255.,
        ],
    );
    let dir = std::env::temp_dir().join("purna-shots");
    std::fs::create_dir_all(&dir).unwrap();
    image::save_buffer(
        dir.join(format!("{name}.png")),
        &rgb,
        w as u32,
        h as u32,
        image::ColorType::Rgb8,
    )
    .unwrap();
}

#[test]
fn screenshots() {
    shot("dark-home", false, |e, _, _| {
        e.insert(C::Part).unwrap();
        e.insert(C::Part).unwrap();
        e.insert(C::Script).unwrap();
        e.selection = e.model.child(e.model.service(C::Workspace), "Part");
        e.panes.info("Welcome to Purna");
        e.panes.push("Server", 2, "Low gravity detected".into());
        e.panes.error("Script error: attempt to index nil".into());
    });
    shot("light-home", true, |e, _, _| {
        e.insert(C::Part).unwrap();
        e.selection = e.model.child(e.model.service(C::Workspace), "Part");
        e.viewport.stats = true;
    });
    shot("dark-assistant", false, |_, d, _| {
        d.push_to_focused_leaf(Panel::Assistant);
    });
    shot("dark-script", false, |e, d, _| {
        e.open_starter("Avatar");
        e.sync_tabs(d);
    });
    shot("light-insert", true, |e, _, _| {
        e.insert_at(
            e.model.service(C::ServerScriptService),
            egui::pos2(1175., 350.),
        );
    });
}
