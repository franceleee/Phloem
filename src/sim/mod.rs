//! The simulation core. Pure Rust, no Bevy: it can be stepped and tested without a window.
//!
//! One tick = one in-game day. All plants (the detailed player plant and the summarized rivals)
//! share the same climate, light field and soil grid, and follow the same economic rules.

pub mod acclim;
pub mod autopilot;
pub mod biome;
pub mod bloom;
pub mod custom;
pub mod gaea;
pub mod genes;
pub mod climate;
pub mod dna;
pub mod events;
pub mod explore;
pub mod flora;
pub mod fungus;
pub mod lifestyles;
pub mod light;
pub mod moniker;
pub mod offspring;
pub mod physiology;
pub mod plant;
pub mod preview;
pub mod rival;
pub mod seeds;
pub mod site;
pub mod species;
pub mod soil;
pub mod steer;
pub mod structure;
pub mod world;

pub use world::World;

/// Saving and loading Vec3 fields as [x, y, z] (keeps Bevy's own serde feature off).
pub mod v3 {
    use bevy::math::Vec3;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(v: &Vec3, s: S) -> Result<S::Ok, S::Error> {
        v.to_array().serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec3, D::Error> {
        Ok(Vec3::from_array(<[f32; 3]>::deserialize(d)?))
    }
}
