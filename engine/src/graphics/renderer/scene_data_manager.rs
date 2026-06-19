use std::sync::Arc;

use glam::Vec4;
use hecs::World;
use vulkano::buffer::allocator::{SubbufferAllocator, SubbufferAllocatorCreateInfo};
use vulkano::buffer::Buffer;
use vulkano::buffer::BufferCreateInfo;
use vulkano::buffer::BufferUsage;
use vulkano::buffer::Subbuffer;
use vulkano::command_buffer::allocator::StandardCommandBufferAllocator;
use vulkano::command_buffer::AutoCommandBufferBuilder;
use vulkano::command_buffer::CommandBufferUsage;
use vulkano::command_buffer::CopyBufferInfo;
use vulkano::command_buffer::CopyBufferToImageInfo;
use vulkano::command_buffer::PrimaryAutoCommandBuffer;
use vulkano::device::Device;
use vulkano::device::Queue;
use vulkano::format::Format;
use vulkano::image::sampler::Filter;
use vulkano::image::sampler::Sampler;
use vulkano::image::sampler::SamplerAddressMode;
use vulkano::image::sampler::SamplerCreateInfo;
use vulkano::image::sampler::SamplerMipmapMode;
use vulkano::image::view::ImageView;
use vulkano::image::view::ImageViewCreateInfo;
use vulkano::image::Image;
use vulkano::image::ImageCreateInfo;
use vulkano::image::ImageUsage;
use vulkano::memory::allocator::AllocationCreateInfo;
use vulkano::memory::allocator::MemoryTypeFilter;
use vulkano::memory::allocator::StandardMemoryAllocator;
use vulkano::sync;
use vulkano::sync::GpuFuture;

use crate::graphics::model::Model;
use crate::graphics::renderer::bufaloc::SubbufferBufferAllocator;
use crate::graphics::shaders;
use crate::graphics::shaders::fs::Material;
use crate::graphics::Light;
use crate::graphics::MaterialId;
use crate::graphics::MeshId;
use crate::graphics::TextureId;
use crate::graphics::GlobalLight;
use crate::graphics::Transform;

use super::vertex::Position;
use super::vertex::Normal;
use super::vertex::Tangent;
use super::vertex::TexCoord;

pub const MAX_LIGHTS: usize = 256;
pub const MAX_TEXTURES: usize = 1024; // i do love magic numbers
pub const MAX_SAMPLERS: usize = 1024;

// todo taskboard for scene data manger:
// 1. make texture and sampler ids seperate (requires moderate architectural changes: allowing registration of samplers seperately)
// ^ i horribly made them seperate, you still need to register them though!!!! - gabriella
// 2. i forgor
// 3. add a on_init function that runs before the first frame of the renderer, where it uploads the undefined default textures
//        currently, this is handled in the game_init (bad)
// 4. improve texture and model loading (currently, they make a new command buffer every time)
// 4a. potentially allow multiple texture formats
// 5. fix the buffer allocators
// 6. textures need to be accessible from imgui (im currently allocating them twice which is incredibly stupid)


/// this struct is responsible for managing gpu data
/// 
/// i forgor what i was going to put here
/// 
/// oh yeah so texture id 0 is reserved for undefined textures, using purple/black squares
// MARK: SceneDataManager
pub struct SceneDataManager {
    pub vertex_buffers: Vec<Subbuffer<[Position]>>,
    pub normals_buffers: Vec<Subbuffer<[Normal]>>,
    pub index_buffers: Vec<Subbuffer<[u32]>>,
    pub uv_buffers: Vec<Subbuffer<[TexCoord]>>,
    pub tangent_buffers: Vec<Subbuffer<[Tangent]>>,

    pub materials: Vec<Material>,
    pub textures: Vec<Arc<ImageView>>,
    pub samplers: Vec<Arc<Sampler>>,

    pub future: Option<Box<dyn GpuFuture>>,

    pub sun_light: GlobalLight,
    pub ambient_light: Vec4,

    device: Arc<Device>,

    memory_allocator: Arc<StandardMemoryAllocator>,
    command_buffer_allocator: Arc<StandardCommandBufferAllocator>,
    mesh_buffer_allocator: Arc<SubbufferAllocator>, // TODO: upgrade to subbufferallocator // im done i think - gab // noob you need to set the arena size for maximum efficiency
    mesh_staging_buffer_allocator: Arc<SubbufferAllocator>,
    texture_buffer_allocator: Arc<SubbufferAllocator>,
    material_buffer_allocator: Arc<SubbufferAllocator>,

    queue: Arc<Queue>,
}

