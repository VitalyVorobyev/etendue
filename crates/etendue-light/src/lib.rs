//! Light design (ADR 0015): what a cell's light lets a detector find, predicted from the light
//! field in milliseconds a view, and a search for a better light.
//!
//! - [`station`]: a scene, its baked captures and its photometric document as the predictor takes
//!   them ([`Station`]).
//! - [`solve`]: the light of a set-up, solved once and then read per point and per ray.
//! - [`view`]: one camera at one capture: levels, veil, blur, and the chance each marker is found.
//! - [`mod@score`]: the aggregate over every view, and where a cell leaves the validated range.
//! - [`search`]: other lights for the same cell, judged by the same predictor.
//!
//! The predictor came from calib-light, where it was fitted on etendue's own renders; the model
//! and its coefficients are unchanged (`docs/measurements/etendue_light.md`). It is for coded
//! ring grids: the chance that a marker is found was fitted on no other target.
//!
//! Points and directions are in the world frame, whose +Z is up. Nothing here reads a file.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod cell;
mod cover;
mod error;
mod glare;
mod light_map;
mod marker;
mod mesh;
pub mod score;
pub mod search;
pub mod solve;
mod source;
pub mod station;
mod validated;
pub mod view;
mod yield_model;

pub use cell::{Absorber, Cell, Disc, Enclosure, Light};
pub use error::{Error, Result};
pub use light_map::LightMap;
pub use mesh::{MeshPiece, mesh_pieces};
pub use score::{Score, predict, score};
pub use search::{Progress, Request, Suggestion, Suggestions, suggest};
pub use station::{Meshes, Station};
pub use validated::outside_validated;
