use super::*;
use purna_renderer::{Camera, Mat4, Renderer, Vec3};
#[derive(Default)]
pub(super) struct Viewport {
    pub camera: Camera,
    pub stats: bool,
    pub x4: bool,
    pub animation: Option<(purna_core::Geometry, purna_render::animation::Animation)>,
    pub preview_time: Option<f32>,
    pub bloom: bool,
    pub grade: bool,
    pub no_shadows: bool,
    pub size: Option<[u32; 2]>,
    scene: Option<(Renderer, egui::TextureId)>,
    pub timing: Option<(f64, f64)>,
    cpu: f32,
    pub parts: usize,
    pub tree: u64,
    pub markers: Vec<InstanceId>,
}
impl Viewport {
    pub fn pick(&mut self, model: &DataModel, eye: Vec3, dir: Vec3) -> Option<(InstanceId, f32)> {
        self.scene.as_mut()?.0.pick(model, eye, dir)
    }
    pub fn metrics(&self) -> Option<&Renderer> {
        self.scene.as_ref().map(|s| &s.0)
    }
    pub fn new(d: &wgpu::Device, ui: &mut egui_wgpu::Renderer) -> Self {
        let scene = Renderer::new(d);
        let id = ui.register_native_texture(d, scene.view(), wgpu::FilterMode::Linear);
        Self {
            scene: Some((scene, id)),
            stats: true,
            ..Default::default()
        }
    }
}
impl Editor {
    pub(super) fn render_scene(
        &mut self,
        d: &wgpu::Device,
        q: &wgpu::Queue,
        ui: &mut egui_wgpu::Renderer,
    ) -> Result<()> {
        let v = &mut self.viewport;
        if let (Some(size), Some((scene, id))) = (v.size, v.scene.as_mut()) {
            let switched = scene.x4() != v.x4;
            if switched {
                *scene = Renderer::quality(d, v.x4);
            }
            if scene.resize(d, size) || switched {
                ui.update_egui_texture_from_wgpu_texture(
                    d,
                    scene.view(),
                    wgpu::FilterMode::Linear,
                    *id,
                );
            }
            let time = v.preview_time.or_else(|| {
                self.play
                    .as_ref()
                    .map(|state| state.sim.ticks as f32 / 120.)
            });
            scene.animate(
                d,
                q,
                v.animation
                    .as_ref()
                    .zip(time)
                    .map(|((g, clip), t)| (g, clip, t)),
            )?;
            scene.bloom = v.bloom;
            scene.grade = v.grade;
            scene.shadows = !v.no_shadows;
            let start = std::time::Instant::now();
            scene.presentation(
                &self.model,
                self.play
                    .iter()
                    .filter(|s| !s.sim.paused())
                    .flat_map(|s| s.sim.presentation()),
            );
            scene.draw(d, q, &self.model, v.camera, self.bar.grid, v.stats)?;
            v.cpu = start.elapsed().as_secs_f32() * 1000.;
        }
        Ok(())
    }
    pub(super) fn document(&mut self, ui: &mut Ui) {
        let v = &mut self.viewport;
        let Some((scene, id)) = &v.scene else { return };
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        if rect.width() < 1. || rect.height() < 1. {
            return;
        }
        let size = rect.size() * ui.ctx().pixels_per_point();
        v.size = Some([size.x.round() as u32, size.y.round() as u32]);
        let fly = response.dragged_by(egui::PointerButton::Secondary);
        let orbit = response.dragged_by(egui::PointerButton::Middle)
            || (response.dragged_by(egui::PointerButton::Primary) && ui.input(|i| i.modifiers.alt));
        if self.play.is_none() && (fly || orbit) {
            ui.ctx().request_repaint();
        }
        let keyboard = self.play.is_none() && fly && !ui.ctx().wants_keyboard_input();
        let hovered = response.hovered();
        ui.input(|i| {
            if self.play.is_none() && (fly || orbit) {
                let delta = i.pointer.delta() * 0.004;
                v.camera.rotate(delta.x, delta.y, orbit);
            }
            if keyboard {
                use egui::Key::*;
                let key = |k| u8::from(i.key_down(k)) as f32;
                let movement = Vec3::new(key(D) - key(A), key(E) - key(Q), key(W) - key(S))
                    .normalize_or_zero();
                v.camera.translate(
                    movement * i.stable_dt.min(0.1) * if i.modifiers.shift { 60. } else { 16. },
                );
            }
            if self.play.is_none() && hovered {
                v.camera.zoom(i.smooth_scroll_delta.y * 0.002);
            }
        });
        let painter = ui.painter_at(rect);
        // The scene texture follows the card's rounded bottom corners.
        let r = theme::R_PANEL;
        egui::Image::new(egui::load::SizedTexture::new(*id, rect.size()))
            .corner_radius(egui::CornerRadius {
                nw: 0,
                ne: 0,
                sw: r,
                se: r,
            })
            .paint_at(ui, rect);
        let vp = v.camera.matrix(rect.aspect_ratio());
        for &id in &v.markers {
            let class = self.model.class(id);
            if !matches!(class, Some(C::Camera | C::SpawnLocation))
                || matches!(self.model.property(id, "Visible"), Some(Value::Bool(false)))
            {
                continue;
            }
            let Some(Value::Vector3(p)) = self.model.property(id, "Position") else {
                continue;
            };
            let ndc = vp.project_point3(Vec3::from(*p));
            if !(0.0..=1.).contains(&ndc.z) {
                continue;
            }
            let center =
                rect.center() + egui::vec2(ndc.x * rect.width(), -ndc.y * rect.height()) * 0.5;
            let stroke = egui::Stroke::new(1.2_f32, Color32::from_black_alpha(95));
            if class == Some(C::SpawnLocation) {
                painter.circle_stroke(center, 5., stroke);
            } else if self.selection == Some(id) || *p != [0.; 3] {
                painter.rect_stroke(
                    egui::Rect::from_center_size(center, egui::vec2(14., 10.)),
                    2.,
                    stroke,
                    egui::StrokeKind::Inside,
                );
                painter.circle_stroke(center, 3., stroke);
            }
        }
        if v.stats {
            let p = theme::pal();
            let ms = scene
                .gpu_ms
                .map_or_else(|| "yok".to_owned(), |t| format!("{t:.2} ms"));
            let text = format!(
                "{}  CPU {:.2} ms  GPU {ms}\n{} parts  {} draws  {} triangles\n{}",
                v.timing.map_or_else(
                    || "FPS — • — ms".to_owned(),
                    |(fps, ms)| format!("FPS {fps:.1} • active {ms:.2} ms")
                ),
                v.cpu,
                v.parts,
                scene.submitted[0],
                scene.submitted[1],
                scene.passes.map_or(String::new(), |[a, b]| format!(
                    "Shadow {a:.2}  Scene {b:.2} ms"
                ))
            );
            let galley = painter.layout(text, theme::mono(12.), p.fg, f32::INFINITY);
            let card = egui::Rect::from_min_size(
                egui::pos2(rect.right() - 12. - galley.size().x - 24., rect.top() + 12.),
                galley.size() + egui::vec2(24., 18.),
            );
            painter.rect_filled(
                card.translate(egui::vec2(0., 2.)),
                kit::cr(12.),
                Color32::from_black_alpha(if theme::is_light() { 14 } else { 50 }),
            );
            painter.rect_filled(card, kit::cr(12.), theme::Pal::alpha(p.panel, 232));
            painter.rect_stroke(
                card,
                kit::cr(12.),
                egui::Stroke::new(1.0_f32, p.line),
                egui::StrokeKind::Inside,
            );
            painter.galley(card.min + egui::vec2(12., 9.), galley, p.fg);
        }
        draw_effects_and_gui(ui, rect, &painter, cam, &self.model, self.play.is_some());
        if self.play.is_none() {
            self.interact_scene(ui, rect, &response);
        } else {
            self.play_pointer(rect, &response);
            if let Some(Value::Text(text)) = self
                .model
                .child(self.model.service(C::StarterGui), "HUD")
                .and_then(|id| self.model.property(id, "Text"))
            {
                painter.text(
                    rect.center_top() + egui::vec2(0., 20.),
                    egui::Align2::CENTER_TOP,
                    text,
                    egui::FontId::proportional(20.),
                    Color32::BLACK,
                );
            }
        }
    }
}

