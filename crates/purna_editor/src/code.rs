use crate::Editor;
use egui::{Color32, FontId, RichText, TextFormat, Ui};
use purna_core::{ClassName as C, InstanceId, Value};
fn highlight(ui: &Ui, buf: &str, _: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    let mut rest = buf;
    let light = !ui.visuals().dark_mode;

    while let Some(c) = rest.chars().next() {
        let mut len = c.len_utf8();
        let mut color = ui.visuals().text_color();
        if rest.starts_with("//") {
            len = rest.find('\n').unwrap_or(rest.len());
            color = Color32::from_rgb(105, 158, 125)
        } else if c == '#' {
            len = rest.find('\n').unwrap_or(rest.len());
            color = Color32::from_rgb(222, 134, 193)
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
                "int" | "float" | "double" | "bool" | "char" | "void" | "auto" | "const"
                | "static" | "struct" | "class" | "enum" | "namespace" | "using" | "public"
                | "private" | "protected" | "virtual" | "override" | "new" | "delete" | "this"
                | "switch" | "case" | "default" | "try" | "catch" | "throw" | "nullptr"
                | "true" | "false" | "return" | "if" | "else" | "for" | "while" | "do"
                | "break" | "continue" | "std" | "string" | "vector" | "map" | "cout" | "endl"
                | "co_await" | "co_return" | "başla" | "güncelle" | "son" | "basınca"
                | "basılı" | "evet" | "hayır" => {
                    if light {
                        Color32::from_rgb(120, 50, 180)
                    } else {
                        Color32::from_rgb(205, 152, 255)
                    }
                }
                "game" | "script" | "workspace" | "Vector3" | "Color3" | "Print" | "Warn"
                | "purna" | "CFrame" | "task" | "Task" | "TweenInfo" | "Instance" | "parça"
                | "konum" | "boyut" | "hız" | "renk" | "sabitle" | "yaz" => {
                    if light {
                        Color32::DARK_BLUE
                    } else {
                        Color32::from_rgb(104, 189, 255)
                    }
                }
                "New" | "FromRGB" | "GetService" | "FindFirstChild" | "GetChildren" | "Clone"
                | "Connect" => Color32::from_rgb(86, 203, 192),
                _ if c.is_numeric() => Color32::from_rgb(223, 147, 60),
                _ => color,
            }
        }
        job.append(
            &rest[..len],
            0.,
            TextFormat::simple(FontId::monospace(13.), color),
        );
        rest = &rest[len..];
    }
    ui.painter().layout_job(job)
}
fn byte(text: &str, index: usize) -> usize {
    text.char_indices()
        .nth(index)
        .map_or(text.len(), |(at, _)| at)
}
fn suggestions(src: &str, index: usize, force: bool) -> (usize, Vec<&'static str>) {
    let end = byte(src, index);
    let before = &src[..end];
    let word = before
        .rsplit(|c: char| !c.is_alphanumeric() && c != '_')
        .next()
        .unwrap_or_default();
    let context = &before[..end - word.len()];
    let options: &[&str] = if purna_script::language::recognizes(src) {
        if force || !word.is_empty() {
            &[
                "başla",
                "güncelle",
                "son",
                "parça",
                "konum",
                "boyut",
                "hız",
                "renk",
                "sabitle",
                "basılı",
                "basınca",
                "evet",
                "hayır",
                "yaz",
            ]
        } else {
            &[]
        }
    } else if context.ends_with(r#"game().GetService(""#) {
        &[
            "Players",
            "RunService",
            "UserInputService",
            "Lighting",
            "Workspace",
            "ReplicatedStorage",
        ]
    } else if context.ends_with(r#"Instance::New(""#) {
        static CLASSES: std::sync::LazyLock<Vec<&'static str>> = std::sync::LazyLock::new(|| {
            let mut names: Vec<_> = C::INSERTABLE
                .iter()
                .filter(|c| {
                    purna_core::schema::support(c.name())
                        != purna_core::schema::Support::Placeholder
                })
                .map(|c| c.name())
                .collect();
            names.sort_unstable();
            names.dedup();
            names
        });
        &CLASSES
    } else if context.ends_with("[\"") {
        static PROPERTIES: std::sync::LazyLock<Vec<&'static str>> =
            std::sync::LazyLock::new(|| {
                let mut names = vec!["Name", "ClassName", "Parent"];
                for class in C::INSERTABLE
                    .iter()
                    .chain([C::Workspace, C::Lighting, C::SoundService].iter())
                {
                    names.extend(class.properties().map(|p| p.name));
                }
                names.sort_unstable();
                names.dedup();
                names
            });
        &PROPERTIES
    } else if context.ends_with('.') {
        &[
            "Get",
            "Set",
            "GetService",
            "FindFirstChild",
            "FindFirstChildOfClass",
            "GetChildren",
            "GetDescendants",
            "Clone",
            "Destroy",
            "Name",
            "Call",
            "Connect",
            "Once",
            "Disconnect",
            "IsA",
            "SetParent",
            "OnInvoke",
            "drawSprite",
            "drawRect",
            "drawTilemap",
            "drawText",
            "camera",
            "follow",
            "shake",
            "present",
            "begin",
            "hide",
        ]
    } else if context.ends_with("Instance::") {
        &["New"]
    } else if context.ends_with("Color3::") {
        &["FromRGB"]
    } else if context.ends_with("task::") {
        &["delay", "spawn", "wait", "cancel", "defer"]
    } else if force || word.len() >= 2 {
        &[
            "purna",
            "Canvas2D",
            "WasKeyPressed",
            "IsKeyDown",
            "PlayMusic",
            "FadeVolume",
            "game",
            "workspace",
            "script",
            "Vector3",
            "Color3",
            "CFrame",
            "TweenInfo",
            "Instance",
            "RaycastParams",
            "OverlapParams",
            "NextEvent",
            "WaitForChild",
            "Invoke",
            "Task",
            "task",
            "co_await",
            "return",
            "auto",
            "void",
            "Start",
            "Update",
            "Print",
            "Warn",
        ]
    } else {
        &[]
    };
    (
        end - word.len(),
        options
            .iter()
            .copied()
            .filter(|s| s.starts_with(word) && *s != word)
            .take(7)
            .collect(),
    )
}
#[derive(Default, Clone)]
struct Check {
    result: std::sync::Arc<std::sync::OnceLock<Option<(usize, String)>>>,
    hash: Option<egui::Id>,
    due: Option<f64>,
    error: Option<(usize, String)>,
}
fn closing(c: char) -> Option<char> {
    Some(match c {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '"' | '\'' => c,
        _ => return None,
    })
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
        if c == '/' && chars.peek().is_some_and(|(_, ch)| *ch == '/') {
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
    line.split("//")
        .next()
        .unwrap_or_default()
        .trim_end()
        .ends_with('{')
}
fn fold_end(lines: &[&str], start: usize) -> Option<usize> {
    let mut depth = 0;
    for (i, line) in lines.iter().enumerate().skip(start) {
        let t = line.trim_start();
        if block(t) {
            depth += 1;
        } else if t.starts_with('}') {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}
pub fn editor(ui: &mut Ui, e: &mut Editor, id: InstanceId) {
    let reload =
        e.play.is_some() && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S));
    let d = &mut e.model;
    let Some(Value::Text(mut src)) = d.property(id, "Source").cloned() else {
        return;
    };
    let find_id = ui.id().with(("find", id));
    let mut find = ui.data(|data| data.get_temp::<[String; 2]>(find_id));
    if ui.input_mut(|i| {
        i.consume_key(egui::Modifiers::CTRL, egui::Key::F)
            || i.consume_key(egui::Modifiers::CTRL, egui::Key::H)
    }) {
        find = Some(Default::default());
    }
    if let Some([mut needle, mut replacement]) = find {
        let mut close = false;
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut needle).hint_text("Find"));
            ui.add(egui::TextEdit::singleline(&mut replacement).hint_text("Replace"));
            if !needle.is_empty() {
                ui.label(
                    RichText::new(format!("{} matches", src.matches(&needle).count()))
                        .color(crate::theme::pal().muted),
                );
                if !d.locked(id)
                    && crate::kit::button(ui, "Replace all", None, crate::kit::Kind::Outline)
                        .clicked()
                {
                    src = src.replace(&needle, &replacement);
                    if d.set_property(id, "Source", Value::Text(src.clone()))
                        .is_ok()
                    {
                        e.session.dirty = true;
                    }
                }
            }
            close = crate::kit::icon_btn(ui, "x", 26., 14., false).clicked();
        });
        ui.data_mut(|data| {
            if close {
                data.remove::<[String; 2]>(find_id)
            } else {
                data.insert_temp(find_id, [needle, replacement])
            }
        });
    }
    let diagnostic = ui.id().with(("diagnostic", id));
    let now = ui.input(|i| i.time);
    let expanded = purna_script::expand_cpp(d, &src);
    let hash = Some(egui::Id::new((&expanded, d.name(id))));
    let mut check = ui
        .data(|data| data.get_temp::<Check>(diagnostic))
        .unwrap_or_default();
    if check.hash != hash {
        check = Check {
            hash,
            due: Some(now + 0.4),
            error: None,
            result: Default::default(),
        };
    }
    if let Some(due) = check.due {
        if now >= due {
            check.due = None;
            let result = check.result.clone();
            let ctx = ui.ctx().clone();
            let name = d.name(id).unwrap_or("Script").to_owned();
            std::thread::spawn(move || {
                let error = match expanded {
                    Ok(source) => purna_script::syntax_error(&name, &source),
                    Err(e) => {
                        let line = e
                            .split_once(':')
                            .and_then(|(n, _)| n.parse::<usize>().ok())
                            .unwrap_or(1);
                        Some((line, e))
                    }
                };
                let _ = result.set(error);
                ctx.request_repaint();
            });
        } else {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(due - now));
        }
    }
    if let Some(result) = check.result.get() {
        check.error.clone_from(result)
    }
    ui.data_mut(|data| data.insert_temp(diagnostic, check.clone()));
    let mut jump = if e.panes.jump.is_some_and(|(target, _)| target == id) {
        e.panes.jump.take().map(|(_, line)| line)
    } else {
        None
    };
    if let Some((line, msg)) = &check.error {
        ui.horizontal(|ui| {
            if ui
                .selectable_label(
                    false,
                    RichText::new(format!(
                        "{}:{line}  •  {msg}",
                        d.name(id).unwrap_or("Script")
                    ))
                    .color(crate::theme::pal().red),
                )
                .clicked()
            {
                jump = Some(*line)
            }
        });
    }
    egui::ScrollArea::both()
        .id_salt(("source", id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let n = src.matches('\n').count() + 1;
                let key = ui.id().with(("fold", id));
                let lines: Vec<_> = src.split('\n').collect();
                let mut folded = ui
                    .data(|data| data.get_temp::<std::collections::BTreeSet<usize>>(key))
                    .unwrap_or_default();
                folded.retain(|&i| i < n && block(lines[i]) && fold_end(&lines, i).is_some());
                if jump.is_some() {
                    folded.clear();
                    ui.data_mut(|data| data.insert_temp(key, folded.clone()));
                }
                let mut visible = Vec::new();
                let mut i = 0;
                while i < n {
                    visible.push(i);
                    if folded.contains(&i) {
                        i = fold_end(&lines, i).unwrap_or(i);
                    }
                    i += 1;
                }
                let gutter = visible
                    .iter()
                    .map(|&i| {
                        format!(
                            "{:>4} {}",
                            i + 1,
                            if folded.contains(&i) {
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
                    egui::Label::new(RichText::new(gutter).font(FontId::monospace(13.)).weak())
                        .sense(egui::Sense::click()),
                );
                if let Some(pos) = response
                    .interact_pointer_pos()
                    .filter(|_| response.clicked())
                {
                    let row = ((pos.y - response.rect.top()) * visible.len() as f32
                        / response.rect.height()) as usize;
                    if let Some(&i) = visible.get(row).filter(|&&i| block(lines[i])) {
                        if !folded.remove(&i) {
                            folded.insert(i);
                        }
                        ui.data_mut(|data| data.insert_temp(key, folded.clone()));
                        ui.ctx().request_repaint();
                    }
                }
                ui.separator();
                if !folded.is_empty() {
                    let mut edited = None;
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.;
                        for &i in &visible {
                            let mut text = lines[i].to_string();
                            ui.horizontal(|ui| {
                                let mut layout = highlight;
                                if ui
                                    .add_enabled(
                                        !d.locked(id),
                                        egui::TextEdit::singleline(&mut text)
                                            .id_salt((id, i))
                                            .margin(0)
                                            .frame(false)
                                            .font(FontId::monospace(13.))
                                            .desired_width(ui.available_width() - 40.)
                                            .layouter(&mut layout),
                                    )
                                    .changed()
                                {
                                    edited = Some((i, text));
                                }
                                if folded.contains(&i) && ui.small_button("…").clicked() {
                                    folded.remove(&i);
                                    ui.data_mut(|data| data.insert_temp(key, folded.clone()));
                                }
                            });
                        }
                    });
                    if let Some((i, text)) = edited {
                        let mut rows = lines;
                        rows[i] = &text;
                        if d.set_property(id, "Source", Value::Text(rows.join("\n")))
                            .is_ok()
                        {
                            e.session.dirty = true;
                        }
                    }
                    return;
                }
                let mut layout = highlight;
                let menu = ui.id().with(("suggest", id));
                let mut active = ui.data(|data| data.get_temp::<usize>(menu));
                let mut accept = false;
                if let Some(n) = active.as_mut() {
                    ui.input_mut(|i| {
                        use egui::{Key, Modifiers};
                        if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                            *n += 1
                        }
                        if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                            *n = n.saturating_sub(1)
                        }
                        accept = i.consume_key(Modifiers::NONE, Key::Enter)
                            || i.consume_key(Modifiers::NONE, Key::Tab);
                    });
                }
                let original = src.clone();
                let edit_id = ui.make_persistent_id(("code", id));
                let action = if !d.locked(id) && ui.memory(|m| m.has_focus(edit_id)) {
                    ui.input_mut(|i| {
                        [egui::Key::D, egui::Key::Slash]
                            .into_iter()
                            .find(|&k| i.consume_key(egui::Modifiers::CTRL, k))
                    })
                } else {
                    None
                };
                let edit = egui::TextEdit::multiline(&mut src)
                    .code_editor()
                    .font(FontId::monospace(13.))
                    .margin(0)
                    .frame(false)
                    .desired_rows(n.max((ui.available_height() / 15.) as usize).max(24))
                    .desired_width(ui.available_width().max(400.))
                    .id(edit_id)
                    .layouter(&mut layout);
                let editable =
                    !d.locked(id) && e.play.as_ref().is_none_or(|s| s.sim.editable_script(id));
                let mut output = ui.add_enabled_ui(editable, |ui| edit.show(ui)).inner;
                if output.response.has_focus() {
                    if let Some((left, right)) = output
                        .cursor_range
                        .and_then(|r| r.single().map(|c| c.ccursor))
                        .and_then(|c| matching_pair(&src, c.index))
                    {
                        for index in [left, right] {
                            let rect = output
                                .galley
                                .pos_from_ccursor(egui::text::CCursor::new(index))
                                .translate(output.galley_pos.to_vec2());
                            ui.painter().line_segment(
                                [rect.left_bottom(), rect.left_bottom() + egui::vec2(8., 0.)],
                                egui::Stroke::new(2_f32, crate::theme::pal().fg),
                            );
                        }
                    }
                }
                let mut changed = output.response.changed();
                for (line, row) in src.lines().zip(&output.galley.rows) {
                    let pos = output.galley_pos + row.rect.left_top().to_vec2();
                    for j in 0..line.chars().take_while(|c| *c == ' ').count() / 4 {
                        let x = pos.x
                            + 1.
                            + j as f32
                                * ui.fonts(|f| f.glyph_width(&FontId::monospace(13.), ' '))
                                * 4.;
                        ui.painter().vline(
                            x,
                            pos.y..=pos.y + row.rect.height(),
                            egui::Stroke::new(
                                1_f32,
                                crate::theme::Pal::alpha(crate::theme::pal().fg, 28),
                            ),
                        );
                    }
                }
                if let (Some(action), Some(range)) = (action, output.cursor_range) {
                    let [l, r] = range.as_ccursor_range().sorted();
                    let left = byte(&src, l.index);
                    let right = byte(&src, r.index);
                    let start = src[..left].rfind('\n').map_or(0, |n| n + 1);
                    let end = src[right..].find('\n').map_or(src.len(), |n| right + n);
                    let lines = &src[start..end];
                    let next = if action == egui::Key::D {
                        format!("{lines}\n{lines}")
                    } else {
                        lines
                            .split('\n')
                            .map(|s| {
                                s.strip_prefix("//")
                                    .map_or_else(|| format!("//{s}"), str::to_string)
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    };
                    src.replace_range(start..end, &next);
                    changed = true;
                }

                if action.is_none() && editable && output.response.has_focus() {
                    if let Some(mut cursor) = output
                        .cursor_range
                        .and_then(|r| r.single().map(|c| c.ccursor))
                    {
                        let at = byte(&src, cursor.index);
                        let line = src[..at].matches('\n').count();
                        if let Some(row) = output.galley.rows.get(line) {
                            let mut rect = row.rect.translate(output.galley_pos.to_vec2());
                            rect.max.x = output.response.rect.right();
                            ui.painter().rect_filled(
                                rect,
                                0.,
                                crate::theme::Pal::alpha(crate::theme::pal().fg, 12),
                            );
                        }
                        let typed = ui.input(|i| {
                            i.events.iter().find_map(|e| match e {
                                egui::Event::Text(t) if t.chars().count() == 1 => t.chars().next(),
                                _ => None,
                            })
                        });
                        if changed && src.len() == original.len() + 1 && at > 0 {
                            let ch = src[..at].chars().next_back().unwrap_or_default();
                            if typed == Some(ch) {
                                if ")]}\"'".contains(ch) && src[at..].starts_with(ch) {
                                    src.remove(at);
                                } else if let Some(close) = closing(ch) {
                                    src.insert(at, close);
                                } else if src[..at]
                                    .rsplit('\n')
                                    .next()
                                    .is_some_and(|l| l.trim() == "}" && l.ends_with("    }"))
                                {
                                    src.replace_range(at - 5..at - 1, "");
                                    cursor.index -= 4;
                                }
                            }
                        }
                        if changed
                            && ui.input(|i| i.key_pressed(egui::Key::Backspace))
                            && original.len() == src.len() + 1
                            && original.is_char_boundary(at)
                        {
                            if let Some(close) = original[at..].chars().next().and_then(closing) {
                                if src[at..].starts_with(close) {
                                    src.remove(at);
                                }
                            }
                        }
                        let force = ui
                            .input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::Space));
                        let (start, opts) =
                            suggestions(&src, cursor.index, force || active.is_some());
                        if !opts.is_empty()
                            && (active.is_some() || force || typed.is_some())
                            && !ui.input(|i| i.key_pressed(egui::Key::Escape))
                        {
                            let selected = active.unwrap_or(0) % opts.len();
                            let pos = output.galley_pos
                                + output
                                    .galley
                                    .pos_from_cursor(&output.galley.from_ccursor(cursor))
                                    .left_bottom()
                                    .to_vec2();
                            let hint = src[..byte(&src, cursor.index)].rsplit_once('(').and_then(
                                |(prefix, _)| {
                                    [
                                        ("game().GetService", "GetService(std::string name)"),
                                        ("Instance::New", "New(std::string cls, Instance parent)"),
                                        ("Vector3", "Vector3(float x, float y, float z)"),
                                    ]
                                    .into_iter()
                                    .find_map(|(key, text)| prefix.ends_with(key).then_some(text))
                                },
                            );
                            let mut choose = accept.then_some(opts[selected]);
                            egui::Area::new(menu)
                                .order(egui::Order::Foreground)
                                .fixed_pos(pos)
                                .show(ui.ctx(), |ui| {
                                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                                        if let Some(text) = hint {
                                            ui.weak(text);
                                            ui.separator();
                                        }
                                        for (i, name) in opts.iter().enumerate() {
                                            if ui.selectable_label(i == selected, *name).clicked() {
                                                choose = Some(*name)
                                            }
                                        }
                                    });
                                });
                            if let Some(name) = choose {
                                let finish = byte(&src, cursor.index);
                                src.replace_range(start..finish, name);
                                cursor.index = src[..start].chars().count() + name.len();
                                changed = true;
                            } else {
                                ui.data_mut(|data| data.insert_temp(menu, selected));
                            }
                        } else {
                            ui.data_mut(|data| data.remove::<usize>(menu));
                        }
                        if changed {
                            output
                                .state
                                .cursor
                                .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
                        }
                    }
                }
                if accept || !output.response.has_focus() {
                    ui.data_mut(|data| data.remove::<usize>(menu));
                }
                if changed && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    if let Some(mut cursor) = output
                        .cursor_range
                        .and_then(|r| r.single().map(|c| c.ccursor))
                    {
                        let at = src
                            .char_indices()
                            .nth(cursor.index)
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
                if let Some(line) = jump {
                    if let Some(row) = output.galley.rows.get(line.saturating_sub(1)) {
                        ui.scroll_to_rect(
                            row.rect.translate(output.galley_pos.to_vec2()),
                            Some(egui::Align::Center),
                        );
                        let offset = src
                            .split_inclusive('\n')
                            .take(line.saturating_sub(1))
                            .map(|s| s.chars().count())
                            .sum();
                        output
                            .state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(
                                egui::text::CCursor::new(offset),
                            )));
                        output.response.request_focus();
                    }
                }
                if changed || jump.is_some() {
                    output.state.store(ui.ctx(), output.response.id);
                }
                if let Some((line, msg)) = check.error.as_ref().filter(|_| !changed) {
                    if let Some(row) = output.galley.rows.get(line.saturating_sub(1)) {
                        let rect = row.rect.translate(output.galley_pos.to_vec2());
                        let left = rect.left_bottom();
                        let red = crate::theme::pal().red;
                        ui.painter().circle_filled(
                            egui::pos2(response.rect.left() + 4., rect.center().y),
                            3.,
                            red,
                        );
                        let wave = (0..=(rect.width().max(12.) / 2.) as usize)
                            .map(|i| {
                                left + egui::vec2(i as f32 * 2., if i % 2 == 0 { 0. } else { -2. })
                            })
                            .collect();
                        ui.painter()
                            .add(egui::Shape::line(wave, egui::Stroke::new(1_f32, red)));
                        ui.interact(rect, diagnostic, egui::Sense::hover())
                            .on_hover_text(msg);
                    }
                }
                if changed {
                    if let Some(state) = &mut e.play {
                        state.edits.insert(id, src.clone());
                    }
                    match d.set_property(id, "Source", Value::Text(src)) {
                        Ok(()) => e.session.dirty = true,
                        Err(err) => e.panes.error(err.to_string()),
                    }
                }
            });
        });
    if reload {
        let result = e.save_and_replay();
        e.result(result);
    }
}
#[test]
fn nested_brackets_and_folding() {
    assert_eq!(matching_pair(r#"f(")", {2})"#, 2), Some((1, 10)));
    assert_eq!(
        fold_end(&["void f() {", "if (a) {", "Print(a);", "}", "}"], 0),
        Some(4)
    );
}

#[test]
fn completion_follows_native_properties_and_classes() {
    for (text, expected) in [
        (r#"Instance::New("Cylindrical"#, "CylindricalConstraint"),
        (r#"part["ReflectionR"#, "ReflectionRoughness"),
        (r#"light["EnvironmentSpec"#, "EnvironmentSpecularScale"),
    ] {
        assert!(suggestions(text, text.chars().count(), true)
            .1
            .contains(&expected));
    }
}

#[test]
fn purna_script_toolbar_and_completion() -> crate::Result<()> {
    let mut e = Editor::default();
    e.add_purna_script()?;
    let id = e.selection.ok_or("Script missing")?;
    assert_eq!(
        e.model.property(id, "Source"),
        Some(&Value::Text(purna_script::language::TEMPLATE.into()))
    );
    let text = "#!purna\ngün";
    assert!(suggestions(text, text.chars().count(), false)
        .1
        .contains(&"güncelle"));
    Ok(())
}