impl SceneDataManager {
    // MARK: New
    pub fn new(
        device: Arc<Device>,
        memory_allocator: Arc<StandardMemoryAllocator>,
        command_buffer_allocator: Arc<StandardCommandBufferAllocator>,
        queue: Arc<Queue>
    ) -> SceneDataManager {
        // NOOB YOU USED THE SAME SUBBUFFER ALLOCATOR FOR THE STAGING BUFFERS
        let mesh_buffer_allocator = Arc::new(SubbufferAllocator::new(
            memory_allocator.clone(),
            SubbufferAllocatorCreateInfo {
                buffer_usage: BufferUsage::TRANSFER_DST
                    | BufferUsage::VERTEX_BUFFER
                    | BufferUsage::INDEX_BUFFER,
                memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
                ..Default::default()
            },
        ));

        let mesh_staging_buffer_allocator = Arc::new(SubbufferAllocator::new(
            memory_allocator.clone(),
            SubbufferAllocatorCreateInfo {
                buffer_usage: BufferUsage::TRANSFER_SRC
                    | BufferUsage::VERTEX_BUFFER
                    | BufferUsage::INDEX_BUFFER,
                memory_type_filter: MemoryTypeFilter::HOST_SEQUENTIAL_WRITE
                    | MemoryTypeFilter::PREFER_DEVICE,
                ..Default::default()
            },
        ));

        // this allocator is just used for staging subbuffers that copy into images on gpu memory
        let texture_buffer_allocator = Arc::new(SubbufferAllocator::new(
            memory_allocator.clone(),
            SubbufferAllocatorCreateInfo {
                buffer_usage: BufferUsage::TRANSFER_SRC,
                memory_type_filter: MemoryTypeFilter::PREFER_HOST | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
                ..Default::default()
            },
        ));

        let material_buffer_allocator = Arc::new(SubbufferAllocator::new(
            memory_allocator.clone(),
            SubbufferAllocatorCreateInfo {
                buffer_usage: BufferUsage::TRANSFER_DST | BufferUsage::STORAGE_BUFFER,
                memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
                ..Default::default()
            },
        ));

        // let vertex_buffer_allocator: SubbufferBufferAllocator<Position> = SubbufferBufferAllocator::new(
        //     memory_allocator.clone(),
        //     BufferUsage::VERTEX_BUFFER,
        //     1048576
        // );

        // let normal_buffer_allocator: SubbufferBufferAllocator<Normal> = SubbufferBufferAllocator::new(
        //     memory_allocator.clone(),
        //     BufferUsage::INDEX_BUFFER,
        //     1048576
        // );

        // let uv_buffer_allocator: SubbufferBufferAllocator<TexCoord> = SubbufferBufferAllocator::new(
        //     memory_allocator.clone(),
        //     BufferUsage::INDEX_BUFFER,
        //     262144
        // );

        // let index_buffer_allocator: SubbufferBufferAllocator<u32> = SubbufferBufferAllocator::new(
        //     memory_allocator.clone(),
        //     BufferUsage::INDEX_BUFFER,
        //     1048576
        // );

        SceneDataManager {
            vertex_buffers: Vec::new(),
            normals_buffers: Vec::new(),
            index_buffers: Vec::new(),
            uv_buffers: Vec::new(),
            tangent_buffers: Vec::new(),
            materials: Vec::new(),
            textures: Vec::new(),
            samplers: Vec::new(),

            future: Some(Box::new(sync::now(device.clone()))),

            ambient_light: Vec4::new(1.0, 1.0, 1.0, 0.02),
            sun_light: GlobalLight::default(),

            device,

            memory_allocator,
            command_buffer_allocator,
            mesh_buffer_allocator,
            mesh_staging_buffer_allocator,
            texture_buffer_allocator,
            material_buffer_allocator,

            queue,
        }
    }

