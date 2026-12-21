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
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_enabled_ui(!busy, |ui| {
                ui.collapsing(tr("Assistant settings"), |ui| a.settings(ui));
            });
            ui.separator();
            for (user, text) in &a.chat {
                ui.strong(if *user { "›" } else { "AI" });
                ui.add(egui::Label::new(text).wrap().selectable(true));
            }
            if !a.status.is_empty() {
                ui.colored_label(Color32::LIGHT_RED, &a.status);
            }
            if !a.actions.is_empty() {
                ui.heading(tr("Review actions"));
                ui.monospace(json!(a.actions).to_string());
                if ui.button(tr("Run and share results")).clicked() {
                    if let Err(err) = a.run(self) {
                        a.cancel();
                        a.status = err.to_string();
                    }
                }
            }
            if busy {
                if ui.button(tr("Stop")).clicked() {
                    a.cancel();
                }
            } else {
                ui.add(
                    egui::TextEdit::multiline(&mut a.draft)
                        .desired_rows(3)
                        .hint_text(tr("Ask about your scene")),
                );
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            self.play.is_none()
                                && a.job.is_none()
                                && !a.config.model.trim().is_empty()
                                && !a.draft.trim().is_empty(),
                            egui::Button::new(tr("Send")),
                        )
                        .clicked()
                    {
                        a.status.clear();
                        a.revision = self.model.revision();
                        a.chat.push((true, std::mem::take(&mut a.draft)));
                        a.ask(
                            self.selection
                                .map(|id| tools::path(&self.model, id))
                                .unwrap_or_default(),
                        );
                    }
                    if ui.button(tr("Clear chat")).clicked() {
                        a.chat.clear();
                        a.status.clear();
                    }
                });
            }
        });
        self.assistant = a;
    }
}
