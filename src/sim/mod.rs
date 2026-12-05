//! The simulation core. Pure Rust, no Bevy: it can be stepped and tested without a window.
//!
//! One tick = one in-game day. All plants (the detailed player plant and the summarized rivals)
//! share the same climate, light field and soil grid, and follow the same economic rules.

pub mod autopilot;
pub mod climate;
pub mod dna;
pub mod events;
pub mod light;
pub mod physiology;
pub mod plant;
pub mod preview;
pub mod rival;
pub mod soil;
pub mod world;

pub use world::World;
