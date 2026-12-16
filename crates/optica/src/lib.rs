//! Rotationally symmetric, sequential camera optics. Internal lengths in mm.
mod optics;
pub use optics::*;
mod analysis;
pub use analysis::*;
mod design;
pub use design::*;
pub mod scene;
pub mod studio;
