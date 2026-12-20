//! Purna Engine runtime layer.
//!
//! Everything the editor and runtime need from the underlying engine is re-exported here, so the
//! rest of the workspace imports from `purna_engine` and never names the upstream crates directly.
//! Upstream credit and licenses: see THIRD_PARTY_NOTICES.md.

pub use bevy::*;

/// Immediate-mode GUI integration (egui) used by the editor.
pub mod gui {
    pub use bevy_egui::*;
}
