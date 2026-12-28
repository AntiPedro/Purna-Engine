use super::*;
pub(super) struct Bar {
    tab: &'static str,
    pub canvas: bool,
    pub radius: f32,
    pub terrain_material: usize,
    pub tool: &'static str,
    pub mode: &'static str,
    pub space: &'static str,
    pub snap: [bool; 2],
    pub steps: [f32; 2],
    pub grid: bool,
    pub command: bool,
    pub focus: bool,
}
impl Default for Bar {
    fn default() -> Self {
        Self {
            tab: "Home",
            canvas: false,
            tool: "Select",
            radius: 8.,
            terrain_material: 4,
            mode: "Test",
            space: "Local",
            snap: [false; 2],
            steps: [1., 45.],
            grid: true,
            command: true,
            focus: false,
        }
    }
}
fn toggle(d: &mut DockState<Panel>, p: Panel) {
    if let Some(pos) = d.find_tab(&p) {
        d.remove_tab(pos);
    } else {
        d.push_to_focused_leaf(p)
    }
}
fn choose(ui: &mut Ui, id: &str, x: &mut &'static str, all: &[&'static str]) {
    egui::ComboBox::from_id_salt(id)
        .width(78.)
        .selected_text(tr(x))
        .show_ui(ui, |ui| {
            for &v in all {
                ui.selectable_value(x, v, tr(v));
            }
        });
}
/// A ribbon command: icon above a caption. The plate fades in on hover, the
/// icon lifts a little and a toggled command keeps a stronger plate.
/// Keep a hit target for the window picker even when localized labels expand.
fn tab_gap(available: f32, tabs: f32, centered: f32) -> Option<f32> {
    let spare = available - tabs - 48.;
    (spare >= 0.).then_some(centered.max(0.).min(spare.max(0.)))
}
fn ribbon_button(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let p = theme::pal();
    let caption = ui
        .painter()
        .layout_no_wrap(tr(label).to_owned(), theme::font_m(11.5), p.fg);
    let width = (caption.size().x + 10.).max(44.);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(width, 44.), egui::Sense::click());
    let hot = r.hovered() && ui.is_enabled();
    let t = kit::ease(ui.ctx(), r.id.with("hot"), hot);
    let on = kit::ease(ui.ctx(), r.id.with("on"), selected);
    let down = kit::ease(
        ui.ctx(),
        r.id.with("down"),
        r.is_pointer_button_down_on() && ui.is_enabled(),
    );
    let plate = rect.shrink2(egui::vec2(0., 1.)).shrink(down * 1.5);
    let alpha = |a: f32| (a * 255.) as u8;
    if t > 0.01 {
        ui.painter()
            .rect_filled(plate, kit::cr(11.), theme::Pal::alpha(p.hover, alpha(t)));
    }
    if on > 0.01 {
        let accent = if theme::is_light() {
            egui::Color32::from_rgb(19, 92, 178)
        } else {
            egui::Color32::from_rgb(72, 161, 255)
        };
        ui.painter().rect_filled(
            plate,
            kit::cr(11.),
            theme::Pal::alpha(accent, alpha(on * 0.17)),
        );
        ui.painter().rect_stroke(
            plate,
            kit::cr(11.),
            egui::Stroke::new(1.0_f32, theme::Pal::alpha(accent, alpha(on * 0.72))),
            egui::StrokeKind::Inside,
        );
    }
    icon(ui, label, 20.).paint_at(
        ui,
        egui::Rect::from_center_size(
            rect.center_top() + egui::vec2(0., 13. - t),
            egui::Vec2::splat(20.),
        ),
    );
    ui.painter().text(
        rect.center_bottom() - egui::vec2(0., 9.),
        egui::Align2::CENTER_CENTER,
        tr(label),
        theme::font_m(11.5),
        kit::mix(p.muted, p.fg, t.max(on)),
    );
    r.clicked()
}
impl Editor {
    pub(super) fn model_action(&mut self, label: &str) -> Result<()> {
        let ids = self.selection_roots();
        let first = *ids.first().ok_or("Select an instance")?;
        let mut m = self.model.clone();
        let mut next = Vec::new();
        let mut group = None;
        let toggle = match label {
            "Anchor" => Some("Anchored"),
            "Lock" => Some("Locked"),
            _ => None,
        };
        let mut toggle_value = None;
        for id in ids {
            let parent = m.parent(id).ok_or("Missing parent")?;
            if m.class(id).is_none_or(C::is_service) {
                return Err("Services are protected".into());
            }
            if let Some(key) = toggle {
                if let Some(Value::Bool(old)) = m.property(id, key) {
                    let enabled = *toggle_value.get_or_insert(!old);
                    m.set_property(id, key, Value::Bool(enabled))?;
                }
                next.push(id);
                continue;
            }
            if m.protected_tree(id) {
                return Err("Locked or protected".into());
            }
            match label {
                "Delete" => m.destroy(id)?,
                "Group" => {
                    let root = if let Some(group) = group {
                        group
                    } else {
                        let group_id = m.create(C::Model, parent)?;
                        group = Some(group_id);
                        next.push(group_id);
                        group_id
                    };
                    m.reparent(id, root)?;
                }
                "Ungroup" if m.class(id) == Some(C::Model) => {
                    for child in m.children(id).to_vec() {
                        m.reparent(child, parent)?;
                        next.push(child);
                    }
                    m.destroy(id)?;
                }
                "Duplicate" | "Paste" => {
                    let new = m.clone_tree(id)?;
                    let base = m
                        .name(id)
                        .ok_or("No name")?
                        .trim_end_matches(|c: char| c.is_ascii_digit())
                        .to_owned();
                    let mut n = 2;
                    while m.child(parent, &format!("{base}{n}")).is_some() {
                        n += 1;
                    }
                    m.set_name(new, &format!("{base}{n}"))?;
                    m.reparent(new, parent)?;
                    self.viewport.camera.place(
                        &mut m,
                        new,
                        (label == "Duplicate").then_some(id),
                    )?;
                    next.push(new);
                }
                _ => return Err("Select a model".into()),
            }
        }
        if toggle.is_some() && toggle_value.is_none() {
            return Err("Unsupported property".into());
        }
        self.model = m;
        self.selection = next.first().copied();
        self.history.extra = next.into_iter().skip(1).collect();
        if let Some(id) = self.selection.filter(|&id| id != first) {
            if let Some(parent) = self.model.parent(id) {
                self.show_new(id, parent);
            }
        }
        self.session.dirty = true;
        Ok(())
    }
    fn insert_mirror(&mut self) -> Result<()> {
        self.insert(C::Part)?;
        let id = self.selection.ok_or("Mirror missing")?;
        for (key, value) in [
            ("Size", Value::Vector3([8., 5., 0.2])),
            ("Anchored", Value::Bool(true)),
            ("Color", Value::Color3([0.26, 0.32, 0.4])),
            ("Reflectance", Value::Number(0.96)),
            ("ReflectionRoughness", Value::Number(0.04)),
        ] {
            self.model.set_property(id, key, value)?;
        }
        self.viewport.camera.place(&mut self.model, id, None)?;
        Ok(())
    }
    fn insert_drivable_seat(&mut self) -> Result<()> {
        self.insert(C::VehicleSeat)?;
        let id = self.selection.ok_or("Vehicle seat missing")?;
        for (key, value) in [
            ("Anchored", Value::Bool(false)),
            ("Size", Value::Vector3([4., 1., 6.])),
            ("Color", Value::Color3([0.08, 0.53, 0.78])),
            ("Torque", Value::Number(12.)),
            ("TurnSpeed", Value::Number(2.)),
            ("MaxSpeed", Value::Number(40.)),
        ] {
            self.model.set_property(id, key, value)?;
        }
        self.viewport.camera.place(&mut self.model, id, None)?;
        Ok(())
    }
    fn ribbon(&mut self, ui: &mut Ui, d: &mut DockState<Panel>) {
        ui.spacing_mut().item_spacing.x = 3.;
        let tab = self.bar.tab;
        if tab == "Home" {
            for tool in ["Select", "Move", "Scale", "Rotate", "Transform"] {
                if ribbon_button(ui, tool, self.bar.tool == tool) {
                    self.bar.tool = tool
                }
            }
            kit::vline(ui, 34.);
            choose(ui, "space", &mut self.bar.space, &["Local", "World"]);
            ui.vertical(|ui| {
                for (i, suffix) in [" studs", "°"].iter().enumerate() {
                    ui.horizontal(|ui| {
                        kit::switch(ui, &mut self.bar.snap[i]);
                        ui.add(icon(ui, if i == 0 { "Move" } else { "Rotate" }, 13.));
                        ui.add(
                            egui::DragValue::new(&mut self.bar.steps[i])
                                .range(0.01..=1000.)
                                .speed(0.1)
                                .fixed_decimals(1)
                                .suffix(*suffix),
                        );
                    });
                }
            });
            kit::vline(ui, 34.);
        }
        if matches!(tab, "Home" | "Model") {
            if ribbon_button(ui, "Water", false) {
                let r = self.insert(C::Water);
                self.result(r)
            }
            if ribbon_button(ui, "Part", false) {
                let r = self.insert(C::Part);
                self.result(r)
            }
            egui::menu::menu_custom_button(
                ui,
                egui::Button::image(kit::image("chevron-down", 13., theme::pal().muted)),
                |ui| {
                    if ui
                        .button(tr("Mirror"))
                        .on_hover_text(tr("Insert a polished, anchored panel"))
                        .clicked()
                    {
                        let result = self.insert_mirror();
                        self.result(result);
                        ui.close_menu();
                    }
                    ui.separator();
                    for (shape, index) in [
                        ("Block", 0),
                        ("Sphere", 1),
                        ("Wedge", 3),
                        ("Cylinder", 2),
                        ("Corner", 4),
                    ] {
                        if ui.button(shape).clicked() {
                            let r = self.insert(C::Part).and_then(|()| {
                                self.model.set_property(
                                    self.selection.ok_or("No part")?,
                                    "Shape",
                                    Value::Enum(index),
                                )?;
                                if matches!(index, 1 | 2) {
                                    let id = self.selection.ok_or("No part")?;
                                    self.model
                                        .set_property(id, "Size", Value::Vector3([2.; 3]))?;
                                    self.viewport.camera.place(&mut self.model, id, None)?;
                                }
                                Ok(())
                            });
                            self.result(r);
                            ui.close_menu()
                        }
                    }
                },
            );
        }
        if tab == "Model" {
            ui.menu_button("Gameplay", |ui| {
                if ui
                    .button("Drivable seat")
                    .on_hover_text("Dynamic VehicleSeat · WASD to steer, Space to exit")
                    .clicked()
                {
                    let r = self.insert_drivable_seat();
                    self.result(r);
                    ui.close_menu();
                }
                ui.separator();
                kit::caption(ui, "Effects on selection");
                for c in [
                    C::ParticleEmitter,
                    C::Fire,
                    C::Smoke,
                    C::Sparkles,
                    C::Highlight,
                    C::ForceField,
                ] {
                    let target = self
                        .selection
                        .filter(|&id| self.model.class(id).is_some_and(|p| p.accepts_child(c)));
                    if ui
                        .add_enabled(target.is_some(), egui::Button::new(c.name()))
                        .on_disabled_hover_text("Select a compatible part, model or attachment")
                        .clicked()
                    {
                        if let Some(id) = target {
                            let r = self.add(id, c);
                            self.result(r);
                        }
                        ui.close_menu();
                    }
                }
            });
            ui.menu_button(tr("Terrain brush"), |ui| {
                ui.add(egui::Slider::new(&mut self.bar.radius, 4.0..=48.0).text(tr("Radius")));
                let names = purna_core::MATERIALS;
                egui::ComboBox::from_id_salt("terrain_mat")
                    .selected_text(names[self.bar.terrain_material])
                    .show_ui(ui, |ui| {
                        for (i, name) in names.iter().enumerate() {
                            ui.selectable_value(&mut self.bar.terrain_material, i, *name);
                        }
                    });
                for mode in ["Sculpt", "Carve", "Paint terrain", "Select"] {
                    if ui
                        .selectable_label(self.bar.tool == mode, tr(mode))
                        .clicked()
                    {
                        self.bar.tool = mode;
                        ui.close_menu();
                    }
                }
            });
            for (label, clear) in [("Terrain Block", false), ("Clear Terrain", true)] {
                if ribbon_button(ui, label, false) {
                    let r = self.edit_terrain(clear);
                    self.result(r)
                }
            }
        }
        let classes: &[C] = match tab {
            "Model" => &[C::Model, C::Folder],
            "Home" => &[C::ScreenGui, C::Script],
            "UI" => &[
                C::ScreenGui,
                C::Frame,
                C::TextLabel,
                C::TextButton,
                C::TextBox,
                C::ImageLabel,
                C::ImageButton,
                C::ScrollingFrame,
                C::UIListLayout,
                C::UIGridLayout,
                C::UICorner,
                C::UIStroke,
                C::UIPadding,
                C::UIGradient,
                C::BillboardGui,
                C::SurfaceGui,
            ],
            "Script" => &[C::Script, C::LocalScript, C::ModuleScript],
            _ => &[],
        };
        if tab == "UI" {
            ui.menu_button("Constraints", |ui| {
                for c in [
                    C::UISizeConstraint,
                    C::UITextSizeConstraint,
                    C::UIAspectRatioConstraint,
                    C::UIScale,
                ] {
                    if ui.button(c.name()).clicked() {
                        let r = self.insert(c);
                        self.result(r);
                        ui.close_menu();
                    }
                }
            });
        }
        for &c in classes {
            if self.bar.canvas
                && self.play.is_none()
                && matches!(c, C::BillboardGui | C::SurfaceGui)
            {
                continue;
            }
            if ribbon_button(
                ui,
                if c == C::ScreenGui && tab == "Home" {
                    "GUI"
                } else {
                    c.name()
                },
                false,
            ) {
                let r = self.insert(c);
                self.result(r)
            }
        }
        if tab == "Script" && self.play.is_none() && ribbon_button(ui, "Purna Script", false) {
            let result = self.add_purna_script();
            self.result(result);
        }
        if tab == "Script" && ribbon_button(ui, "C++ Script", false) {
            let parent = self.model.service(C::ServerScriptService);
            let r = self.add_cpp_script(parent);
            self.result(r)
        }
        if tab == "Avatar" {
            ui.menu_button("Rig settings", |ui| {
                let id = self.model.service(C::StarterPlayer);
                for key in ["WalkSpeed", "JumpPower"] {
                    if let Some(Value::Number(mut n)) = self.model.property(id, key).cloned() {
                        if ui
                            .add(
                                egui::DragValue::new(&mut n)
                                    .prefix(format!("{key}  "))
                                    .range(0.0..=500.),
                            )
                            .changed()
                        {
                            match self.model.set_property(id, key, Value::Number(n)) {
                                Ok(()) => self.session.dirty = true,
                                Err(e) => self.panes.error(e.to_string()),
                            }
                        }
                    }
                }
            });
            for label in ["Avatar", "Animate"] {
                if ribbon_button(ui, label, false) {
                    self.open_starter(label)
                }
            }
        }
        if matches!(tab, "Home" | "Model") {
            kit::vline(ui, 34.);
            for name in ["Group", "Ungroup", "Duplicate", "Lock", "Anchor"] {
                let key = match name {
                    "Lock" => "Locked",
                    "Anchor" => "Anchored",
                    _ if tab == "Home" => continue,
                    _ => "",
                };
                let value = self.selection.and_then(|id| self.model.property(id, key));
                let enabled = if key.is_empty() {
                    self.selection.is_some()
                } else {
                    value.is_some()
                };
                if ui
                    .add_enabled_ui(enabled, |ui| {
                        ribbon_button(ui, name, value == Some(&Value::Bool(true)))
                    })
                    .inner
                {
                    let r = self.model_action(name);
                    self.result(r)
                }
            }
            kit::vline(ui, 34.);
        }
        for p in [
            Panel::Explorer,
            Panel::Properties,
            Panel::Assets,
            Panel::Assistant,
            Panel::Output,
        ] {
            if ((tab == "Home" && p != Panel::Output) || (tab == "Script" && p == Panel::Output))
                && ribbon_button(ui, p.title(), d.find_tab(&p).is_some())
            {
                toggle(d, p)
            }
        }
        if tab == "Script" && ribbon_button(ui, "Command Bar", self.bar.command) {
            self.bar.command = !self.bar.command;
            if self.bar.command && d.find_tab(&Panel::Output).is_none() {
                toggle(d, Panel::Output)
            }
        }
    }
    pub(super) fn menu(&mut self, ctx: &egui::Context, d: &mut DockState<Panel>) {
        let mut save = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S));
        if ctx.input_mut(|i| {
            i.consume_key(egui::Modifiers::CTRL | egui::Modifiers::SHIFT, egui::Key::P)
        }) {
            self.bar.focus = true;
            if d.find_tab(&Panel::Properties).is_none() {
                toggle(d, Panel::Properties)
            }
            if let Some(pos) = d.find_tab(&Panel::Properties) {
                d.set_active_tab(pos)
            }
        }
        let p = theme::pal();
        egui::TopBottomPanel::top("menu")
            .frame(
                egui::Frame::new()
                    .fill(p.canvas)
                    .inner_margin(egui::Margin {
                        left: 8,
                        right: 8,
                        top: 3,
                        bottom: 0,
                    }),
            )
            .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            egui::menu::bar(ui, |ui| {
                ui.add(icon(ui, "Purna", 20.));
                ui.add_space(4.);
                ui.menu_button(tr("File"), |ui| {
                    ui.menu_button(tr("New"), |ui| {
                        for (i,name) in purna_core::templates::STARTERS.iter().enumerate(){
                            if ui.button(*name).clicked(){let r=self.request(Pending::Starter(i));self.result(r);ui.close_menu();}
                        }
                        ui.separator();
                        for (i, (name, _)) in purna_core::templates::ALL.iter().enumerate() {
                            if ui.button(tr(name)).clicked() {
                                let r = self.request(Pending::Template(i));
                                self.result(r);
                                ui.close_menu();
                            }
                        }
                    });
                    for (name, save_as) in [("Open…", false), ("Save As…", true)] {
                        if ui.button(tr(name)).clicked() {
                            self.session.target = self.filename().to_string();
                            self.session.choose = Some(save_as);
                            ui.close_menu();
                        }
                    }
                    ui.menu_button(tr("Project Settings"), |ui| {
                        ui.label(tr("Physics rate"));
                        ui.add_enabled_ui(self.play.is_none() && self.compiling.is_none(), |ui|{
                            for hz in [60u16,120,240] {
                                if ui.selectable_label(self.model.physics_hz()==hz,format!("{hz} Hz")).clicked(){
                                    let ws=self.model.service(C::Workspace);
                                    let result=self.model.set_property(ws,"PhysicsHz",Value::Number(f64::from(hz))).map_err(Into::into);
                                    self.result(result);
                                    ui.close_menu();
                                }
                            }
                        });
                    });
                    ui.menu_button(tr("Recover project"),|ui|self.recovery_menu(ui));
                    if ui.button(tr("Save   Ctrl+S")).clicked() {
                        save = true;
                        ui.close_menu();
                    }
                    if ui.add_enabled(self.exporting.is_none(),egui::Button::new(tr("Export folder"))).on_hover_text("Create a separate build with referenced media from the project folder").clicked(){
                        let r=self.build_game(true);self.result(r);ui.close_menu();
                    }
                    if ui.add_enabled(self.exporting.is_none(),egui::Button::new("Export Game")).on_hover_text("Build a standalone game next to the saved project").clicked(){
                        let r=self.export_game();self.result(r);ui.close_menu();
                    }
                    ui.menu_button(tr("Examples"), |ui| {
                        for (i, name) in purna_core::games::NAMES.iter().enumerate() {
                            if ui.button(*name).clicked() {
                                let r = self.request(Pending::Example(i));
                                self.result(r);
                                ui.close_menu();
                            }
                        }
                    });
                    if ui.button(tr("Exit")).clicked() {
                        let r = self.request(Pending::Close);
                        self.result(r);
                        ui.close_menu()
                    }
                });
                for menu in ["Edit", "View", "Model", "Test", "Window", "Platforms"] {
                    ui.menu_button(tr(menu), |ui| match menu {
"Platforms"=>{
 ui.strong(tr("Game export"));
 for (label,player) in [("Windows x64","purna-windows.exe"),("Linux x64","purna-linux"),("macOS · Apple Silicon","purna-macos")] {
 if ui.add_enabled(self.exporting.is_none(),egui::Button::new(label)).clicked() {
 let result=self.build_target(true,Some(player)); self.result(result);ui.close_menu();
 }
 }
 ui.separator();
 ui.strong(tr("Device preview"));
 ui.checkbox(&mut self.designer.touch,tr("Touch controls in Play"));
 for (i,(label,_)) in ui_designer::SCREENS.iter().enumerate(){
 if ui.selectable_value(&mut self.designer.screen,i,*label).clicked(){ui.close_menu();}
 }
}
                        "View" => {
                            i18n::menu(ui);
                            theme::menu(ui);
                            ui.checkbox(&mut self.bar.grid, tr("Grid"));
                            ui.checkbox(&mut self.bar.command, tr("Command Bar"));
                            ui.checkbox(&mut self.viewport.stats, "FPS / GPU");
 if self.viewport.stats{ui.checkbox(&mut self.viewport.profile,tr("Frame history"));}
                            ui.separator();
                            kit::caption(ui,tr("Rendering"));
if ui.button(tr("Run Benchmark")).clicked(){match std::env::current_exe().and_then(|path| std::process::Command::new(path).arg("--bench").spawn()){Ok(_)=>self.panes.info("Benchmark launched in separate process • bench-result.txt / JSON"), Err(e)=>self.panes.error(e.to_string())} ui.close_menu();}
                            ui.checkbox(&mut self.viewport.ocean_preview,tr("Detailed water in Edit"));
 ui.checkbox(&mut self.viewport.x4, "MSAA 4×");
                            ui.checkbox(&mut self.viewport.bloom, "Bloom");
                            ui.checkbox(&mut self.viewport.grade, "Color grading");
                            ui.checkbox(&mut self.viewport.no_shadows, tr("Disable shadows"));
                        }
                        "Window" => {
                            for p in [
                                Panel::Explorer,
                                Panel::Properties,
                                Panel::Output,
                                Panel::Assets,
            Panel::Assistant,
                            ] {
                                if ui
                                    .selectable_label(d.find_tab(&p).is_some(), tr(p.title()))
                                    .clicked()
                                {
                                    toggle(d, p);
                                    ui.close_menu()
                                }
                            }
                            if ui.button(tr("Reset layout")).clicked() {
                                *d = layout();
                                ui.close_menu()
                            }
                        }
                        "Test" => {
                            for mode in ["Test", "Run", "Play Here"] {
                                if ui
                                    .add_enabled(self.play.is_none()&&self.compiling.is_none(), egui::Button::new(tr(mode)))
                                    .clicked()
                                {
                                    self.bar.mode = mode;
                                    let result = self.control("Play");
                                    self.result(result);
                                    ui.close_menu();
                                }
                            }
                        }
                        _ => {
                            for action in if menu == "Model" {
                                ["Group", "Ungroup"]
                            } else {
                                ["Duplicate", "Delete"]
                            } {
                                if ui
                                    .add_enabled(
                                        self.selection.is_some(),
                                        egui::Button::new(tr(action)),
                                    )
                                    .clicked()
                                {
                                    let r = self.model_action(action);
                                    self.result(r);
                                    ui.close_menu()
                                }
                            }
                        }
                    });
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if cfg!(windows) { self.caption_buttons(ui); }
                    let light = theme::is_light();
                    if kit::icon_btn(ui, if light { "moon" } else { "sun" }, 30., 17., false)
                        .on_hover_text(tr("Appearance"))
                        .clicked()
                    {
                        theme::set_light(ui.ctx(), !light);
                    }
                    ui.add_space(4.);
                    let filename=self.filename();
                    let short=std::path::Path::new(filename).file_name().and_then(|s|s.to_str()).unwrap_or(filename);
                    if self.session.dirty{dot(ui);}
                    let title=ui.add(egui::Label::new(egui::RichText::new(short).font(theme::font_m(12.)).color(p.muted)).truncate().sense(egui::Sense::click_and_drag())).on_hover_text(filename);
                    if cfg!(windows) {
                        let gap=ui.allocate_response(egui::vec2(ui.available_width(),28.),egui::Sense::click_and_drag());
                        if gap.double_clicked() || title.double_clicked() {self.caption=Some(caption::Command::Maximize);}
                        else if gap.drag_started() || title.drag_started(){self.caption=Some(caption::Command::Move);}
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.;
                egui::Frame::new()
                    .fill(p.surface)
                    .corner_radius(kit::cr(18.))
                    .inner_margin(egui::Margin::symmetric(4, 1))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.;
                            ui.add_enabled_ui(self.compiling.is_none() && self.play.is_none(), |ui| {
                                choose(ui, "play", &mut self.bar.mode, &["Test", "Run", "Play Here"]);
                            });
                            if self.play.is_some() && ui.button("F11").on_hover_text(tr("Fullscreen · Esc to return")).clicked(){
 self.full_play=true;
 }
                            for label in ["Play", "Pause", "Stop"] {
                                let enabled = match label {
                                    "Play" => self.compiling.is_none() && self.play.as_ref().is_none_or(|state|state.sim.paused()),
                                    "Pause" => self.play.is_some(),
                                    _ => self.play.is_some() || self.compiling.is_some(),
                                };
                                let clicked = ui
                                    .add_enabled_ui(enabled, |ui| match label {
                                        "Play" => kit::ink_disc(ui, "play", 28.),
                                        "Pause" => kit::icon_btn(ui, "pause", 28., 15., false),
                                        _ => kit::icon_btn_c(
                                            ui,
                                            "square",
                                            28.,
                                            14.,
                                            false,
                                            enabled.then_some(p.red),
                                        ),
                                    })
                                    .inner
                                    .on_hover_text(tr(label))
                                    .clicked();
                                if clicked {
                                    let result = self.control(label);
                                    self.result(result);
                                    if label == "Play" {
                                        if let Some(tab) = d.find_tab(&Panel::Scene) {
                                            d.set_active_tab(tab);
                                        }
                                    }
                                }
                            }
                        });
                    });
                if self.play.is_none() && ui.push_id("scene-dimension",|ui| kit::segmented(ui,&mut self.bar.canvas,&[(true,"2D"),(false,"3D")])).inner{
                    self.bar.tab=if self.bar.canvas{"UI"}else{"Home"};
                    if let Some(tab)=d.find_tab(&Panel::Scene){ d.set_active_tab(tab); }
                }
                let names = ["Home", "Model", "Avatar", "UI", "Script"];
                let labels: Vec<&str> = names.iter().map(|n| tr(n)).collect();
                let total = kit::segmented_width(ui, &labels);
                let gap = ui.max_rect().center().x - total / 2. - ui.cursor().left();
                if let Some(space)=tab_gap(ui.available_width(),total,gap){
                    ui.add_space(space);
                    let options:Vec<_>=names.into_iter().zip(labels).collect();
                    kit::segmented(ui,&mut self.bar.tab,&options);
                }else{
                    choose(ui,"ribbon-section",&mut self.bar.tab,&names);
                }
                if matches!(self.bar.tab,"Model"|"Avatar"|"Home"){ self.bar.canvas=false; }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::menu::menu_custom_button(
                        ui,
                        egui::Button::image(kit::image("layout-panel-left", 16., p.muted)),
                        |ui| {
                            for panel in [
                                Panel::Explorer,
                                Panel::Properties,
                                Panel::Assets,
                                Panel::Assistant,
                                Panel::Output,
                            ] {
                                if ui
                                    .selectable_label(
                                        d.find_tab(&panel).is_some(),
                                        tr(panel.title()),
                                    )
                                    .clicked()
                                {
                                    toggle(d, panel);
                                    ui.close_menu()
                                }
                            }
                        },
                    )
                    .response
                    .on_hover_text(tr("Window"));
                });
            });
            ui.add_space(1.);
            egui::Frame::new()
                .fill(egui::Color32::TRANSPARENT)
                .corner_radius(kit::cr(theme::R_PANEL as f32))
                .inner_margin(egui::Margin::symmetric(2, 2))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::horizontal().id_salt(("tools",self.bar.tab))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.set_height(44.);
                                self.ribbon(ui, d)
                            });
                        });
                });
            ui.add_space(2.);
        });
        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(p.canvas)
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 16,
                        top: 3,
                        bottom: 2,
                    }),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.;
                    let note = |ui: &mut Ui, text: String| {
                        ui.label(
                            egui::RichText::new(text)
                                .font(theme::font(12.))
                                .color(p.muted),
                        );
                    };
                    ui.label(
                        egui::RichText::new(tr(self.bar.tool))
                            .font(theme::font_m(12.))
                            .color(p.fg),
                    );
                    dot(ui);
                    note(
                        ui,
                        format!(
                            "{} selected",
                            usize::from(self.selection.is_some()) + self.history.extra.len()
                        ),
                    );
                    dot(ui);
                    self.viewport.refresh_counts(&self.model);
                    note(ui, format!("{} parts", self.viewport.parts));
                    dot(ui);
                    let [x, y, z] = self.viewport.camera.eye.to_array();
                    note(ui, format!("Camera {x:.1}, {y:.1}, {z:.1}"));
                    dot(ui);
                    let mut snap = Vec::new();
                    if self.bar.snap[0] {
                        snap.push(format!("{} studs", self.bar.steps[0]))
                    }
                    if self.bar.snap[1] {
                        snap.push(format!("{}°", self.bar.steps[1]))
                    }
                    note(
                        ui,
                        if snap.is_empty() {
                            "Snap Off".into()
                        } else {
                            format!("Snap {}", snap.join(" / "))
                        },
                    );
                    dot(ui);
                    note(ui, tr(self.bar.space).to_owned());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let running = self.play.is_some();
                        ui.label(
                            egui::RichText::new(tr(if running { "Running" } else { "Editing" }))
                                .font(theme::font_m(12.))
                                .color(if running { p.ok } else { p.muted }),
                        );
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(10., 10.), egui::Sense::hover());
                        if running {
                            // Soft breathing halo while Play is active.
                            let t = ui.input(|i| i.time) as f32;
                            let pulse = (t * 2.4).sin() * 0.5 + 0.5;
                            ui.painter().circle_filled(
                                rect.center(),
                                3.5 + 1.5 * pulse,
                                theme::Pal::alpha(p.ok, (70. * (1. - pulse)) as u8),
                            );
                            ui.ctx()
                                .request_repaint_after(std::time::Duration::from_millis(33));
                        }
                        ui.painter().circle_filled(
                            rect.center(),
                            3.5,
                            if running { p.ok } else { p.muted },
                        );
                    });
                });
            });
        if save {
            match self.save() {
                Ok(()) => self.panes.info(&format!("Saved {}", self.filename())),
                Err(e) => self.panes.error(e.to_string()),
            }
        }
    }
}
/// Tiny separator dot between status-bar items.
fn dot(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(4., 12.), egui::Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), 1.5, theme::pal().line);
}
impl viewport::Viewport {
    fn refresh_counts(&mut self, model: &DataModel) {
        if self.tree == model.tree_revision() {
            return;
        }
        let ws = model.service(C::Workspace);
        let children = model.children(ws);
        if model.only_part_appends_since(self.tree) && children.len() >= self.workspace_children {
            self.parts += children.len() - self.workspace_children;
        } else {
            self.parts = 0;
            self.markers.clear();
            let mut stack = vec![ws];
            while let Some(id) = stack.pop() {
                stack.extend_from_slice(model.children(id));
                let class = model.class(id);
                self.parts += usize::from(class.is_some_and(|c| c.is_base_part()));
                if matches!(
                    class,
                    Some(C::Camera | C::SpawnLocation | C::SpotLight | C::PointLight)
                ) {
                    self.markers.push(id);
                }
            }
        }
        self.workspace_children = children.len();
        self.tree = model.tree_revision();
    }
}

