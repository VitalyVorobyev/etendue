//! The etendue pipeline behind the `etendue` CLI, as a library so the studio's
//! Tauri shell runs the same code: load a scene, write its ground truth,
//! render it with Blender, detect the board, build scenarios from tool
//! poses, and export a scenario's motion. Long steps report through a [`progress::Control`] and can be
//! cancelled.
//!
//! Nothing in the workspace depends on this crate (`cargo xtask
//! check-layering`); it sits on top of the library crates.

pub mod calibrate;
pub mod detect;
pub mod export;
pub mod gt;
pub mod library;
pub mod light;
pub mod load;
pub mod occluders;
pub mod poses;
pub mod prints;
pub mod procedure;
pub mod progress;
pub mod project;
pub mod real;
pub mod render;
pub mod station_import;

pub use load::{Loaded, bake_file, load, read_json};
