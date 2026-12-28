use super::*;
use purna_renderer::{Camera, Renderer, Vec3};
#[derive(Default)]
pub(super) struct Viewport {
    pub camera: Camera,
    pub stats: bool,
    pub profile: bool,
    pub frame_breakdown: [f64; 4],
    pub samples: std::collections::VecDeque<f64>,
    pub x4: bool,
    pub ocean_preview: bool,
    pub flow_overlay: bool,
    pub bloom: bool,
    pub grade: bool,
    pub no_shadows: bool,
    pub size: Option<[u32; 2]>,
    pub(super) scene: Option<(Renderer, egui::TextureId)>,
    timing: Option<(f64, f64)>,
    meter: trace::FrameMeter,
    meter_mode: (bool, bool, bool),
    stats_text: String,
    pub workspace_children: usize,
    cpu: f32,
    pub parts: usize,
    pub tree: u64,
    pub markers: Vec<InstanceId>,
    /// GUI images loaded from project files.
    pub images: std::collections::HashMap<String, Option<egui::TextureHandle>>,
}
fn summary_ms(history: &std::collections::VecDeque<f64>) -> (f64, f64) {
    let mut values: Vec<_> = history.iter().copied().collect();
    if values.is_empty() {
        return (0., 0.);
    }
    values.sort_unstable_by(f64::total_cmp);
    let n = values.len();
    (values[(n * 95).div_ceil(100) - 1], values[n - 1])
}
#[test]
fn profiler_distinguishes_one_spike_from_typical_frames() {
    let mut history = std::collections::VecDeque::from([10.; 20]);
    history[5] = 120.;
    assert_eq!(summary_ms(&history), (10., 120.));
}
#[test]
fn history_retains_raw_spikes_between_meter_updates() {
    let mut v = Viewport {
        stats: true,
        profile: true,
        ..Default::default()
    };
    let start = std::time::Instant::now();
    v.record_frame(start, None, false);
    for i in 1..=100 {
        let active = if i == 51 { 75. } else { 2. };
        v.record_frame(
            start + std::time::Duration::from_millis(i * 10 + if i >= 51 { 70 } else { 0 }),
            Some(active),
            false,
        );
    }
    assert_eq!(v.samples.len(), 100);
    assert_eq!(summary_ms(&v.samples), (2., 75.));
    assert!(v.timing.unwrap().0 < 100.);
    v.record_frame(start + std::time::Duration::from_secs(2), Some(4.), true);
    assert_eq!(v.samples.len(), 1);
    assert!(v.timing.is_none());
}

impl Viewport {
    pub(super) fn record_frame(
        &mut self,
        end: std::time::Instant,
        active: Option<f64>,
        playing: bool,
    ) {
        let mode = (playing, self.profile, self.stats);
        if mode != self.meter_mode {
            self.meter_mode = mode;
            self.meter = Default::default();
            self.timing = None;
            self.stats_text.clear();
            self.samples.clear();
        }
        if let Some(reading) = self.meter.sample(end, active.unwrap_or(0.)) {
            self.timing = Some(reading);
            self.stats_text.clear();
        }
        if self.stats && self.profile {
            if let Some(ms) = active {
                if self.samples.len() == 120 {
                    self.samples.pop_front();
                }
                self.samples.push_back(ms);
            }
        } else {
            self.samples.clear();
        }
    }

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
            ocean_preview: true,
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
        let project = std::path::Path::new(self.filename())
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .to_owned();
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
            scene.set_project_dir(&project);
            scene.bloom = v.bloom;
            scene.grade = v.grade;
            scene.shadows = !v.no_shadows;
            scene.streaming = self.play.is_some();
            scene.interactive_water(v.ocean_preview || self.play.is_some());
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