#[test]
fn appended_parts_do_not_lose_nested_markers() -> Result<()> {
    let mut m = DataModel::new();
    let ws = m.service(C::Workspace);
    let group = m.create(C::Model, ws)?;
    let part = m.create(C::Part, group)?;
    let light = m.create(C::PointLight, part)?;
    let mut view = viewport::Viewport::default();
    view.refresh_counts(&m);
    let initial = view.parts;
    for _ in 0..1000 {
        m.create(C::Part, ws)?;
    }
    view.refresh_counts(&m);
    assert_eq!(view.parts, initial + 1000);
    assert!(view.markers.contains(&light));
    m.destroy(group)?;
    view.refresh_counts(&m);
    assert_eq!(view.parts, initial + 999);
    assert!(!view.markers.contains(&light));
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn group_duplicate_and_lock_preserve_model() -> Result<()> {
        let mut e = Editor::default();
        e.insert(C::Part)?;
        let part = e.selection.ok_or("part")?;
        e.model_action("Group")?;
        let group = e.selection.ok_or("model")?;
        assert_eq!(e.model.parent(part), Some(group));
        e.model_action("Ungroup")?;
        assert_eq!(e.selection, Some(part));
        e.model_action("Duplicate")?;
        let copy = e.selection.ok_or("copy")?;
        assert_eq!(e.model.name(copy), Some("Part2"));
        e.model_action("Lock")?;
        assert!(e.model_action("Delete").is_err());
        assert!(e.model.locked(copy));
        e.model_action("Lock")?;
        e.model_action("Delete")?;
        assert_eq!(e.model.class(copy), None);
        assert_eq!(e.model.class(part), Some(C::Part));
        Ok(())
    }
}

