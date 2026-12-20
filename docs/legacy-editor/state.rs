//! Editor-wide UI state (resources).

use bevy::prelude::*;
use bevy_egui::egui;
use egui_dock::{DockState, NodeIndex};
use purna_core::{DataModel, InstanceId};

/// Dockable editor panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Tab {
    Viewport,
    #[serde(skip)]
    Document(InstanceId),
    Explorer,
    Properties,
    Assets,
    Output,
}

/// Transform tool selected in the ribbon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Move,
    Scale,
    Rotate,
    Transform,
}

impl Tool {
    /// Human readable name.
    pub fn label(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Move => "Move",
            Tool::Scale => "Scale",
            Tool::Rotate => "Rotate",
            Tool::Transform => "Transform",
        }
    }
}

/// Top-level ribbon tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RibbonTab {
    #[default]
    Home,
    Model,
    Avatar,
    Ui,
    Script,
}

impl RibbonTab {
    /// All tabs in display order.
    pub const ALL: [RibbonTab; 5] = [
        RibbonTab::Home,
        RibbonTab::Model,
        RibbonTab::Avatar,
        RibbonTab::Ui,
        RibbonTab::Script,
    ];

    /// Human readable name.
    pub fn label(self) -> &'static str {
        match self {
            RibbonTab::Home => "Home",
            RibbonTab::Model => "Model",
            RibbonTab::Avatar => "Avatar",
            RibbonTab::Ui => "UI",
            RibbonTab::Script => "Script",
        }
    }
}

/// Severity of an Output line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(
    dead_code,
    reason = "Warn/Error are produced once scripting and Output capture land (Stage 6)"
)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

/// The dock layout (kept separate so the tab viewer can borrow [`UiState`]).
#[derive(Resource)]
pub struct Dock(pub DockState<Tab>);

impl Default for Dock {
    fn default() -> Self {
        let mut dock = DockState::new(vec![Tab::Viewport]);
        let tree = dock.main_surface_mut();
        let [center, right] = tree.split_right(NodeIndex::root(), 0.80, vec![Tab::Explorer]);
        tree.split_below(center, 0.72, vec![Tab::Output]);
        tree.split_below(right, 0.55, vec![Tab::Properties]);
        Self(dock)
    }
}

impl Dock {
    pub(crate) fn layout_file() -> std::io::Result<std::path::PathBuf> {
        let home = std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("HOME"))
            .ok_or_else(|| std::io::Error::other("Missing user directory"))?;
        Ok(std::path::PathBuf::from(home)
            .join(".purna")
            .join("layout.ron"))
    }

    pub fn save_layout(&self, light: bool) -> std::io::Result<()> {
        let path = Self::layout_file()?;
        let layout = self.0.filter_tabs(|t| !matches!(t, Tab::Document(_)));
        let data = ron::ser::to_string(&(&layout, light)).map_err(std::io::Error::other)?;
        std::fs::create_dir_all(path.parent().expect("layout directory"))?;
        std::fs::write(path, data)
    }

    pub fn load_layout(&mut self) -> std::io::Result<bool> {
        let data = std::fs::read_to_string(Self::layout_file()?)?;
        let (dock, light): (DockState<Tab>, bool) =
            ron::de::from_str(&data).map_err(std::io::Error::other)?;
        if dock.find_tab(&Tab::Viewport).is_none() {
            return Err(std::io::Error::other("Layout has no viewport"));
        }
        self.0 = dock;
        Ok(light)
    }

    pub fn visible(&self, tab: Tab) -> bool {
        self.0.find_tab(&tab).is_some()
    }

    /// Reopen closed panels without resetting unrelated splits or floating windows.
    pub fn toggle(&mut self, tab: Tab) {
        if tab == Tab::Viewport {
            return;
        }
        if let Some(path) = self.0.find_tab(&tab) {
            self.0.remove_tab(path);
            return;
        }
        let tree = self.0.main_surface_mut();
        if let Some((node, _)) = tree
            .find_tab(&Tab::Explorer)
            .filter(|_| tab == Tab::Properties)
        {
            tree.split_below(node, 0.55, vec![tab]);
        } else if let Some((node, _)) = tree
            .find_tab(&Tab::Properties)
            .filter(|_| tab == Tab::Explorer)
        {
            tree.split_above(node, 0.45, vec![tab]);
        } else if let Some((node, _)) = tree.find_tab(&Tab::Viewport) {
            if tab == Tab::Assets {
                tree.split_left(node, 0.8, vec![tab]);
            } else if tab == Tab::Output {
                tree.split_below(node, 0.72, vec![tab]);
            } else {
                tree.split_right(node, 0.80, vec![tab]);
            }
        } else {
            self.0.push_to_focused_leaf(tab);
        }
    }
}

