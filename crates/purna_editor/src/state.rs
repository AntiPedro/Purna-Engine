//! Editor-wide UI state (resources).

use egui_dock::{DockState, NodeIndex};
use purna_core::{DataModel, InstanceId};
use purna_engine::gui::egui;
use purna_engine::prelude::*;

/// Dockable editor panels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Viewport,
    Explorer,
    Properties,
    Output,
}

/// Transform tool selected in the ribbon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tool {
    Select,
    #[default]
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
        let [center, right] = tree.split_right(NodeIndex::root(), 0.78, vec![Tab::Explorer]);
        tree.split_below(center, 0.72, vec![Tab::Output]);
        tree.split_below(right, 0.55, vec![Tab::Properties]);
        Self(dock)
    }
}

/// The editable scene data model.
#[derive(Resource, Default)]
pub struct Scene(pub DataModel);

/// Non-layout UI state.
#[derive(Resource)]
pub struct UiState {
    pub ribbon: RibbonTab,
    pub tool: Tool,
    pub local_space: bool,
    pub move_snap: f32,
    pub rotate_snap: f32,
    pub explorer_filter: String,
    pub property_filter: String,
    pub output_filter: String,
    pub output: Vec<(LogLevel, String)>,
    /// Viewport rectangle in egui points, written by the Viewport tab.
    pub viewport_rect: egui::Rect,
    pub theme_applied: bool,
    pub selection: Option<InstanceId>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            ribbon: RibbonTab::default(),
            tool: Tool::default(),
            local_space: true,
            move_snap: 1.0,
            rotate_snap: 45.0,
            explorer_filter: String::new(),
            property_filter: String::new(),
            output_filter: String::new(),
            output: vec![(LogLevel::Info, "Purna Studio started".to_owned())],
            viewport_rect: egui::Rect::NOTHING,
            theme_applied: false,
            selection: None,
        }
    }
}
