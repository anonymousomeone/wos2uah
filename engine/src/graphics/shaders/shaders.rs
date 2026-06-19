/// Compute shaders
pub mod cs {
    vulkano_shaders::shader! {
        ty: "compute",
        path: "./src/graphics/shaders/cs.comp",
    }
}
/// Fragment shaders
pub mod fs {
    vulkano_shaders::shader! {
        ty: "fragment",
        path: "./src/graphics/shaders/fs.frag",
    }
}
/// Vertex shaders
pub mod vs {
    vulkano_shaders::shader! {
        ty: "vertex",
        path: "./src/graphics/shaders/vs.vert",
    }
}

pub mod shadow_vs {
    vulkano_shaders::shader! {
        ty: "vertex",
        path: "./src/graphics/shaders/shadow.vert",
    }
}

// the default texture is id0, which is undefined texture
impl Default for fs::Material {
    fn default() -> Self {
        Self { albedo: [0.0, 0.0, 0.0, 1.0], metallic: 0.0, roughness: 0.0, ao: 0.0, albedo_texture_index: 0, normal_texture_index: 0, metallic_texture_index: 0, roughness_texture_index: 0, ao_texture_index: 0, sampler_index: 0, _pad0: 0, _pad1: 0, _pad2: 0, }
    }
}

impl Default for fs::PointLight {
    fn default() -> Self {
        Self { position: Default::default(), color: Default::default() }
    }
}