    /// this is slow and blocking and inefficient
    /// 
    /// TODO: fix // i think i fixed it - gabriella
    /// noob you need to make it not make a new command buffer every time
    // MARK: Register Model
    pub fn register_model(&mut self, model: Model) -> MeshId {
        
        // create staging buffers to transfer model data from ram to vram
        let vertex_staging_buffer = self.mesh_staging_buffer_allocator.allocate_slice::<Position>(model.positions.len().try_into().unwrap()).unwrap();
        let normals_staging_buffer = self.mesh_staging_buffer_allocator.allocate_slice::<Normal>(model.normals.len().try_into().unwrap()).unwrap();
        let indices_staging_buffer = self.mesh_staging_buffer_allocator.allocate_slice::<u32>(model.indices.len().try_into().unwrap()).unwrap();
        let uv_staging_buffer = self.mesh_staging_buffer_allocator.allocate_slice::<TexCoord>(model.texcoords.len().try_into().unwrap()).unwrap();

        // write data
        vertex_staging_buffer.write().unwrap().copy_from_slice(&model.positions);
        normals_staging_buffer.write().unwrap().copy_from_slice(&model.normals);
        indices_staging_buffer.write().unwrap().copy_from_slice(&model.indices);
        uv_staging_buffer.write().unwrap().copy_from_slice(&model.texcoords);

        // create the buffers which live on the gpu
        let vertex_buffer = self.mesh_buffer_allocator.allocate_slice::<Position>(model.positions.len().try_into().unwrap()).unwrap();
        let normals_buffer = self.mesh_buffer_allocator.allocate_slice::<Normal>(model.normals.len().try_into().unwrap()).unwrap();
        let index_buffer = self.mesh_buffer_allocator.allocate_slice::<u32>(model.indices.len().try_into().unwrap()).unwrap();
        let uv_buffer = self.mesh_buffer_allocator.allocate_slice::<TexCoord>(model.texcoords.len().try_into().unwrap()).unwrap();

        // --- Tangent buffer generation ---
        let tangents = model.tangents();
        let tangent_staging_buffer = self.mesh_staging_buffer_allocator.allocate_slice::<Tangent>(tangents.len().try_into().unwrap()).unwrap();
        tangent_staging_buffer.write().unwrap().copy_from_slice(&tangents);
        let tangent_buffer = self.mesh_buffer_allocator.allocate_slice::<Tangent>(tangents.len().try_into().unwrap()).unwrap();

        // here we build a command buffer, which just tells the gpu what to do
        let mut builder = AutoCommandBufferBuilder::primary(
            self.command_buffer_allocator.clone(), 
            self.queue.queue_family_index(), 
            CommandBufferUsage::OneTimeSubmit,
        ).unwrap();

        builder
            .copy_buffer(CopyBufferInfo::buffers(
                vertex_staging_buffer.clone(),
                vertex_buffer.clone()
            )).unwrap()
            .copy_buffer(CopyBufferInfo::buffers(
                normals_staging_buffer.clone(),
                normals_buffer.clone()
            )).unwrap()
            .copy_buffer(CopyBufferInfo::buffers(
                indices_staging_buffer.clone(),
                index_buffer.clone()
            )).unwrap()
            .copy_buffer(CopyBufferInfo::buffers(
                uv_staging_buffer.clone(),
                uv_buffer.clone()
            )).unwrap()
            .copy_buffer(CopyBufferInfo::buffers(
                tangent_staging_buffer.clone(),
                tangent_buffer.clone()
            )).unwrap();

        self.vertex_buffers.push(vertex_buffer);
        self.normals_buffers.push(normals_buffer);
        self.index_buffers.push(index_buffer);
        self.uv_buffers.push(uv_buffer);
        self.tangent_buffers.push(tangent_buffer);

        let future = sync::now(self.device.clone())
            .then_execute(self.queue.clone(), builder.build().unwrap())
            .unwrap()
            .then_signal_fence_and_flush()
            .unwrap();

        // join the current upload future and the combined futures
        self.future = Some(Box::new(self.future.take().unwrap().join(future)));

        let id = (self.vertex_buffers.len() - 1).try_into().unwrap();
        return MeshId::new(id);
    }

    // MARK: Register Texture
    /// Registers textures and returns an index
    /// 
    /// WARNING: images are required to be 32bit depth format (R8G8B8A8)
    pub fn register_texture(&mut self, data: &[u8], extent: [u32; 2]) -> TextureId {

        // make a buffer ajhsfbhsfbskgjnesjgng
        let texture_buffer = self.texture_buffer_allocator.allocate_slice::<u8>(data.len() as u64).unwrap();

        texture_buffer.write().unwrap().copy_from_slice(&data);

        let image = Image::new(
            self.memory_allocator.clone(), 
            ImageCreateInfo {
                usage: ImageUsage::SAMPLED | ImageUsage::TRANSFER_DST,
                extent: [extent[0], extent[1], 1],
                image_type: vulkano::image::ImageType::Dim2d,
                format: Format::R8G8B8A8_SRGB,
                ..Default::default()
        }, AllocationCreateInfo::default()).unwrap();
        
        let image_view = ImageView::new(image.clone(), ImageViewCreateInfo::from_image(&image)).unwrap();

        let sampler = Sampler::new(self.device.clone(),
        SamplerCreateInfo {
            mag_filter: Filter::Linear,
            min_filter: Filter::Linear,
            mipmap_mode: SamplerMipmapMode::Nearest,
            address_mode: [SamplerAddressMode::Repeat; 3],
            mip_lod_bias: 0.0,
            ..Default::default()
        }).unwrap();

        self.textures.push(image_view);
        self.samplers.push(sampler);

        let mut builder = AutoCommandBufferBuilder::primary(
            self.command_buffer_allocator.clone(), 
            self.queue.queue_family_index(), 
            CommandBufferUsage::OneTimeSubmit,
        ).unwrap();

        builder.copy_buffer_to_image(
            CopyBufferToImageInfo::buffer_image(texture_buffer, image)
        ).unwrap();

        let future = sync::now(self.device.clone())
            .then_execute(self.queue.clone(), builder.build().unwrap())
            .unwrap()
            .then_signal_fence_and_flush()
            .unwrap();

        // join the current upload future and the combined futures
        self.future = Some(Box::new(self.future.take().unwrap().join(future)));

        let id = (self.textures.len() - 1).try_into().unwrap();
        return TextureId::new(id);
    }

