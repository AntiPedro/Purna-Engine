use crate::state::UiState;
use bevy_egui::egui::{self, Color32, FontId, RichText, TextFormat, Ui};
use purna_core::{DataModel, InstanceId, Value};
fn highlight(ui: &Ui, buf: &dyn egui::TextBuffer, _: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    let mut rest = buf.as_str();
    let light = !ui.visuals().dark_mode;
    while let Some(c) = rest.chars().next() {
        let mut len = c.len_utf8();
        let mut color = ui.visuals().text_color();
        if rest.starts_with("--") {
            len = rest.find('\n').unwrap_or(rest.len());
            color = Color32::from_rgb(105, 158, 125)
        } else if matches!(c, '\'' | '"' | '`') {
            let mut escaped = false;
            for ch in rest[len..].chars() {
                len += ch.len_utf8();
                if (ch == c && !escaped) || ch == '\n' {
                    break;
                }
                escaped = ch == '\\' && !escaped;
            }
            color = if light {
                Color32::DARK_GREEN
            } else {
                Color32::from_rgb(170, 214, 142)
            }
        } else if c.is_alphanumeric() || c == '_' {
            len = rest
                .find(|x: char| !x.is_alphanumeric() && x != '_')
                .unwrap_or(rest.len());
            color = match &rest[..len] {
                "local" | "function" | "end" | "return" | "if" | "then" | "else" | "elseif"
                | "do" | "repeat" | "until" | "while" | "for" | "in" | "nil" | "true" | "false"
                | "and" | "or" | "not" | "break" | "continue" | "type" => {
                    if light {
                        Color32::from_rgb(120, 50, 180)
                    } else {
                        Color32::from_rgb(205, 152, 255)
                    }
                }
                "game" | "script" | "workspace" | "Vector3" | "Color3" | "print" | "warn"
                | "math" | "CFrame" | "task" | "require" | "TweenInfo" | "Instance" => {
                    if light {
                        Color32::DARK_BLUE
                    } else {
                        Color32::from_rgb(104, 189, 255)
                    }
                }
                _ if c.is_numeric() => Color32::from_rgb(223, 147, 60),
                _ => color,
            }
        }
        job.append(
            &rest[..len],
            0.,
            TextFormat::simple(FontId::monospace(14.), color),
        );
        rest = &rest[len..];
    }
    ui.painter().layout_job(job)
}
fn completion(src: &str, index: usize) -> Option<(usize, &'static str)> {
    let end = src.char_indices().nth(index).map_or(src.len(), |(n, _)| n);
    let word = src[..end]
        .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .next()?;
    if word.len() < 2 || src[end..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    let mut matches = [
        "game",
        "workspace",
        "script",
        "require",
        "Vector3",
        "Color3",
        "CFrame",
        "TweenInfo",
        "Instance",
        "GetService",
        "GetPlayers",
        "WaitForChild",
        "Clone",
        "Destroy",
        "RenderStepped",
        "UserInputService",
        "IsKeyDown",
        "GetChildren",
        "GetPlayerFromCharacter",
        "FindFirstChild",
        "RunService",
        "TweenService",
        "Players",
        "Lighting",
        "LocalPlayer",
        "Heartbeat",
        "Connect",
        "Disconnect",
        "Completed",
        "Position",
        "Rotation",
        "Anchored",
        "Transparency",
        "Raycast",
        "task",
        "delay",
        "spawn",
        "wait",
        "defer",
        "cancel",
        "function",
        "return",
        "local",
        "print",
        "warn",
    ]
    .into_iter()
    .filter(|candidate| candidate.starts_with(word) && candidate.len() > word.len());
    let name = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some((end, &name[word.len()..]))
}
/// Match a bracket adjacent to the caret; ignore quoted text and line comments.
fn matching_pair(source: &str, caret: usize) -> Option<(usize, usize)> {
    let mut stack = vec![];
    let mut quote = None;
    let mut escape = false;
    let mut comment = false;
    let mut chars = source.chars().enumerate().peekable();
    while let Some((i, c)) = chars.next() {
        if comment {
            if c == '\n' {
                comment = false;
            }
            continue;
        }
        if let Some(q) = quote {
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        if c == '-' && chars.peek().is_some_and(|(_, ch)| *ch == '-') {
            comment = true;
            continue;
        }
        match c {
            '"' | '\'' | '`' => quote = Some(c),
            '(' => stack.push((i, ')')),
            '[' => stack.push((i, ']')),
            '{' => stack.push((i, '}')),
            ')' | ']' | '}' => {
                let (start, expected) = stack.pop()?;
                if expected != c {
                    return None;
                }
                if [i, i + 1, start, start + 1].contains(&caret) {
                    return Some((start, i));
                }
            }
            _ => {}
        }
    }
    None
}
fn block(line: &str) -> bool {
    let code = line.split("--").next().unwrap_or_default().trim();
    code.ends_with('{')
        || code.ends_with(" then") && !code.starts_with("elseif ")
        || code.ends_with(" do")
        || code.contains("function") && code.ends_with(')')
}
fn fold_end(lines: &[&str], start: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, line) in lines.iter().enumerate().skip(start) {
        let t = line.trim_start();
        if block(t) {
            depth += 1;
        } else if t == "end" || t.starts_with("end)") || t.starts_with('}') {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}
pub fn editor(ui: &mut Ui, s: &mut UiState, d: &mut DataModel, id: InstanceId) {
    let Some(Value::Text(mut src)) = d.property(id, "Source").cloned() else {
        s.code = None;
        return;
    };
    egui::ScrollArea::both()
        .id_salt(("source", id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let n = src.matches('\n').count() + 1;
                let key = ui.id().with(("fold", id));
                let lines: Vec<_> = src.split('\n').collect();
                let folded = ui
                    .data(|data| data.get_temp::<usize>(key))
                    .filter(|&i| i < lines.len() && block(lines[i]));
                let end = folded.and_then(|i| fold_end(&lines, i));
                let visible: Vec<_> = (0..n)
                    .filter(|&i| !folded.zip(end).is_some_and(|(a, b)| i > a && i <= b))
                    .collect();
                let gutter = visible
                    .iter()
                    .map(|&i| {
                        format!(
                            "{:>4} {}",
                            i + 1,
                            if folded == Some(i) {
                                "▸"
                            } else if block(lines[i]) {
                                "▾"
                            } else {
                                " "
                            }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                let response = ui.add(
                    egui::Label::new(RichText::new(gutter).font(FontId::monospace(14.)).weak())
                        .sense(egui::Sense::click()),
                );
                if let Some(pos) = response
                    .interact_pointer_pos()
                    .filter(|_| response.clicked())
                {
                    let row = ((pos.y - response.rect.top()) * visible.len() as f32
                        / response.rect.height()) as usize;
                    if let Some(&i) = visible.get(row).filter(|&&i| block(lines[i])) {
                        ui.data_mut(|data| {
                            if folded == Some(i) {
                                data.remove::<usize>(key);
                            } else {
                                data.insert_temp(key, i);
                            }
                        });
                    }
                }
                ui.separator();
                if end.is_some() {
                    let preview = visible
                        .iter()
                        .map(|&i| lines[i])
                        .collect::<Vec<_>>()
                        .join("\n");
                    ui.label(highlight(ui, &preview, f32::INFINITY))
                        .on_hover_text("Expand the block to edit");
                    return;
                }
                let mut layout = highlight;
                let edit = egui::TextEdit::multiline(&mut src)
                    .code_editor()
                    .font(FontId::monospace(14.))
                    .margin(0)
                    .desired_rows(n.max(24))
                    .desired_width(ui.available_width().max(400.))
                    .id_salt(("code", id))
                    .layouter(&mut layout);
                let editable = !d.locked(id);
                let mut output = ui.add_enabled_ui(editable, |ui| edit.show(ui)).inner;
                if output.response.has_focus() {
                    if let Some((left, right)) = output
                        .cursor_range
                        .and_then(|r| r.single())
                        .and_then(|c| matching_pair(&src, c.index.into()))
                    {
                        for index in [left, right] {
                            let rect = output
                                .galley
                                .pos_from_cursor(egui::text::CCursor::new(index))
                                .translate(output.galley_pos.to_vec2());
                            ui.painter().line_segment(
                                [rect.left_bottom(), rect.left_bottom() + egui::vec2(8., 0.)],
                                egui::Stroke::new(2., Color32::LIGHT_BLUE),
                            );
                        }
                    }
                }
                let mut changed = output.response.changed();
                if editable
                    && output.response.has_focus()
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Space))
                {
                    if let Some(mut cursor) = output.cursor_range.and_then(|r| r.single()) {
                        if let Some((at, suffix)) = completion(&src, cursor.index.into()) {
                            src.insert_str(at, suffix);
                            cursor.index += suffix.chars().count();
                            output
                                .state
                                .cursor
                                .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
                            changed = true;
                        }
                    }
                }
                if changed && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    if let Some(mut cursor) = output.cursor_range.and_then(|r| r.single()) {
                        let at = src
                            .char_indices()
                            .nth(cursor.index.into())
                            .map_or(src.len(), |(n, _)| n);
                        if let Some(before) = src[..at].strip_suffix('\n') {
                            let line = before.rsplit('\n').next().unwrap_or_default();
                            let mut indent: String =
                                line.chars().take_while(|c| c.is_whitespace()).collect();
                            if block(line) {
                                indent.push_str("    ");
                            }
                            cursor.index += indent.chars().count();
                            src.insert_str(at, &indent);
                            output
                                .state
                                .cursor
                                .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
                        }
                    }
                }
                if changed {
                    output.state.store(ui.ctx(), output.response.id);
                }
                let diagnostic = ui.id().with(("diagnostic", id));
                let signature = egui::Id::new(&src);
                let cached = ui.data(|data| data.get_temp::<(egui::Id, Option<usize>)>(diagnostic));
                let line = if let Some((_, line)) = cached.filter(|(hash, _)| *hash == signature) {
                    line
                } else {
                    let error = purna_script::syntax_error(d.name(id).unwrap_or("Script"), &src);
                    let line = error.map(|(line, message)| {
                        s.logs(vec![purna_script::Message::Error(message)]);
                        line
                    });
                    ui.data_mut(|data| data.insert_temp(diagnostic, (signature, line)));
                    line
                };
                if let Some(line) = line {
                    let height = ui.text_style_height(&egui::TextStyle::Monospace);
                    let left = output.response.rect.min + egui::vec2(0., height * line as f32);
                    ui.painter().line_segment(
                        [left, left + egui::vec2(output.response.rect.width(), 0.)],
                        egui::Stroke::new(1., Color32::LIGHT_RED),
                    );
                }
                if changed {
                    s.checkpoint(d);
                    let _ = d.set_property(id, "Source", Value::Text(src));
                }
            });
        });
}
pub fn bar(ui: &mut Ui, s: &mut UiState, d: &mut DataModel) {
    ui.horizontal(|ui| {
        ui.strong("Luau");
        let width = (ui.available_width() - 62.).max(80.);
        let r = ui.add(
            egui::TextEdit::singleline(&mut s.command_line)
                .font(egui::TextStyle::Monospace)
                .desired_width(width)
                .hint_text("Command Bar  •  Enter to execute"),
        );
        if std::mem::take(&mut s.focus_command) {
            r.request_focus();
        }
        if (ui.button("Run").clicked()
            || r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
            && !s.command_line.trim().is_empty()
        {
            let src = std::mem::take(&mut s.command_line);
            s.command(d, &src);
            r.request_focus();
        }
    });
}

#[test]
fn nested_brackets_and_folding() {
    assert_eq!(matching_pair(r#"f(")", {2})"#, 2), Some((1, 10)));
    assert_eq!(
        fold_end(
            &["local function f()", "if a then", "print(a)", "end", "end"],
            0
        ),
        Some(4)
    );
}
