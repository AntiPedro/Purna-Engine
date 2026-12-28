//! Immediate-mode pixel canvas shared by Studio and player.
use super::*;
use egui::Vec2;
use std::{
    collections::HashMap,
    path::{Component, Path},
};
mod font;

#[derive(Default)]
pub struct Canvas {
    pub assets: &'static [(&'static str, &'static [u8])],
    textures: HashMap<String, Option<egui::TextureHandle>>,
    maps: HashMap<String, Option<Vec<Vec<u32>>>>,
    font: Option<egui::TextureHandle>,
    pub warnings: Vec<String>,
}

fn load(root: &Path, name: &str, ext: &str, limit: u64) -> Option<Vec<u8>> {
    let path = Path::new(name);
    if !matches!(path.components().next(), Some(Component::Normal(_)))
        || path.components().count() != 1
        || !path.extension()?.to_str()?.eq_ignore_ascii_case(ext)
    {
        return None;
    }
    let file = root.join(path);
    let meta = file.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    std::fs::read(file).ok()
}
fn csv(bytes: &[u8]) -> Option<Vec<Vec<u32>>> {
    let mut rows = Vec::new();
    for line in std::str::from_utf8(bytes)
        .ok()?
        .trim_start_matches('\u{feff}')
        .lines()
    {
        if line.trim().is_empty() {
            continue;
        }
        let row = line
            .split(',')
            .map(|v| v.trim().parse().ok())
            .collect::<Option<Vec<u32>>>()?;
        if rows
            .first()
            .is_some_and(|r: &Vec<u32>| r.len() != row.len())
        {
            return None;
        }
        rows.push(row);
    }
    (!rows.is_empty()).then_some(rows)
}
fn fields<const N: usize>(mut s: &str) -> Option<([i32; N], &str)> {
    let mut a = [0; N];
    for v in &mut a {
        let (num, rest) = s.split_once(' ')?;
        *v = num.parse().ok()?;
        s = rest;
    }
    Some((a, s))
}
fn rgb(n: i32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

struct Frame {
    mesh: egui::Mesh,
    painter: egui::Painter,
    origin: Pos2,
    scale: f32,
    size: Vec2,
    left: usize,
    tile_budget: usize,
}
impl Frame {
    fn flush(&mut self) {
        if !self.mesh.is_empty() {
            self.painter.add(std::mem::take(&mut self.mesh));
        }
    }
    fn quad(&mut self, b: [f32; 4], image: Option<(egui::TextureId, Rect)>, color: Color32) {
        let [x, y, w, h] = b;
        if self.left == 0
            || w <= 0.
            || h <= 0.
            || x + w <= 0.
            || y + h <= 0.
            || x >= self.size.x
            || y >= self.size.y
        {
            return;
        }
        self.left -= 1;
        let id = image.map(|i| i.0).unwrap_or_default();
        if self.mesh.texture_id != id || self.mesh.vertices.len() >= 60000 {
            self.flush();
            self.mesh.texture_id = id;
        }
        let dest = Rect::from_min_size(
            self.origin + vec2(x, y) * self.scale,
            vec2(w, h) * self.scale,
        );
        if let Some((_, uv)) = image {
            self.mesh.add_rect_with_uv(dest, uv, color);
        } else {
            self.mesh.add_colored_rect(dest, color);
        }
    }
}
fn uv(x: f32, y: f32, w: f32, h: f32, size: Vec2) -> Rect {
    Rect::from_min_max(
        pos2(x / size.x, y / size.y),
        pos2((x + w) / size.x, (y + h) / size.y),
    )
}
impl Canvas {
    fn warn(&mut self, name: &str) {
        let msg = format!("Canvas2D: {name} - missing or invalid project asset");
        eprintln!("{msg}");
        self.warnings.push(msg);
    }
    fn bytes(&self, root: &Path, name: &str, ext: &str, limit: u64) -> Option<Vec<u8>> {
        if let Some((_, data)) = self.assets.iter().find(|(path, _)| *path == name) {
            return Some(data.to_vec());
        }
        load(root, name, ext, limit)
    }
    fn texture(
        &mut self,
        ctx: &egui::Context,
        root: &Path,
        name: &str,
    ) -> Option<(egui::TextureId, Vec2)> {
        if !self.textures.contains_key(name) {
            if self.textures.len() >= 128 {
                return None;
            }
            let tex = self.bytes(root, name, "png", 32 << 20).and_then(|bytes| {
                let mut reader = image::ImageReader::with_format(
                    std::io::Cursor::new(bytes),
                    image::ImageFormat::Png,
                );
                let mut limits = image::Limits::default();
                limits.max_image_width = Some(4096);
                limits.max_image_height = Some(4096);
                limits.max_alloc = Some(96 << 20);
                reader.limits(limits);
                let im = reader.decode().ok()?.into_rgba8();
                let size = [im.width() as usize, im.height() as usize];
                Some(ctx.load_texture(
                    name,
                    egui::ColorImage::from_rgba_unmultiplied(size, &im),
                    egui::TextureOptions::NEAREST,
                ))
            });
            if tex.is_none() {
                self.warn(name);
            }
            self.textures.insert(name.to_owned(), tex);
        }
        let t = self.textures.get(name)?.as_ref()?;
        Some((t.id(), t.size_vec2()))
    }
    pub fn paint(&mut self, p: &egui::Painter, view: Rect, root: &Path, data: &str) {
        let mut lines = data.lines();
        let Some(([w, h, bg], _)) = lines
            .next()
            .and_then(|l| l.strip_prefix('B'))
            .and_then(fields)
        else {
            return;
        };
        if !(1..=8192).contains(&w) || !(1..=8192).contains(&h) {
            return;
        }
        let size = vec2(w as f32, h as f32);
        let pp = p.ctx().pixels_per_point();
        let fit = (view.width() / size.x).min(view.height() / size.y) * pp;
        let scale = if fit >= 1. { fit.floor() } else { fit } / pp;
        if scale <= 0. {
            return;
        }
        let origin = {
            let a = view.center() - size * scale * 0.5;
            pos2((a.x * pp).round() / pp, (a.y * pp).round() / pp)
        };
        let area = Rect::from_min_size(origin, size * scale);
        p.rect_filled(view, 0., Color32::BLACK);
        p.rect_filled(area, 0., rgb(bg));
        let mut frame = Frame {
            mesh: Default::default(),
            painter: p.with_clip_rect(p.clip_rect().intersect(area)),
            origin,
            scale,
            size,
            left: 65536,
            tile_budget: 262144,
        };
        for line in lines {
            if frame.left == 0 {
                break;
            }
            self.command(&mut frame, root, line);
        }
        frame.flush();
    }
    fn command(&mut self, f: &mut Frame, root: &Path, line: &str) -> Option<()> {
        if let Some(s) = line.strip_prefix('R') {
            let ([x, y, w, h, c], _) = fields(s)?;
            f.quad([x, y, w, h].map(|v| v as f32), None, rgb(c));
        } else if let Some(s) = line.strip_prefix('S') {
            let ([x, y, w, h, u, v, sw, sh], name) = fields(s)?;
            let (id, size) = self.texture(f.painter.ctx(), root, name)?;
            let a = if sw == 0 { size.x } else { sw as f32 };
            let b = if sh == 0 { size.y } else { sh as f32 };
            if u < 0
                || v < 0
                || a <= 0.
                || b <= 0.
                || u as f32 + a > size.x
                || v as f32 + b > size.y
            {
                return None;
            }
            f.quad(
                [x, y, w, h].map(|v| v as f32),
                Some((id, uv(u as f32, v as f32, a, b, size))),
                Color32::WHITE,
            );
        } else if let Some(s) = line.strip_prefix('T') {
            let ([x, y, k, c], text) = fields(s)?;
            let font = self
                .font
                .get_or_insert_with(|| font::atlas(f.painter.ctx()));
            let k = k.clamp(1, 64) as f32;
            for (i, ch) in text.chars().enumerate() {
                let x = x as f32 + i as f32 * 6. * k;
                if x >= f.size.x {
                    break;
                }
                let area = uv(font::index(ch) as f32 * 6., 0., 6., 10., font.size_vec2());
                f.quad(
                    [x, y as f32, 6. * k, 10. * k],
                    Some((font.id(), area)),
                    rgb(c),
                );
            }
        } else if let Some(s) = line.strip_prefix('M') {
            let ([x, y, t], names) = fields(s)?;
            let (csv_name, png) = names.split_once('\t')?;
            let (id, size) = self.texture(f.painter.ctx(), root, png)?;
            if t <= 0 || t as f32 > size.x.min(size.y) {
                return None;
            }
            if !self.maps.contains_key(csv_name) {
                if self.maps.len() >= 32 {
                    return None;
                }
                let rows = self
                    .bytes(root, csv_name, "csv", 4 << 20)
                    .and_then(|b| csv(&b));
                if rows.is_none() {
                    self.warn(csv_name);
                }
                self.maps.insert(csv_name.into(), rows);
            }
            let rows = self.maps.get(csv_name)?.as_ref()?;
            let side = t as f32;
            let cols = size.x as u32 / t as u32;
            let count = cols * (size.y as u32 / t as u32);
            let start = |n: i32| (-(n as f32) / side).floor() as usize;
            if start(x) >= rows.first()?.len() {
                return None;
            }
            for (j, row) in rows.iter().enumerate().skip(start(y)) {
                let py = y as f32 + j as f32 * side;
                if py >= f.size.y || f.left == 0 {
                    break;
                }
                for (i, &tile) in row.iter().enumerate().skip(start(x)) {
                    let px = x as f32 + i as f32 * side;
                    if px >= f.size.x || f.left == 0 {
                        break;
                    }
                    if f.tile_budget == 0 {
                        return None;
                    }
                    f.tile_budget -= 1;
                    if tile == 0 || tile > count {
                        continue;
                    }
                    let n = tile - 1;
                    let area = uv(
                        (n % cols) as f32 * side,
                        (n / cols) as f32 * side,
                        side,
                        side,
                        size,
                    );
                    f.quad([px, py, side, side], Some((id, area)), Color32::WHITE);
                }
            }
        }
        Some(())
    }
}

#[test]
fn csv_and_batch_preserve_order_and_clip_offscreen() {
    assert_eq!(csv(b"1, 0\r\n0,2").unwrap(), vec![vec![1, 0], vec![0, 2]]);
    assert!(csv(b"0,2\n3").is_none());
    assert!(csv(b"0,abc").is_none());
    assert!(load(Path::new("."), "../x.png", "png", 100).is_none());
    let mut canvas = Canvas::default();
    let ctx = egui::Context::default();
    let out=ctx.run(Default::default(),|ctx|{
        let p=ctx.layer_painter(egui::LayerId::background());
        canvas.paint(&p,Rect::from_min_size(Pos2::ZERO,vec2(320.,180.)),Path::new("."),
        "B160 90 0 \nR0 0 3 4 1 \nR3 3 4 5 2 \nR500 0 2 2 3 \nS1 2 3 4 0 0 0 0 missing.png\nS1 2 3 4 0 0 0 0 missing.png\n");
    });
    assert_eq!(canvas.warnings.len(), 1);
    assert!(out.shapes.iter().any(
        |s| matches!(&s.shape,egui::Shape::Mesh(m) if m.vertices.len()==8 && m.indices.len()==12)
    ));
}

#[test]
fn starter_decodes_sheet_map_and_text_in_one_canvas() {
    let starter = purna_core::templates::starter(5).unwrap();
    let mut canvas = Canvas {
        assets: starter.files,
        ..Default::default()
    };
    let ctx = egui::Context::default();
    let out=ctx.run(Default::default(),|ctx|{
        canvas.paint(&ctx.layer_painter(egui::LayerId::background()),Rect::from_min_size(Pos2::ZERO,vec2(640.,360.)),Path::new("."),
            "B320 180 0 \nM0 0 8 orchard.csv\torchard.png\nS10 10 16 16 32 0 8 8 orchard.png\nT1 1 1 16777215 Çığ\n");
    });
    assert!(canvas.warnings.is_empty());
    assert!(out
        .shapes
        .iter()
        .any(|s| matches!(&s.shape,egui::Shape::Mesh(m) if m.vertices.len()>400)));
    assert!(out
        .shapes
        .iter()
        .any(|s| matches!(&s.shape,egui::Shape::Mesh(m) if m.vertices.len()==12)));
}
