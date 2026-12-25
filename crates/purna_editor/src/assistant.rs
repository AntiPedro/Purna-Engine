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
    settings_open: bool,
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
            last.push_str("\nUse only C++20 game code. Include <Purna.hpp> and define void Start() or void Update(float dt). Use Instance::New, purna::workspace(), part[\"Position\"] and .Call(). ModuleScripts are C++ headers included by dotted project path.");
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
        let full = ui.available_width();
        kit::caption(ui, tr("Provider"));
        egui::ComboBox::from_id_salt("assistant-provider")
            .width(full)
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
        ui.horizontal_wrapped(|ui| {
            for (p, label) in [
                (Protocol::OpenAI, "OpenAI"),
                (Protocol::Anthropic, "Anthropic"),
                (Protocol::Gemini, "Gemini"),
            ] {
                ui.radio_value(&mut c.protocol, p, label);
            }
        });
        kit::caption(ui, tr("Base URL"));
        if ui
            .add(egui::TextEdit::singleline(&mut c.base).desired_width(f32::INFINITY))
            .changed()
        {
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
            kit::caption(ui, tr(label));
            ui.add(
                egui::TextEdit::singleline(value)
                    .password(true)
                    .desired_width(f32::INFINITY),
            );
        }
        ui.add_space(2.);
        if kit::button(
            ui,
            tr("Refresh models"),
            Some("refresh-cw"),
            kit::Kind::Outline,
        )
        .clicked()
        {
            self.revision = 0;
            self.job = Some(Job::start(c.clone(), None));
            self.status.clear();
        }
        kit::caption(ui, tr("Model ID"));
        egui::ComboBox::from_id_salt("assistant-model")
            .width(full)
            .selected_text(&c.model)
            .show_ui(ui, |ui| {
                for m in &self.models {
                    ui.selectable_value(&mut c.model, m.clone(), m);
                }
            });
        ui.add(egui::TextEdit::singleline(&mut c.model).desired_width(f32::INFINITY));
        ui.add(egui::Slider::new(&mut c.temperature, 0.0..=1.0).text(tr("Temperature")));
        ui.add(
            egui::DragValue::new(&mut c.max_tokens)
                .range(1..=131072)
                .prefix(format!("{}: ", tr("Max tokens"))),
        );
        for (label, value) in [
            (tr("Stream"), &mut c.stream),
            (tr("Scene tools"), &mut c.tools),
        ] {
            ui.horizontal(|ui| {
                kit::switch(ui, value);
                ui.label(label);
            });
        }
        if c.tools {
            ui.label(
                egui::RichText::new(tr("Read access may share scripts and Output."))
                    .font(theme::font(12.0))
                    .color(theme::pal().muted),
            );
        }
        ui.add_space(2.);
        if kit::button(ui, tr("Save"), Some("check"), kit::Kind::Primary).clicked() {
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
        egui::TopBottomPanel::top("assistant-head")
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(4, 2)))
            .show_separator_line(false)
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    kit::icon(ui, "sparkles", 15.0, p.muted);
                    let model = if a.config.model.trim().is_empty() {
                        tr("No model selected").to_owned()
                    } else {
                        a.config.model.clone()
                    };
                    ui.label(
                        egui::RichText::new(model)
                            .font(theme::font_m(12.0))
                            .color(p.muted),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kit::icon_btn(ui, "settings", 28.0, 16.0, a.settings_open)
                            .on_hover_text(tr("Assistant settings"))
                            .clicked()
                        {
                            a.settings_open = !a.settings_open;
                        }
                        if !a.chat.is_empty()
                            && !busy
                            && kit::icon_btn(ui, "trash-2", 28.0, 15.0, false)
                                .on_hover_text(tr("Clear chat"))
                                .clicked()
                        {
                            a.chat.clear();
                            a.status.clear();
                        }
                    });
                });
            });
        let composer = ui.id().with("assistant-draft");
        egui::TopBottomPanel::bottom("assistant-composer")
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 8)))
            .show_separator_line(false)
            .show_inside(ui, |ui| {
                let focused = ui.memory(|m| m.has_focus(composer));
                if focused
                    && can_send
                    && ui.input_mut(|i| {
                        !i.modifiers.shift && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    })
                {
                    send = true;
                }
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        if focused {
                            theme::Pal::alpha(p.fg, 110)
                        } else {
                            p.line
                        },
                    ))
                    .corner_radius(kit::cr(22.0))
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 8,
                        top: 8,
                        bottom: 8,
                    })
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
                                kit::spinner(
                                    ui,
                                    egui::Rect::from_center_size(
                                        rect.left_center() + egui::vec2(8.0, 0.0),
                                        egui::Vec2::splat(15.0),
                                    ),
                                    p.muted,
                                );
                                ui.painter().text(
                                    rect.left_center() + egui::vec2(24.0, 0.0),
                                    egui::Align2::LEFT_CENTER,
                                    if a.actions.is_empty() {
                                        tr("Thinking…")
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
                                        .id(composer)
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
            .stick_to_bottom(!a.chat.is_empty())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(4.0);
                if a.settings_open {
                    ui.add_enabled_ui(!busy, |ui| kit::card(ui, |ui| a.settings(ui)));
                    ui.add_space(10.0);
                }
                if a.chat.is_empty() && !a.settings_open {
                    empty_state(ui, &p, &mut a.draft);
                }
                let last = a.chat.len().saturating_sub(1);
                for (i, (user, text)) in a.chat.iter().enumerate() {
                    message(
                        ui,
                        &p,
                        *user,
                        text,
                        busy && i == last && !*user && text.is_empty(),
                    );
                    ui.add_space(12.0);
                }
                if !a.status.is_empty() {
                    notice(ui, &p, &a.status);
                }
                if !a.actions.is_empty() {
                    kit::card(ui, |ui| {
                        ui.label(
                            egui::RichText::new(tr("Review actions")).font(theme::font_sb(13.0)),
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
                        ui.add_space(2.0);
                        if kit::button(
                            ui,
                            tr("Run and share results"),
                            Some("play"),
                            kit::Kind::Primary,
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
    let fill = if !enabled {
        p.hover
    } else if resp.hovered() {
        theme::Pal::alpha(p.ink, 225)
    } else {
        p.ink
    };
    ui.painter().circle_filled(rect.center(), 16.0, fill);
    kit::paint_icon(
        ui,
        egui::Rect::from_center_size(
            rect.center(),
            egui::Vec2::splat(if stop { 14.0 } else { 17.0 }),
        ),
        if stop { "square" } else { "arrow-up" },
        if enabled { p.ink_fg } else { p.muted },
    );
    resp
}

/// Greeting shown while the conversation is empty, with one-tap suggestions.
fn empty_state(ui: &mut Ui, p: &theme::Pal, draft: &mut String) {
    ui.add_space((ui.available_height() * 0.12).clamp(8.0, 60.0));
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(48.0), egui::Sense::hover());
        ui.painter().circle_filled(rect.center(), 24.0, p.surface);
        ui.painter()
            .circle_stroke(rect.center(), 24.0, egui::Stroke::new(1.0_f32, p.line));
        kit::paint_icon(
            ui,
            egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(22.0)),
            "sparkles",
            p.fg,
        );
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(tr("AI Assistant"))
                .font(theme::font_sb(16.0))
                .color(p.fg),
        );
        ui.label(
            egui::RichText::new(tr("Describe what you want to build, fix or understand."))
                .font(theme::font(12.5))
                .color(p.muted),
        );
        ui.add_space(10.0);
        for text in [
            "Add a spinning platform",
            "Explain the selected script",
            "Find problems in my scene",
        ] {
            if kit::chip(ui, tr(text), None).clicked() {
                *draft = tr(text).to_owned();
            }
        }
    });
}

/// One chat entry: user text in a soft rounded bubble on the right, assistant
/// text as plain prose under a small avatar, tool output collapsed.
fn message(ui: &mut Ui, p: &theme::Pal, user: bool, text: &str, thinking: bool) {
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
                .stroke(egui::Stroke::new(1.0_f32, p.line))
                .corner_radius(kit::cr(18.0))
                .inner_margin(egui::Margin::symmetric(14, 9))
                .show(ui, |ui| {
                    ui.add(egui::Label::new(text).wrap().selectable(true));
                });
        });
    } else {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(22.0), egui::Sense::hover());
            ui.painter().circle_filled(rect.center(), 11.0, p.surface);
            kit::paint_icon(
                ui,
                egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(12.0)),
                "sparkles",
                p.fg,
            );
            ui.label(
                egui::RichText::new("Purna")
                    .font(theme::font_sb(12.0))
                    .color(p.fg),
            );
        });
        if thinking {
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::Vec2::splat(14.0), egui::Sense::hover());
                kit::spinner(ui, rect, p.muted);
                ui.label(
                    egui::RichText::new(tr("Thinking…"))
                        .font(theme::font_i(12.5))
                        .color(p.muted),
                );
            });
        } else {
            ui.add(egui::Label::new(text).wrap().selectable(true));
        }
    }
}

/// Inline error notice.
fn notice(ui: &mut Ui, p: &theme::Pal, text: &str) {
    egui::Frame::new()
        .fill(theme::Pal::alpha(p.red, 24))
        .stroke(egui::Stroke::new(1.0_f32, theme::Pal::alpha(p.red, 90)))
        .corner_radius(kit::cr(12.0))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                kit::icon(ui, "circle-alert", 15.0, p.red);
                ui.add(egui::Label::new(egui::RichText::new(text).color(p.red)).wrap());
            });
        });
}
