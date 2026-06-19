pub mod voxel;
pub mod logistics;
pub mod parts;

pub const TICK_RATE: f64 = 20.0;
pub const TICK_DURATION: f64 = 1.0 / TICK_RATE;
pub const MAX_TIME: f64 = TICK_DURATION / 20.0; // the max time a script can run in a single tick
pub const MAX_MEMORY: usize = 1024 * 1024 * 16; // ^^