        let outer = ui.available_rect_before_wrap();
        let rect = device_rect(outer, ui_designer::SCREENS[self.designer.screen].1);
        if self.designer.screen != 0 {
            ui.painter()
                .rect_filled(outer, 0., Color32::from_rgb(14, 16, 21));
        }
        let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
        if rect.width() < 1. || rect.height() < 1. {
            return;
        }
        if self.play.as_ref().is_some_and(|s| s.sim.canvas().is_some()) {
            self.gui_overlay(ui, rect, &response);
            return;
        }
        if self.bar.canvas && self.play.is_none() {
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 0., Color32::from_rgb(31, 35, 42));
            let step = 24.;
            let line = (1., Color32::from_white_alpha(12));
            for x in 0..(rect.width() / step) as usize {
                painter.vline(rect.left() + x as f32 * step, rect.y_range(), line);
            }
            for y in 0..(rect.height() / step) as usize {
                painter.hline(rect.x_range(), rect.top() + y as f32 * step, line);
            }
            if !self.gui_overlay(ui, rect, &response) && response.clicked() {
                self.select(None, false);
            }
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
            if self.full_play
                || !matches!(class, Some(C::Camera | C::SpawnLocation))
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
        if v.flow_overlay && !self.full_play {
            let project = |point: Vec3| {
                let ndc = vp.project_point3(point);
                (ndc.is_finite() && (0.0..=1.).contains(&ndc.z)).then(|| {
                    rect.center() + egui::vec2(ndc.x * rect.width(), -ndc.y * rect.height()) * 0.5
                })
            };
            for g in self.model.water.flows.values() {
                let stride = g.width.div_ceil(16);
                for z in (0..g.depth.len() / g.width).step_by(stride) {
                    for x in (0..g.width).step_by(stride) {
                        let i = z * g.width + x;
                        let [vx, vz] = g.velocity[i];
                        if g.depth[i] < 0.002 || vx.hypot(vz) < 0.03 {
                            continue;
                        }
                        let point = Vec3::new(
                            g.origin[0] + (x as f32 + 0.5) * g.step[0],
                            g.bed[i] + g.depth[i],
                            g.origin[1] + (z as f32 + 0.5) * g.step[1],
                        );
                        if let (Some(a), Some(b)) =
                            (project(point), project(point + Vec3::new(vx, 0., vz)))
                        {
                            let dir = b - a;
                            if rect.contains(a) && dir.length() > 0.1 {
                                painter.arrow(
                                    a,
                                    dir.normalized() * (10. + vx.hypot(vz).min(7.) * 2.),
                                    egui::Stroke::new(1.6_f32, Color32::from_rgb(255, 219, 95)),
                                );
                            }
                        }
                    }
                }
            }
        }
        if scene.water_visible() {
            if self.play.is_none() {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(33));
            }
            if scene.water_loading() || scene.water_failed() {
                ui.painter_at(rect).text(
                    rect.left_bottom() + egui::vec2(12., -12.),
                    egui::Align2::LEFT_BOTTOM,
                    tr(if scene.water_failed() {
                        "Water preview · FFT unavailable"
                    } else if scene.water_slow() {
                        "Animated water active · detail delayed"
                    } else {
                        "Preparing water detail…"
                    }),
                    egui::FontId::proportional(13.),
                    Color32::WHITE,
                );
            }
        }
        if v.stats && !self.full_play {
            let p = theme::pal();
            let graph = v.profile && !v.samples.is_empty();
            if v.stats_text.is_empty() {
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
                let text = if let Some(play) = &self.play {
                    let [physics, other] = play.sim.frame_ms;
                    let text = format!("{text}\nPhysics {physics:.2} ms  Other sim {other:.2} ms");
                    if v.profile {
                        let [sync, control, solver, contacts, publish, client, server, post, events] =
                            play.sim.phase_ms;
                        format!("{text}\nSync {sync:.1}  Control {control:.1}  Solver {solver:.1}  Contacts {contacts:.1} ms\nWrite {publish:.1}  Scripts {:.1}  Post {post:.1}  Events {events:.1} ms",client+server)
                    } else {
                        text
                    }
                } else {
                    text
                };
                let text = if !self.model.water.flows.is_empty() {
                    let cells = self
                        .model
                        .water
                        .flows
                        .values()
                        .map(|g| g.depth.iter().filter(|&&d| d > 0.002).count())
                        .sum::<usize>();
                    let volume = self
                        .model
                        .water
                        .flows
                        .values()
                        .map(|g| g.volume())
                        .sum::<f32>();
                    format!(
                        "{text}\n{} {:.2} ms  {} {cells}  {} {volume:.1} stud³",
                        tr("TerrainFlow"),
                        self.model.water.flow_ms,
                        tr("Wet cells"),
                        tr("Water volume")
                    )
                } else {
                    text
                };
                let [drawn, total] = scene.cluster_triangles;
                let text = if total > 0 {
                    format!("{text}\nMesh triangles {drawn} / {total}")
                } else {
                    text
                };
                let text = if v.profile {
                    let [acquire, ui_ms, scene_ms, present] = v.frame_breakdown;
                    format!("{text}\nAcquire {acquire:.1}  UI {ui_ms:.1}  Draw {scene_ms:.1}  Present {present:.1} ms")
                } else {
                    text
                };
                let text = if graph {
                    let (p95, peak) = summary_ms(&v.samples);
                    format!(
                        "{text}\nActive · {} frames  P95 {p95:.1}  Max {peak:.1} ms",
                        v.samples.len()
                    )
                } else {
                    text
                };
                v.stats_text = text;
            }
            let galley =
                painter.layout(v.stats_text.clone(), theme::mono(12.), p.fg, f32::INFINITY);
            let card = egui::Rect::from_min_size(
                egui::pos2(rect.right() - 12. - galley.size().x - 24., rect.top() + 12.),
                galley.size() + egui::vec2(24., if graph { 54. } else { 18. }),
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
            if graph {
                let bottom = card.bottom() - 8.;
                let left = card.left() + 12.;
                let dx = (card.width() - 24.) / 120.;
                for (i, &ms) in v.samples.iter().enumerate() {
                    let x = left + i as f32 * dx;
                    let color = if ms > 33.34 {
                        p.red
                    } else if ms > 16.67 {
                        p.warn
                    } else {
                        p.ok
                    };
                    painter.line_segment(
                        [
                            egui::pos2(x, bottom),
                            egui::pos2(x, bottom - (ms as f32 * 0.75).clamp(1., 32.)),
                        ],
                        egui::Stroke::new((dx - 0.5).max(1.), color),
                    );
                }
            }
            painter.galley(card.min + egui::vec2(12., 9.), galley, p.fg);
        }
        let mut controls = vec![];
        if let Some(state) = self.play.as_mut() {
            state.pad.clear();
            if self.designer.touch {
                let mut fingers = vec![];
                ui.input(|input| {
                    for event in &input.events {
                        if let egui::Event::Touch { id, phase, pos, .. } = event {
                            state.fingers.retain(|(old, _)| old != id);
                            if matches!(phase, egui::TouchPhase::Start | egui::TouchPhase::Move) {
                                state.fingers.push((*id, *pos));
                            }
                        }
                    }
                    if !input.focused {
                        state.fingers.clear();
                    }
                    fingers.extend(state.fingers.iter().map(|(_, p)| *p));
                    if fingers.is_empty()
                        && response.is_pointer_button_down_on()
                        && input.pointer.primary_down()
                    {
                        fingers.extend(input.pointer.interact_pos());
                    }
                });
                let radius = (rect.width().min(rect.height()) / 10.).min(42.);
                for (point, key) in pad_buttons(rect, radius) {
                    let held = fingers.iter().any(|pos| pos.distance(point) <= radius);
                    if held {
                        state.pad.push(key);
                    }
                    controls.push((point, key, held, radius));
                }
            } else {
                state.fingers.clear();
            }
        }
        let taken = self.gui_overlay(ui, rect, &response)
            || self.play.as_ref().is_some_and(|s| !s.pad.is_empty());
        let paint = ui.painter_at(rect);
        for (point, key, held, radius) in controls {
            paint.circle_filled(
                point,
                radius,
                if held {
                    Color32::from_rgb(30, 126, 220)
                } else {
                    Color32::from_black_alpha(144)
                },
            );
            paint.circle_stroke(point, radius, (1., Color32::WHITE));
            paint.text(
                point,
                egui::Align2::CENTER_CENTER,
                if key == "Space" { "↑" } else { key },
                egui::FontId::proportional(radius * 0.8),
                Color32::WHITE,
            );
        }
        if self.play.is_none() {
            if !taken {
                self.interact_scene(ui, rect, &response);
            }
        } else {
            if taken {
                if let Some(state) = self.play.as_mut() {
                    state.pointer_down = false;
                }
            } else {
                self.play_pointer(rect, &response);
            }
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

fn device_rect(outer: egui::Rect, [w, h]: [f32; 2]) -> egui::Rect {
    if w <= 0. || h <= 0. {
        return outer;
    }
    let scale = (outer.width() / w).min(outer.height() / h);
    egui::Rect::from_center_size(outer.center(), egui::vec2(w, h) * scale)
}
fn pad_buttons(rect: egui::Rect, r: f32) -> [(egui::Pos2, &'static str); 5] {
    let origin = rect.left_bottom() + egui::vec2(3.5, -3.5) * r;
    [
        (origin - egui::vec2(0., 2.1) * r, "W"),
        (origin + egui::vec2(0., 2.1) * r, "S"),
        (origin - egui::vec2(2.1, 0.) * r, "A"),
        (origin + egui::vec2(2.1, 0.) * r, "D"),
        (rect.right_bottom() - egui::vec2(1.6, 2.) * r, "Space"),
    ]
}
#[test]
fn device_previews_fit_and_keep_controls_inside() {
    let outer = egui::Rect::from_min_size(egui::pos2(41., 22.), egui::vec2(890., 500.));
    for (_, size) in ui_designer::SCREENS {
        let frame = device_rect(outer, size);
        assert!(outer.expand(0.01).contains_rect(frame));
        if size[0] > 0. {
            assert!((frame.aspect_ratio() - size[0] / size[1]).abs() < 0.001);
        }
        let r = frame.width().min(frame.height()) / 10.;
        for (p, _) in pad_buttons(frame, r) {
            assert!(frame.shrink(r).contains(p));
        }
    }
}