    /// MARK: Register Material
    pub fn register_material(
        &mut self, 
        color: Vec4, 
        _specular: f32, 
        albedo_texture_id: Option<TextureId>, 
        normal_texture_id: Option<TextureId>, 
        metallic_texture_id: Option<TextureId>, 
        roughness_texture_index: Option<TextureId>, 
        ao_texture_index: Option<TextureId>
    ) -> MaterialId {

        let default = TextureId::new(0);
        let material = Material {
            albedo: color.to_array(),
            metallic: 0.5,
            roughness: 0.1,
            ao: 1.0,
            albedo_texture_index: albedo_texture_id.unwrap_or(default).id,
            normal_texture_index: normal_texture_id.unwrap_or(default).id,
            metallic_texture_index: metallic_texture_id.unwrap_or(default).id,
            roughness_texture_index: roughness_texture_index.unwrap_or(default).id,
            ao_texture_index: ao_texture_index.unwrap_or(default).id,
            sampler_index: 0,
            _pad0: 0,
            _pad1: 0,
            _pad2: 0,
        };

        self.materials.push(material);

        let id = (self.materials.len() - 1).try_into().unwrap();

        return MaterialId::new(id);
    }

    // MARK: Into GPU
    pub fn get_gpu_lights(&self, world: &mut World) -> (u32, [shaders::fs::PointLight; MAX_LIGHTS]) {
        let mut array = [shaders::fs::PointLight::default(); 256];
        let lights = world.query_mut::<(&Transform, &Light)>();

        let mut i = 0;
        // todo: implement frustum culling
        for (_id, (transform, light)) in lights {
            let position: [f32; 4] = [transform.position.x, transform.position.y, transform.position.z, 1.0];

            array[i] = shaders::fs::PointLight {
                position,
                color: light.color.to_array()
            };

            i += 1;
        }

        return (i.try_into().unwrap(), array);
    }
    pub fn get_albedo_texture_index(&self, material_id: u32) -> u32 {
        self.materials.get(material_id as usize).expect("You code like a noob. Blocked.");

        return self.materials[material_id as usize].albedo_texture_index;
    }

    pub fn get_normal_texture_index(&self, material_id: u32) -> u32 {
        self.materials.get(material_id as usize).expect("You code like a noob. Blocked.");

        return self.materials[material_id as usize].normal_texture_index;
    }

    pub fn get_metallic_texture_index(&self, material_id: u32) -> u32 {
        self.materials.get(material_id as usize).expect("You code like a noob. Blocked.");

        return self.materials[material_id as usize].metallic_texture_index;
    }

    pub fn get_roughness_texture_index(&self, material_id: u32) -> u32 {
        self.materials.get(material_id as usize).expect("You code like a noob. Blocked.");

        return self.materials[material_id as usize].roughness_texture_index;
    }

    pub fn get_ao_texture_index(&self, material_id: u32) -> u32 {
        self.materials.get(material_id as usize).expect("You code like a noob. Blocked.");

        return self.materials[material_id as usize].ao_texture_index;
    }

    pub fn get_sampler_index(&self, material_id: u32) -> u32 {
        self.materials.get(material_id as usize).expect("You code like a noob. Blocked.");

        return self.materials[material_id as usize].sampler_index.into();
    }

    /// this function requires passing in a command buffer as it needs to do copy buffer operations
    pub fn get_gpu_materials(&self, cmd_buffer: &mut AutoCommandBufferBuilder<PrimaryAutoCommandBuffer>) -> Subbuffer<[Material]> {
        let material_staging_buffer: Subbuffer<[Material]> = Buffer::from_iter(
            self.memory_allocator.clone(), 
            BufferCreateInfo {
                usage: BufferUsage::TRANSFER_SRC,
                ..Default::default()
            }, AllocationCreateInfo {
                memory_type_filter: MemoryTypeFilter::PREFER_HOST | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
                ..Default::default()
            }, self.materials.clone().into_iter()
        ).unwrap();

        let material_buffer = self.material_buffer_allocator.allocate_slice::<Material>(self.materials.len().try_into().unwrap()).unwrap();

        cmd_buffer.copy_buffer(CopyBufferInfo::buffers(
            material_staging_buffer, 
            material_buffer.clone()
        )).unwrap();

        return material_buffer;
    }
}
