//! What the studio's Detector panel starts from: the settings etendue detects a target with.

use etendue_cli::detect::{self, DefaultSettings};
use etendue_scene::TargetGeometry;

/// The settings etendue detects `target` with when none are given, and which of them its detector
/// takes. An error for a target nothing detects (a plain rectangle).
#[tauri::command]
pub fn default_detector(target: TargetGeometry) -> Result<DefaultSettings, String> {
    detect::default_settings(&target).map_err(|e| format!("{e:#}"))
}