fn project_world(vp: Mat4, rect: egui::Rect, world: Vec3) -> Option<egui::Pos2> {
    let clip = vp * world.extend(1.0);
    if clip.w <= 0.05 {
        return None;
    }
    let ndc = clip.truncate() / clip.w;
    if ndc.z < 0.0 || ndc.z > 1.2 {
        return None;
    }
    Some(egui::pos2(
        rect.center().x + ndc.x * rect.width() * 0.5,
        rect.center().y - ndc.y * rect.height() * 0.5,
    ))
}

fn world_pos_of(m: &DataModel, id: InstanceId) -> Option<Vec3> {
    if let Some(Value::Vector3(p)) = m.property(id, "Position") {
        let v = Vec3::from(*p);
        if m.class(id) == Some(C::Attachment) {
            if let Some(parent) = m.parent(id).and_then(|pid| world_pos_of(m, pid)) {
                return Some(parent + v);
            }
        }
        return Some(v);
    }
    m.parent(id).and_then(|pid| world_pos_of(m, pid))
}

fn color3_rgba(m: &DataModel, id: InstanceId, key: &str, default: [f32; 3], alpha: u8) -> Color32 {
    let [r, g, b] = match m.property(id, key) {
        Some(Value::Color3(c)) => *c,
        _ => default,
    };
    Color32::from_rgba_unmultiplied(
        (r.clamp(0., 1.) * 255.) as u8,
        (g.clamp(0., 1.) * 255.) as u8,
        (b.clamp(0., 1.) * 255.) as u8,
        alpha,
    )
}

