use glam::{Mat4, Quat, Vec4, Vec3};

pub mod renderer;
pub mod ui;
pub mod shaders;
pub mod model;
pub mod settings;

#[derive(Clone, Copy)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Transform {
    pub fn model_matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.position)
    }

    pub fn normal_matrix(&self) -> Mat4 {
        self.model_matrix().inverse().transpose()
    }
}

pub struct Light {
    pub color: Vec4,
    /// shadow wizard money gang
    /// 
    /// we love casting spells
    pub shadow_casting: bool
}

pub struct GlobalLight {
    pub position: Vec4,
    pub color: Vec4
}

impl Default for GlobalLight {
    fn default() -> Self {
        Self { position: Vec4::new(10.0, 10.0, -10.0, 1.0), color: Vec4::new(1.0, 1.0, 1.0, 1.0) }
    }
}

#[derive(Clone, Copy, Debug)]
/// you may edit the id as you please, however you and you alone must bear the consequences of your actions.
pub struct MeshId {
    pub id: u32, 
}

impl MeshId {
    pub fn new(id: u32) -> MeshId {
        return MeshId { id };
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MaterialId {
    pub id: u32,
}

impl MaterialId {
    pub fn new(id: u32) -> MaterialId {
        return MaterialId { id };
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TextureId {
    pub id: u32,
}

impl TextureId {
    pub fn new(id: u32) -> TextureId {
        return TextureId { id };
    }
}