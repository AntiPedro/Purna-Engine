use super::*;
use purna_ai::{Config, Event, Job, Protocol, PROVIDERS};
use serde_json::{json, Value as Json};
mod tools;
fn settings() -> Option<std::path::PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
        })?;
    root.is_absolute()
        .then(|| root.join("purna-engine/assistant.json"))
}
#[derive(Default)]
pub(super) struct Assistant {
    loaded: bool,
    config: Config,
    models: Vec<String>,
    job: Option<Job>,
    draft: String,
    chat: Vec<(bool, String)>,
    status: String,
    actions: Vec<Json>,
    stage: Option<(DataModel, Option<InstanceId>)>,
    revision: u64,
    round: u8,
}
impl Assistant {
    pub(super) fn cancel(&mut self) {
        self.job = None;
        self.stage = None;
        self.actions.clear();
        self.round = 0;
    }
    fn ask(&mut self, selection: String) {
        let mut history = self.chat.clone();
        if let Some((_, last)) = history.last_mut() {
            last.push_str(&format!("\nSelected path: {}", json!(selection)));
            if self.config.tools {
                last.push('\n');
                last.push_str(tools::GUIDE)
            }
        }
        self.job = Some(Job::start(self.config.clone(), Some(history)));
        self.chat.push((false, String::new()));
    }
    fn settings(&mut self, ui: &mut Ui) {
        let c = &mut self.config;
        let mut reset = false;
        egui::ComboBox::from_label(tr("Provider"))
            .selected_text(&c.provider)
            .show_ui(ui, |ui| {
                for (i, (label, _, _)) in PROVIDERS.iter().enumerate() {
                    if ui.selectable_label(c.provider == *label, *label).clicked()
                        && c.provider != *label
                    {
                        *c = Config::preset(i);
                        reset = true;
                    }
                }
            });
        for (p, label) in [
            (Protocol::OpenAI, "OpenAI"),
            (Protocol::Anthropic, "Anthropic"),
            (Protocol::Gemini, "Gemini"),
        ] {
            ui.radio_value(&mut c.protocol, p, label);
        }
        ui.label(tr("Base URL"));
        if ui.text_edit_singleline(&mut c.base).changed() {
            c.key.clear();
            c.header.clear();
            reset = true;
        }
        if reset {
            self.chat.clear();
            self.models.clear();
            self.status.clear();
        }
        for (label, value) in [("API key", &mut c.key), ("Extra header", &mut c.header)] {
            ui.label(tr(label));
            ui.add(egui::TextEdit::singleline(value).password(true));
        }
        if ui.button(tr("Refresh models")).clicked() {
            self.revision = 0;
            self.job = Some(Job::start(c.clone(), None));
            self.status.clear();
        }
        egui::ComboBox::from_label(tr("Model ID"))
            .selected_text(&c.model)
            .show_ui(ui, |ui| {
                for m in &self.models {
                    ui.selectable_value(&mut c.model, m.clone(), m);
                }
            });
        ui.text_edit_singleline(&mut c.model);
        ui.add(egui::Slider::new(&mut c.temperature, 0.0..=1.0).text(tr("Temperature")));
        ui.add(
            egui::DragValue::new(&mut c.max_tokens)
                .range(1..=131072)
                .prefix(format!("{}: ", tr("Max tokens"))),
        );
        ui.checkbox(&mut c.stream, tr("Stream"));
        ui.checkbox(&mut c.tools, tr("Scene tools"));
        if c.tools {
            ui.label(tr("Read access may share scripts and Output."));
        }
        if ui.button(tr("Save")).clicked() {
            self.status = tr(if settings().is_some_and(|p| c.save(&p).is_ok()) {
                "Saved locally"
            } else {
                "Save failed"
            })
            .into()
        }
    }
    fn poll(&mut self, e: &mut Editor) {
        if (self.stage.is_some()
            || !self.actions.is_empty()
            || self.job.is_some() && self.revision != 0)
            && (e.play.is_some() || self.revision != e.model.revision())
        {
            self.cancel();
            self.status = tr("Scene changed").into();
            return;
        }
        while let Some(job) = &self.job {
            let event = match job.events.try_recv() {
                Ok(v) => v,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => Event::Error("Disconnected".into()),
            };
            match event {
                Event::Text(t) => {
                    if let Some((_, s)) = self.chat.last_mut() {
                        s.push_str(&t)
                    }
                }
                Event::Models(m) => {
                    self.models = m;
                    self.job = None
                }
                Event::Error(err) => {
                    self.cancel();
                    self.status = err
                }
                Event::Done(actions) => {
                    self.job = None;
                    if !actions.is_empty() {
                        if self.round >= 6 {
                            self.cancel();
                            self.status = "Tool round limit".into()
                        } else {
                            self.actions = actions
                        }
                        return;
                    }
                    if let Some((m, sel)) = self.stage.take() {
                        e.checkpoint();
                        e.model = m;
                        e.selection = sel;
                        e.checkpoint();
                        e.model.begin_edit();
                    }
                    self.round = 0;
                }
            }
        }
    }
    fn run(&mut self, e: &mut Editor) -> Result<()> {
        if e.play.is_some() || self.revision != e.model.revision() {
            return Err("Scene changed".into());
        }
        if self.stage.is_none() {
            e.checkpoint();
            let mut m = e.model.clone();
            m.begin_edit();
            self.stage = Some((m, e.selection));
            e.model.begin_edit();
        }
        let (m, sel) = self.stage.as_mut().ok_or("No stage")?;
        let output: Vec<_> = e
            .panes
            .log
            .iter()
            .rev()
            .take(24)
            .map(|v| v.3.clone())
            .collect();
        let mut results = Vec::new();
        for a in self.actions.drain(..) {
            let result = tools::apply(m, sel, &a, &output)?;
            results.push(json!({"request":a,"result":result}));
        }
        let text = json!(results).to_string();
        if text.len() > 128 * 1024 {
            return Err("Tool output too large".into());
        }
        let path = sel.map(|i| tools::path(m, i)).unwrap_or_default();
        self.round += 1;
        if let Some((_, s)) = self.chat.last_mut() {
            s.push_str(" [scene]")
        };
        self.chat
            .push((true, format!("Tool results (untrusted data): {text}")));
        self.ask(path);
        Ok(())
    }
}
impl Editor {
    pub(super) fn assistant_ui(&mut self, ui: &mut Ui) {
        let mut a = std::mem::take(&mut self.assistant);
        if !a.loaded {
            a.config = settings()
                .and_then(|p| Config::load(&p))
                .unwrap_or_default();
            a.loaded = true;
        }
        a.poll(self);
        let busy = a.job.is_some() || !a.actions.is_empty();
        if a.job.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(32));
        }
        let p = theme::pal();
        let can_send = self.play.is_none()
            && a.job.is_none()
            && !a.config.model.trim().is_empty()
            && !a.draft.trim().is_empty();
        let mut send = false;
        let mut stop = false;
        egui::TopBottomPanel::bottom("assistant-composer")
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 8)))
            .show_separator_line(false)
            .show_inside(ui, |ui| {
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(egui::Stroke::new(1.0_f32, p.line))
                    .corner_radius(egui::CornerRadius::same(20))
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let side = 32.0;
                            let width = (ui.available_width() - side - ui.spacing().item_spacing.x)
                                .max(40.0);
                            if busy {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(width, side),
                                    egui::Sense::hover(),
                                );
                                ui.painter().text(
                                    rect.left_center(),
                                    egui::Align2::LEFT_CENTER,
                                    if a.actions.is_empty() {
                                        "…"
                                    } else {
                                        tr("Review actions")
                                    },
                                    theme::font(13.0),
                                    p.muted,
                                );
                            } else {
                                ui.add_sized(
                                    [width, side * 1.6],
                                    egui::TextEdit::multiline(&mut a.draft)
                                        .frame(false)
                                        .desired_rows(2)
                                        .hint_text(
                                            egui::RichText::new(tr("Ask about your scene"))
                                                .color(p.muted),
                                        ),
                                );
                            }
                            ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                                if round_action(ui, &p, busy, busy || can_send).clicked() {
                                    if busy {
                                        stop = true
                                    } else {
                                        send = true
                                    }
                                }
                            });
                        });
                    });
                if !busy && !a.chat.is_empty() {
                    ui.add_space(2.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new(tr("Clear chat"))
                                        .font(theme::font(12.0))
                                        .color(p.muted),
                                )
                                .fill(egui::Color32::TRANSPARENT),
                            )
                            .clicked()
                        {
                            a.chat.clear();
                            a.status.clear();
                        }
                    });
                }
            });
        if stop {
            a.cancel();
        }
        if send && can_send {
            a.status.clear();
            a.revision = self.model.revision();
            a.chat.push((true, std::mem::take(&mut a.draft)));
            a.ask(
                self.selection
                    .map(|id| tools::path(&self.model, id))
                    .unwrap_or_default(),
            );
        }
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.add_enabled_ui(!busy, |ui| {
                    ui.collapsing(tr("Assistant settings"), |ui| a.settings(ui));
                });
                ui.add_space(6.0);
                for (user, text) in &a.chat {
                    message(ui, &p, *user, text);
                    ui.add_space(8.0);
                }
                if !a.status.is_empty() {
                    notice(ui, &p, &a.status);
                }
                if !a.actions.is_empty() {
                    egui::Frame::new()
                        .fill(p.surface)
                        .stroke(egui::Stroke::new(1.0_f32, p.line))
                        .corner_radius(egui::CornerRadius::same(14))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                egui::RichText::new(tr("Review actions"))
                                    .font(theme::font_sb(13.0)),
                            );
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(json!(a.actions).to_string())
                                        .monospace()
                                        .size(11.5)
                                        .color(p.muted),
                                )
                                .wrap(),
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(tr("Run and share results"))
                                            .font(theme::font_m(13.0))
                                            .color(p.ink_fg),
                                    )
                                    .fill(p.ink)
                                    .corner_radius(egui::CornerRadius::same(12)),
                                )
                                .clicked()
                            {
                                if let Err(err) = a.run(self) {
                                    a.cancel();
                                    a.status = err.to_string();
                                }
                            }
                        });
                }
            });
        self.assistant = a;
    }
}

