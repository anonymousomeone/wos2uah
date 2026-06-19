#![allow(dead_code)]

// renderer constants
pub const SHADOWMAP_DIM: u32 = 2048;

/// user configurable graphics settings, such as anti aliasing, quality, bloom, etc
#[derive(Default)]
pub struct GraphicsSettings {
    /// anti-aliasing algorithm, default is `None`
    anti_aliasing: Option<AntiAliasing>
}

/// debug settings such as wireframe view
#[derive(Default)]
pub struct DebugSettings {

}

pub enum AntiAliasing {
    MSAA2X,
    MSAA4X,
    FXAA
}