#[test]
fn driving_preset_is_dynamic_and_persistent() -> Result<()> {
    let mut e = Editor::default();
    e.insert_drivable_seat()?;
    let d = DataModel::from_purna(&e.model.to_purna()?)?;
    let id = d
        .child(d.service(C::Workspace), "VehicleSeat")
        .ok_or("seat")?;
    assert_eq!(d.property(id, "Anchored"), Some(&Value::Bool(false)));
    assert_eq!(d.property(id, "Size"), Some(&Value::Vector3([4., 1., 6.])));
    Ok(())
}

#[test]
fn narrow_ribbon_keeps_panel_menu_reachable() {
    assert_eq!(tab_gap(280., 330., 80.), None);
    assert_eq!(tab_gap(400., 330., 80.), Some(22.));
    assert_eq!(tab_gap(800., 330., 80.), Some(80.));
}

#[test]
fn mirror_preset_is_anchored_and_undoable() -> Result<()> {
    let mut e = Editor::default();
    e.model.begin_edit();
    e.insert_mirror()?;
    let id = e.selection.ok_or("missing mirror")?;
    assert_eq!(e.model.property(id, "Anchored"), Some(&Value::Bool(true)));
    assert_eq!(
        e.model.property(id, "Reflectance"),
        Some(&Value::Number(0.96))
    );
    e.model.end_edit().apply(&mut e.model);
    assert!(e.model.class(id).is_none());
    Ok(())
}