#[test]
fn panels_can_be_closed_and_restored() {
    let mut dock = Dock::default();
    let panels = [Tab::Explorer, Tab::Output, Tab::Properties];
    for panel in panels {
        dock.toggle(panel);
        assert!(!dock.visible(panel));
    }
    for panel in panels.into_iter().rev() {
        dock.toggle(panel);
        assert!(dock.visible(panel));
    }
    dock.toggle(Tab::Viewport);
    assert!(dock.visible(Tab::Viewport));
}

/// The editable scene data model.
#[derive(Resource, Default)]
pub struct Scene(pub DataModel);

/// Non-layout UI state.
#[derive(Resource)]
pub struct UiState {
    pub standalone: bool,
    pub show_stats: bool,
    pub wrap_output: bool,
    pub drag: Option<crate::viewport::Drag>,
    pub others: Vec<InstanceId>,
    pub multi_owner: Option<InstanceId>,
    pub session: crate::play::Session,
    pub reset_documents: bool,
    pub focus_properties: bool,
    pub focus_command: bool,
    pub focus_view: bool,
    pub code: Option<InstanceId>,
    pub command_line: String,

    pub actions: crate::actions::Actions,
    pub gpu: String,
    pub import_path: String,
    pub parts: usize,
    pub triangles: usize,
    pub ribbon: RibbonTab,
    pub tool: Tool,
    pub local_space: bool,
    pub snap_move: bool,
    pub snap_rotate: bool,
    pub move_snap: f32,
    pub rotate_snap: f32,
    pub explorer_filter: String,
    pub property_filter: String,
    pub attribute_key: String,
    pub attribute_type: usize,
    pub tag_key: String,
    pub output_level: usize,
    pub output_context: usize,
    pub output_filter: String,
    pub output: Vec<(LogLevel, String)>,
    /// Viewport rectangle in egui points, written by the Viewport tab.
    pub viewport_rect: egui::Rect,
    pub light: bool,
    pub theme_applied: bool,
    pub selection: Option<InstanceId>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            standalone: false,
            show_stats: false,
            wrap_output: false,
            drag: None,
            others: vec![],
            multi_owner: None,
            session: default(),
            reset_documents: false,
            focus_properties: false,
            focus_command: false,
            focus_view: false,
            code: None,
            command_line: String::new(),
            actions: crate::actions::Actions::default(),
            gpu: String::new(),
            import_path: String::new(),
            parts: 0,
            triangles: 0,
            ribbon: RibbonTab::default(),
            tool: Tool::default(),
            local_space: true,
            snap_move: false,
            snap_rotate: false,
            move_snap: 1.0,
            rotate_snap: 45.0,
            explorer_filter: String::new(),
            property_filter: String::new(),
            attribute_key: String::new(),
            attribute_type: 0,
            tag_key: String::new(),
            output_level: 0,
            output_context: 0,
            output_filter: String::new(),
            output: vec![(LogLevel::Info, "Purna Studio started".to_owned())],
            viewport_rect: egui::Rect::NOTHING,
            light: false,
            theme_applied: false,
            selection: None,
        }
    }
}

#[test]
fn layout_round_trip_preserves_hidden_tabs() {
    let mut dock = Dock::default();
    dock.toggle(Tab::Properties);
    dock.toggle(Tab::Assets);
    let data = ron::ser::to_string(&(&dock.0, true)).unwrap();
    let (loaded, light): (DockState<Tab>, bool) = ron::de::from_str(&data).unwrap();
    assert!(light);
    assert!(loaded.find_tab(&Tab::Assets).is_some());
    assert!(loaded.find_tab(&Tab::Properties).is_none());
    assert!(loaded.find_tab(&Tab::Viewport).is_some());
}