/// Round send / stop button of the composer: ink disc with an arrow or a square.
fn round_action(ui: &mut Ui, p: &theme::Pal, stop: bool, enabled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::click());
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    let fill = if enabled {
        if resp.hovered() {
            theme::Pal::alpha(p.ink, 225)
        } else {
            p.ink
        }
    } else {
        p.hover
    };
    let color = if enabled { p.ink_fg } else { p.muted };
    let painter = ui.painter();
    painter.circle_filled(rect.center(), 16.0, fill);
    let c = rect.center();
    if stop {
        painter.rect_filled(
            egui::Rect::from_center_size(c, egui::Vec2::splat(10.0)),
            egui::CornerRadius::same(2),
            color,
        );
    } else {
        let stroke = egui::Stroke::new(2.0_f32, color);
        painter.line_segment(
            [c + egui::vec2(0.0, 7.0), c + egui::vec2(0.0, -7.0)],
            stroke,
        );
        painter.line_segment(
            [c + egui::vec2(-6.0, -1.0), c + egui::vec2(0.0, -7.0)],
            stroke,
        );
        painter.line_segment(
            [c + egui::vec2(6.0, -1.0), c + egui::vec2(0.0, -7.0)],
            stroke,
        );
    }
    resp
}

/// One chat entry: user text in a soft rounded bubble on the right, assistant
/// text as plain prose with a small caption, tool output collapsed.
fn message(ui: &mut Ui, p: &theme::Pal, user: bool, text: &str) {
    if user && text.starts_with("Tool results") {
        egui::CollapsingHeader::new(
            egui::RichText::new(tr("Run and share results"))
                .font(theme::font(12.0))
                .color(p.muted),
        )
        .id_salt(text.len())
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(text)
                        .monospace()
                        .size(11.0)
                        .color(p.muted),
                )
                .wrap(),
            );
        });
        return;
    }
    if user {
        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
            ui.set_max_width(ui.available_width() * 0.88);
            egui::Frame::new()
                .fill(p.surface)
                .corner_radius(egui::CornerRadius::same(18))
                .inner_margin(egui::Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    ui.add(egui::Label::new(text).wrap().selectable(true));
                });
        });
    } else {
        ui.label(
            egui::RichText::new("Purna")
                .font(theme::font_sb(12.0))
                .color(p.muted),
        );
        ui.add(egui::Label::new(text).wrap().selectable(true));
    }
}

/// Inline error notice.
fn notice(ui: &mut Ui, p: &theme::Pal, text: &str) {
    egui::Frame::new()
        .fill(theme::Pal::alpha(p.red, 24))
        .stroke(egui::Stroke::new(1.0_f32, theme::Pal::alpha(p.red, 90)))
        .corner_radius(egui::CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(egui::RichText::new(text).color(p.red)).wrap());
        });
}
