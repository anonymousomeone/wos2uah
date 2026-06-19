use glam::Vec3;
use vulkano::buffer::BufferContents;
use vulkano::pipeline::graphics::vertex_input::Vertex;

// We use `#[repr(C)]` here to force rustc to use a defined layout for our data, as the default
// representation has *no guarantees*.
#[derive(BufferContents, Vertex, Clone, Copy)]
#[repr(C)]
pub struct Position {
    #[format(R32G32B32A32_SFLOAT)]
    pub position: [f32; 4],
}

impl From<Vec3> for Position {
    fn from(value: Vec3) -> Self {
        Position { position: [
            value.x,
            value.y,
            value.z,
            1.0
        ]}
    }
}

#[derive(BufferContents, Vertex, Clone, Copy)]
#[repr(C)]
pub struct Normal {
    #[format(R32G32B32A32_SFLOAT)]
    pub normal: [f32; 4],
}

#[derive(BufferContents, Vertex, Clone, Copy)]
#[repr(C)]
pub struct TexCoord {
    #[format(R32G32_SFLOAT)]
    pub texcoord: [f32; 2],
}

#[derive(BufferContents, Vertex, Clone, Copy)]
#[repr(C)]
pub struct Tangent {
    #[format(R32G32B32A32_SFLOAT)]
    pub tangent: [f32; 4],
}

#[derive(BufferContents, Clone, Copy)]
#[repr(C)]
pub struct GPULight {
    pub position: [f32; 4],
    pub color: [f32; 4],
    pub intensity: u16
}