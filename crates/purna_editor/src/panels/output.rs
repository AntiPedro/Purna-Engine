// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use super::*;
impl Editor {
    pub(crate) fn output(&mut self, ui: &mut Ui) {
        let mut jump = None;
        let s = &mut self.panes;
        if s.start.is_none() {
            s.info("Purna Engine Studio ready")
        }
        let contexts = ["All Contexts", "Studio", "Server", "Client"];
        ui.horizontal(|ui| {
            for (index, opts) in [
                (&mut s.level, ["All Messages", "Info", "Warnings", "Errors"]),
                (&mut s.context, contexts),
            ] {
                egui::ComboBox::from_id_salt(opts[0])
                    .selected_text(opts[*index])
                    .show_ui(ui, |ui| {
                        for (i, label) in opts.into_iter().enumerate() {
                            ui.selectable_value(index, i, label);
                        }
                    });
            }
            if kit::icon_btn(ui, "wrap-text", 28., 15., s.wrap)
                .on_hover_text("Wrap")
                .clicked()
            {
                s.wrap = !s.wrap;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::icon_btn(ui, "trash-2", 28., 15., false)
                    .on_hover_text("Clear output")
                    .clicked()
                {
                    s.log.clear()
                }
                ui.allocate_ui_with_layout(
                    egui::vec2(190., 28.),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        kit::search_field(ui, &mut self.filter, "Filter…");
                    },
                );
            });
        });
        let max = (ui.available_height() - if self.bar.command { 46. } else { 0. }).max(1.);
        let q = self.filter.to_lowercase();
        ui.allocate_ui(egui::vec2(ui.available_width(), max), |ui| {
            ScrollArea::new([!s.wrap, true])
                .stick_to_bottom(true)
                .min_scrolled_height(0.)
                .auto_shrink([false, false])
                .max_height(max)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.;
                    for (time, ctx, level, msg, repeats) in &s.log {
                        if (s.context != 0 && contexts[s.context] != *ctx)
                            || (s.level != 0 && *level != s.level && !(s.level == 1 && *level == 4))
                            || !msg.to_lowercase().contains(&q)
                        {
                            continue;
                        }
                        let p = theme::pal();
                        let color = match level {
                            2 => p.warn,
                            3 => p.red,
                            1 => p.muted,
                            _ => p.fg,
                        };
                        ui.horizontal_top(|ui| {
                            if *repeats > 1 {
                                ui.weak(format!("×{repeats}"));
                            } else {
                                ui.add_space(12.);
                            }
                            ui.label(RichText::new(format!("{time:>8.3}")).monospace().weak());
                            ui.label(
                                RichText::new(format!("{ctx:<6}"))
                                    .monospace()
                                    .color(p.muted),
                            );
                            if *level == 3 {
                                if let Some((file, line)) = location(msg) {
                                    if ui.link(format!("{file}.cpp:{line}")).clicked() {
                                        jump = Some((file.to_owned(), line));
                                    }
                                }
                            }
                            let text =
                                egui::Label::new(RichText::new(msg).monospace().color(color));
                            ui.add(if s.wrap { text.wrap() } else { text.extend() });
                        });
                    }
                });
        });
        if self.bar.command {
            ui.horizontal(|ui| {
                let r = ui.add(
                    TextEdit::singleline(&mut s.cmd)
                        .desired_width((ui.available_width() - 80.).max(10.))
                        .margin(egui::Margin::symmetric(10, 6))
                        .font(theme::mono(12.5))
                        .hint_text("C++ statement • Enter to execute"),
                );
                if (kit::button(ui, "Run", Some("play"), kit::Kind::Primary).clicked()
                    || r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    && !s.cmd.trim().is_empty()
                {
                    let cmd = std::mem::take(&mut s.cmd);
                    let cmd = if purna_script::is_cpp(&cmd) || cmd.contains("void Start(") {
                        cmd
                    } else {
                        format!("#include <Purna.hpp>\nvoid Start(){{ {cmd}; }}")
                    };
                    match purna_script::Runtime::new() {
                        Ok(mut vm) => {
                            let before = self.model.clone();
                            for m in vm.run(&mut self.model, None, &cmd) {
                                match m {
                                    Message::Print(s1) => s.push("Studio", 4, s1),
                                    Message::Warn(w) => s.push("Studio", 2, w),
                                    Message::Error(e) => s.error(e),
                                }
                            }
                            self.session.dirty |=
                                !purna_core::Patch::between(before, &self.model).is_empty();
                            self.selection =
                                self.selection.filter(|&id| self.model.class(id).is_some());
                        }
                        Err(e) => s.error(e.to_string()),
                    }
                    r.request_focus()
                }
            });
        }
        if let Some((file, line)) = jump {
            let mut hits = vec![];
            let mut stack = vec![self.model.root()];
            while let Some(id) = stack.pop() {
                stack.extend_from_slice(self.model.children(id));
                if self.model.property(id, "Source").is_some()
                    && self
                        .model
                        .name(id)
                        .is_some_and(|name| purna_script::script_file_name(name) == file)
                {
                    hits.push(id)
                }
            }
            match hits.as_slice() {
                [id] => {
                    s.script(*id);
                    s.jump = Some((*id, line));
                    self.history.extra.clear();
                }
                [] => s.error(format!("Script no longer found: {file}.cpp")),
                _ => s.error(format!(
                    "Several scripts match {file}.cpp. Give them distinct names."
                )),
            }
        }
    }
}

#[test]
fn clang_location_uses_the_script_and_line() {
    assert_eq!(
        location(r"build: C:\work\My_Game.cpp:12:3: error: expected ';'"),
        Some(("My_Game", 12))
    );
    assert_eq!(location("Script.cpp:0:2"), None);
    assert_eq!(location("no compiler installed"), None);
}

fn location(msg: &str) -> Option<(&str, usize)> {
    let (path, tail) = msg.split_once(".cpp:")?;
    let file = path
        .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .next()?;
    let line = tail.split_once(':')?.0.parse().ok()?;
    (!file.is_empty() && line > 0).then_some((file, line))
}