fn draw_effects_and_gui(
    ui: &Ui,
    rect: egui::Rect,
    painter: &egui::Painter,
    cam: Camera,
    m: &DataModel,
    playing: bool,
) {
    let vp = cam.matrix(rect.aspect_ratio());
    let t = ui.input(|i| i.time) as f32;
    let num = |id, key, def| match m.property(id, key) {
        Some(Value::Number(n)) => *n as f32,
        _ => def,
    };

    // Walk Workspace for 3D VFX, Decals, Beams, Trails, and world GUIs
    let mut stack = vec![m.service(C::Workspace)];
    while let Some(id) = stack.pop() {
        stack.extend_from_slice(m.children(id));
        let Some(class) = m.class(id) else { continue };
        let enabled = m.property(id, "Enabled") != Some(&Value::Bool(false));
        if !enabled {
            continue;
        }
        match class {
            C::ParticleEmitter | C::Fire | C::Smoke | C::Sparkles => {
                let Some(origin) = m.parent(id).and_then(|pid| world_pos_of(m, pid)) else {
                    continue;
                };
                let count = match class {
                    C::ParticleEmitter => (num(id, "Rate", 20.) * 0.4).clamp(4., 18.) as usize,
                    C::Fire => 10,
                    C::Smoke => 8,
                    C::Sparkles => 9,
                    _ => 0,
                };
                for idx in 0..count {
                    let seed = idx as f32 * 1.618 + (id.index() as f32 * 0.37);
                    let life = (t * if class == C::Smoke { 0.45 } else { 0.9 } + seed) % 1.0;
                    let spread = if class == C::Sparkles { 1.4 } else { 0.55 };
                    let rise = match class {
                        C::Fire => life * (1.2 + num(id, "Heat", 9.) * 0.14),
                        C::Smoke => life * num(id, "RiseVelocity", 2.).max(0.5) * 1.6,
                        C::ParticleEmitter => life * num(id, "Speed", 5.) * 0.35,
                        _ => (seed * 3.1 + t * 2.).sin() * 0.6,
                    };
                    let offset = Vec3::new(
                        (seed * 7.3).sin() * spread * (0.3 + life),
                        rise,
                        (seed * 5.1).cos() * spread * (0.3 + life),
                    );
                    if let Some(pos) = project_world(vp, rect, origin + offset) {
                        let alpha = ((1.0 - life) * 200.0) as u8;
                        let col = match class {
                            C::Sparkles => color3_rgba(m, id, "SparkleColor", [1., 0.85, 0.25], alpha),
                            C::Fire if life > 0.5 => {
                                color3_rgba(m, id, "SecondaryColor", [1., 0.88, 0.35], alpha)
                            }
                            _ => color3_rgba(m, id, "Color", [0.4, 0.75, 1.], alpha),
                        };
                        let r = match class {
                            C::Smoke => 4. + life * num(id, "Size", 1.2) * 6.,
                            C::Fire => (1. - life * 0.6) * (num(id, "Size", 5.) * 1.4).clamp(3., 12.),
                            C::Sparkles => 2.5 + (t * 6. + seed).sin().abs() * 2.5,
                            _ => (num(id, "Size", 0.45) * 9.).clamp(2.5, 10.),
                        };
                        painter.circle_filled(pos, r, col);
                    }
                }
            }
            C::Beam | C::Trail => {
                let a0 = match m.property(id, "Attachment0") {
                    Some(Value::Text(p)) if !p.is_empty() => m.resolve_path(p).and_then(|x| world_pos_of(m, x)),
                    _ => None,
                };
                let a1 = match m.property(id, "Attachment1") {
                    Some(Value::Text(p)) if !p.is_empty() => m.resolve_path(p).and_then(|x| world_pos_of(m, x)),
                    _ => None,
                };
                if let (Some(p0), Some(p1)) = (a0, a1) {
                    if let (Some(s0), Some(s1)) = (project_world(vp, rect, p0), project_world(vp, rect, p1)) {
                        let col = color3_rgba(m, id, "Color", [0.35, 0.82, 1.], 220);
                        let w = num(id, "Width0", 1.).clamp(0.5, 8.) * 3.0;
                        painter.line_segment([s0, s1], egui::Stroke::new(w, col));
                    }
                }
            }
            C::Decal | C::Texture => {
                if let Some(pid) = m.parent(id) {
                    if let Some((center, half)) = purna_renderer::bounds(m, pid) {
                        let top = center + Vec3::Y * (half.y + 0.02);
                        if let Some(sp) = project_world(vp, rect, top) {
                            let col = color3_rgba(m, id, "Color3", [0.45, 0.85, 0.7], 170);
                            painter.rect_stroke(
                                egui::Rect::from_center_size(sp, egui::vec2(18., 18.)),
                                3.0,
                                egui::Stroke::new(1.5, col),
                                egui::StrokeKind::Inside,
                            );
                        }
                    }
                }
            }
            C::BillboardGui | C::SurfaceGui => {
                let target = match m.property(id, "Adornee") {
                    Some(Value::Text(p)) if !p.is_empty() => m.resolve_path(p),
                    _ => m.parent(id),
                };
                if let Some(tid) = target {
                    if let Some(mut pos) = world_pos_of(m, tid) {
                        if let Some(Value::Vector3(off)) = m.property(id, "StudsOffset") {
                            pos += Vec3::from(*off);
                        } else {
                            pos += Vec3::Y * 2.0;
                        }
                        if let Some(sp) = project_world(vp, rect, pos) {
                            let label = m
                                .children(id)
                                .iter()
                                .find_map(|&cid| match m.property(cid, "Text") {
                                    Some(Value::Text(tx)) if !tx.is_empty() => Some(tx.clone()),
                                    _ => None,
                                })
                                .unwrap_or_else(|| m.name(id).unwrap_or("BillboardGui").to_owned());
                            let card = egui::Rect::from_center_size(sp, egui::vec2(130., 28.));
                            painter.rect_filled(card, 6.0, Color32::from_rgba_unmultiplied(18, 22, 34, 210));
                            painter.rect_stroke(card, 6.0, egui::Stroke::new(1., Color32::from_rgb(90, 145, 255)), egui::StrokeKind::Inside);
                            painter.text(card.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(12.5), Color32::WHITE);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // ScreenGui children during Play
    if !playing {
        return;
    }
    let sg = m.service(C::StarterGui);
    for &gui_id in m.children(sg) {
        if m.class(gui_id) != Some(C::ScreenGui)
            || m.property(gui_id, "Enabled") == Some(&Value::Bool(false))
        {
            continue;
        }
        let has_list = m.children(gui_id).iter().any(|&c| m.class(c) == Some(C::UIListLayout));
        let mut cursor_y = rect.top() + 54.;
        for &cid in m.children(gui_id) {
            let Some(cc) = m.class(cid) else { continue };
            if !matches!(
                cc,
                C::Frame | C::TextLabel | C::TextButton | C::TextBox | C::ImageLabel | C::ImageButton | C::ScrollingFrame
            ) {
                continue;
            }
            if m.property(cid, "Visible") == Some(&Value::Bool(false)) {
                continue;
            }
            let pos_v = match m.property(cid, "Position") {
                Some(Value::Vector3(v)) => *v,
                _ => [0.04, 0.1, 0.],
            };
            let size_v = match m.property(cid, "Size") {
                Some(Value::Vector3(v)) => *v,
                _ => [0.24, 0.07, 0.],
            };
            let w = (size_v[0].clamp(0.05, 0.9) * rect.width()).max(90.);
            let h = (size_v[1].clamp(0.03, 0.8) * rect.height()).max(28.);
            let x = rect.left() + pos_v[0].clamp(0., 0.9) * rect.width();
            let y = if has_list {
                let yy = cursor_y;
                cursor_y += h + 8.;
                yy
            } else {
                rect.top() + pos_v[1].clamp(0., 0.9) * rect.height()
            };
            let elem_rect = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
            let corner = m
                .children(cid)
                .iter()
                .find(|&&x| m.class(x) == Some(C::UICorner))
                .map_or(4.0, |&x| num(x, "CornerRadius", 8.0));
            let bg_alpha = ((1.0 - num(cid, "BackgroundTransparency", 0.15).clamp(0., 1.)) * 255.) as u8;
            let bg = color3_rgba(m, cid, "BackgroundColor3", [0.14, 0.17, 0.24], bg_alpha);
            painter.rect_filled(elem_rect, corner, bg);
            if let Some(&stroke_id) = m.children(cid).iter().find(|&&x| m.class(x) == Some(C::UIStroke)) {
                if m.property(stroke_id, "Enabled") != Some(&Value::Bool(false)) {
                    let scol = color3_rgba(m, stroke_id, "Color", [0.35, 0.56, 0.96], 230);
                    painter.rect_stroke(
                        elem_rect,
                        corner,
                        egui::Stroke::new(num(stroke_id, "Thickness", 1.5), scol),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            let txt = match m.property(cid, "Text") {
                Some(Value::Text(s)) if !s.is_empty() => s.as_str(),
                _ => match m.property(cid, "PlaceholderText") {
                    Some(Value::Text(s)) => s.as_str(),
                    _ => "",
                },
            };
            if !txt.is_empty() {
                let tcol = color3_rgba(m, cid, "TextColor3", [0.96, 0.97, 0.99], 255);
                painter.text(
                    elem_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    txt,
                    egui::FontId::proportional(num(cid, "TextSize", 15.).clamp(10., 36.)),
                    tcol,
                );
            }
        }
    }
}
