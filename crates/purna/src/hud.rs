//! Game GUI of the player: `purna_hud` painting through egui, without any Studio code.
use purna_core::{gui, ClassName as C, DataModel, Value};
use purna_gfx::{wgpu, Graphics};
use purna_hud::{egui, Buttons, Images, Pointer};
use purna_renderer::{Camera, Vec3};
use purna_runtime::Play;

pub struct Hud {
    ctx: egui::Context,
    painter: egui_wgpu::Renderer,
    images: Images,
    canvas: purna_hud::Canvas,
    pointer: Pointer,
}

/// Pointer state collected from window events, in logical points.
#[derive(Default)]
pub struct Mouse {
    pub at: Option<[f32; 2]>,
    pub pressed: bool,
    pub released: bool,
    pub secondary: bool,
    pub wheel: [f32; 2],
}

/// Apply typed text to the focused `TextBox`. Returns true while a box owns the keyboard.
pub fn type_text(play: &mut Play, m: &mut DataModel, typed: &mut Vec<String>) -> bool {
    let typed = std::mem::take(typed);
    for piece in typed {
        let Some(id) = play.focus() else {
            break;
        };
        let multiline = gui::flag(m, id, "MultiLine", false);
        let mut text = match m.property(id, "Text") {
            Some(Value::Text(t)) => t.clone(),
            _ => String::new(),
        };
        match piece.as_str() {
            "\u{1b}" => play.set_focus(m, None, false),
            "\r" | "\n" if !multiline => play.set_focus(m, None, true),
            "\u{8}" => {
                text.pop();
                let _ = m.set_property(id, "Text", Value::Text(text));
            }
            _ => {
                text.extend(piece.chars().filter(|c| !c.is_control() || *c == '\r'));
                if text.len() <= 4096 {
                    let _ = m.set_property(id, "Text", Value::Text(text.replace('\r', "\n")));
                }
            }
        }
    }
    play.focus().is_some()
}

impl Hud {
    pub fn new(g: &Graphics) -> Self {
        Self {
            ctx: Default::default(),
            painter: egui_wgpu::Renderer::new(&g.device, g.format(), None, 1, false),
            images: Default::default(),
            canvas: Default::default(),
            pointer: Default::default(),
        }
    }

    /// Delivers pointer input to the GUI, then draws it over `target`.
    /// A left click that misses the GUI goes to the `ClickDetector` under the cursor.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        g: &Graphics,
        target: &wgpu::TextureView,
        play: &mut Play,
        m: &mut DataModel,
        camera: Camera,
        mouse: &mut Mouse,
        scene: &purna_renderer::Renderer,
    ) {
        let pixels = g.window.inner_size();
        let scale = g.window.scale_factor() as f32;
        let view = egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(pixels.width as f32, pixels.height as f32) / scale,
        );
        play.set_screen([view.width(), view.height()]);
        let at = mouse.at.map(|[x, y]| egui::pos2(x, y));
        let pick = |m: &DataModel, eye: Vec3, dir: Vec3| purna_renderer::pick(m, eye, dir, None);
        let layers = if play.canvas().is_some() {
            vec![purna_hud::screen_layer(m, view, None)]
        } else {
            purna_hud::layers(m, camera, view, pick)
        };
        let picks = purna_hud::picks(m, &layers, at);
        let buttons = Buttons {
            inside: at.is_some(),
            pressed: std::mem::take(&mut mouse.pressed),
            released: std::mem::take(&mut mouse.released),
            secondary: std::mem::take(&mut mouse.secondary),
            wheel: std::mem::take(&mut mouse.wheel).into(),
        };
        self.pointer.update(play, m, &picks, buttons);
        if let Some(p) = at.filter(|_| play.canvas().is_none() && play.detectors && !picks.opaque) {
            let n = (p - view.center()) / view.size() * 2.;
            let far = camera
                .matrix(view.aspect_ratio())
                .inverse()
                .project_point3(Vec3::new(n.x, -n.y, 0.5));
            let dir = (far - camera.eye).normalize_or_zero();
            let skip = m.child(m.service(C::Workspace), "Player");
            let part = purna_renderer::pick(m, camera.eye, dir, skip).map(|hit| hit.0);
            play.hover(m, part);
            if let Some(part) = part {
                if buttons.pressed {
                    play.click(m, part, false);
                }
                if buttons.secondary {
                    play.click(m, part, true);
                }
            }
        }

        // Rebuilt so that changes made by the signal handlers show in this frame.
        let canvas = play.canvas();
        let layers = if canvas.is_some() {
            vec![purna_hud::screen_layer(m, view, None)]
        } else {
            purna_hud::layers(m, camera, view, pick)
        };
        let hovered = purna_hud::picks(m, &layers, at).button.map(|b| b.0.id);
        let mut raw = egui::RawInput {
            screen_rect: Some(view),
            ..Default::default()
        };
        raw.viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(scale);
        let images = &mut self.images;
        let out = self.ctx.run(raw, |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            if canvas.is_none() {
                purna_hud::paint_world(
                    m,
                    purna_hud::EffectSource::Play(play),
                    scene,
                    camera,
                    view,
                    &painter,
                    images,
                );
            }
            if let Some(data) = &canvas {
                self.canvas
                    .paint(&painter, view, std::path::Path::new("."), data);
                self.canvas.warnings.clear();
            }
            purna_hud::paint(m, &painter, view, &layers, images, hovered, None, None);
        });
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [pixels.width, pixels.height],
            pixels_per_point: out.pixels_per_point,
        };
        let jobs = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        for (id, data) in &out.textures_delta.set {
            self.painter.update_texture(&g.device, &g.queue, *id, data);
        }
        let mut encoder = g.device.create_command_encoder(&Default::default());
        let mut commands =
            self.painter
                .update_buffers(&g.device, &g.queue, &mut encoder, &jobs, &screen);
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: if canvas.is_some() {
                                wgpu::LoadOp::Clear(wgpu::Color::BLACK)
                            } else {
                                wgpu::LoadOp::Load
                            },
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.painter.render(&mut pass, &jobs, &screen);
        }
        commands.push(encoder.finish());
        g.queue.submit(commands);
        for id in &out.textures_delta.free {
            self.painter.free_texture(id);
        }
    }
}
