use std::sync::Arc;
use glam::Mat4;
use glam::Vec3;
use glam::Vec4Swizzles;
use hecs::World;
use imgui::{Context, TextureId};
use vulkano::buffer::allocator::SubbufferAllocatorCreateInfo;
use vulkano::command_buffer::SubpassEndInfo;
use vulkano::descriptor_set::allocator::StandardDescriptorSetAllocatorCreateInfo;
use vulkano::descriptor_set::DescriptorSet;
use vulkano::descriptor_set::WriteDescriptorSet;
use vulkano::device::DeviceFeatures;
use vulkano::image::sampler::Sampler;
use vulkano::image::sampler::SamplerMipmapMode;
use vulkano::image::sampler::BorderColor;
use vulkano::image::sampler::SamplerCreateInfo;
use vulkano::pipeline::ComputePipeline;
use vulkano::pipeline::Pipeline;
use winit::dpi::PhysicalSize;
use winit::window::Window;

use vulkano::buffer::allocator::SubbufferAllocator;
use vulkano::command_buffer::AutoCommandBufferBuilder;
use vulkano::command_buffer::CommandBufferUsage;
use vulkano::command_buffer::RenderPassBeginInfo;
use vulkano::command_buffer::SubpassBeginInfo;
use vulkano::command_buffer::SubpassContents;
use vulkano::descriptor_set::allocator::StandardDescriptorSetAllocator;
use vulkano::device::Queue;
use vulkano::swapchain;
use vulkano::swapchain::Surface;
use vulkano::swapchain::SwapchainCreateInfo;
use vulkano::swapchain::SwapchainPresentInfo;
use vulkano::sync;
use vulkano::Validated;
use vulkano::VulkanError;
use vulkano::buffer::BufferUsage;
use vulkano::command_buffer::allocator::StandardCommandBufferAllocator;
use vulkano::device::Device;
use vulkano::device::DeviceCreateInfo;
use vulkano::device::DeviceExtensions;
use vulkano::device::QueueCreateInfo;
use vulkano::instance::Instance;
use vulkano::memory::allocator::MemoryTypeFilter;
use vulkano::memory::allocator::StandardMemoryAllocator;
use vulkano::pipeline::GraphicsPipeline;
use vulkano::render_pass::Framebuffer;
use vulkano::render_pass::RenderPass;
use vulkano::swapchain::Swapchain;
use vulkano::shader::EntryPoint;
use vulkano::sync::GpuFuture;
use vulkano::image::sampler::Filter;

use crate::graphics::renderer::camera::Camera;
use crate::graphics::renderer::helpers;
use crate::graphics::MaterialId;
use crate::graphics::MeshId;
use crate::graphics::shaders;
use crate::graphics::ui::renderer::ImGUIRenderer;
use crate::graphics::settings;
use crate::graphics::Transform;

use super::scene_data_manager::SceneDataManager;
use super::scene_data_manager::MAX_SAMPLERS;
use super::scene_data_manager::MAX_TEXTURES;

use std::{thread, time::Duration};
use std::time::Instant;
#[derive(Debug, Clone)]
pub struct Config {
    pub present_mode: helpers::PresentMode,
    pub vendor_id: u32,
}

// MARK: Renderer
/// Renders assets from `asset_manager` and ui from `imgui_context` with an `imgui_renderer` and `camera`
pub struct Renderer {
    pub camera: Camera,
    pub frame_counter: u64,
    pub imgui_renderer: ImGUIRenderer,
    pub imgui_context: Context,
    pub scene_manager: SceneDataManager,
    pub config: Config,
    device: Arc<Device>,
    queue: Arc<Queue>,
    window: Arc<Window>,
    framebuffers: Vec<Arc<Framebuffer>>,
    shadow_fbo: Arc<Framebuffer>,
    swapchain: Arc<Swapchain>,
    render_pass: Arc<RenderPass>,
    recreate_swapchain: bool,   
    previous_frame_end: Option<Box<dyn GpuFuture>>,
    pending_flush_future: Option<Result<Box<dyn GpuFuture>, vulkano::Validated<vulkano::VulkanError>>>,
    
    // Current renderer resolution - may differ from window size during resize
    renderer_size: PhysicalSize<u32>,
    
    graphics_pipeline: Arc<GraphicsPipeline>,
    shadow_pipeline: Arc<GraphicsPipeline>,
    #[allow(dead_code)]
    compute_pipeline: Arc<ComputePipeline>,

    memory_allocator: Arc<StandardMemoryAllocator>,
    uniform_buffer_allocator: SubbufferAllocator,
    descriptor_set_allocator: Arc<StandardDescriptorSetAllocator>,
    command_buffer_allocator: Arc<StandardCommandBufferAllocator>,    

    vs: EntryPoint,
    fs: EntryPoint,

    last_resize: Option<Instant>,
    resize_delay: Duration,
    start_time: Instant,
}

impl Renderer {
    // MARK: New
    pub fn new(window: Arc<Window>, instance: Arc<Instance>, physical_size: PhysicalSize<u32>) -> Renderer {
        // The first step of any Vulkan program is to create an instance.
        //
        // When we create an instance, we have to pass a list of extensions that we want to enable.
        //
        // All the window-drawing functionalities are part of non-core extensions that we need to
        // enable manually. To do so, we ask `Surface` for the list of extensions required to draw
        // to a window.
        let surface = Surface::from_window(instance.clone(), window.clone()).unwrap();

        // Choose device extensions that we're going to use. In order to present images to a
        // surface, we need a `Swapchain`, which is provided by the `khr_swapchain` extension.
        let device_extensions = DeviceExtensions {
            khr_swapchain: true,
            ..DeviceExtensions::empty()
        };

        let features = DeviceFeatures {
            multi_draw_indirect: true,
            runtime_descriptor_array: true,
            descriptor_binding_partially_bound: true,
            descriptor_binding_variable_descriptor_count: true,
            descriptor_binding_sampled_image_update_after_bind: true,
            
            ..DeviceFeatures::empty()
        };

        // We then choose which physical device to use. First, we enumerate all the available
        // physical devices, then apply filters to narrow them down to those that can support our
        // needs.
        let (physical_device, queue_family_index) = helpers::select_physical_device(instance.clone(), Some(0));

        // Some little debug infos.
        println!(
            "Using device: {} (type: {:?})",
            physical_device.properties().device_name,
            physical_device.properties().device_type,
        );

        println!("{}", helpers::list_all_physical_devices(&instance));

        // Now initializing the device. This is probably the most important object of Vulkan.
        //
        // An iterator of created queues is returned by the function alongside the device.
        let (device, mut queues) = Device::new(
            // Which physical device to connect to.
            physical_device.clone(),
            DeviceCreateInfo {
                // A list of optional features and extensions that our program needs to work
                // correctly. Some parts of the Vulkan specs are optional and must be enabled
                // manually at device creation. In this example the only thing we are going to need
                // is the `khr_swapchain` extension that allows us to draw to a window.
                enabled_extensions: device_extensions,
                enabled_features: features,

                // The list of queues that we are going to use. Here we only use one queue, from
                // the previously chosen queue family.
                queue_create_infos: vec![QueueCreateInfo {
                    queue_family_index,
                    ..Default::default()
                }],

                ..Default::default()
            },
        )
        .unwrap();

        // Since we can request multiple queues, the `queues` variable is in fact an iterator. We
        // only use one queue in this example, so we just retrieve the first and only element of
        // the iterator.
        let queue = queues.next().unwrap();

        let memory_allocator = Arc::new(StandardMemoryAllocator::new_default(device.clone()));
        let descriptor_set_allocator = Arc::new(StandardDescriptorSetAllocator::new(
            device.clone(),
            StandardDescriptorSetAllocatorCreateInfo {
                update_after_bind: true,
                ..Default::default()
            },
        ));
        // Before we can start creating and recording command buffers, we need a way of allocating
        // them. Vulkano provides a command buffer allocator, which manages raw Vulkan command
        // pools underneath and provides a safe interface for them.
        let command_buffer_allocator = Arc::new(StandardCommandBufferAllocator::new(
            device.clone(),
            Default::default(),
        ));

        let vs = shaders::vs::load(device.clone())
            .unwrap()
            .entry_point("main")
            .unwrap();
        let fs = shaders::fs::load(device.clone())
            .unwrap()
            .entry_point("main")
            .unwrap();
        let shadow_vs = shaders::shadow_vs::load(device.clone())
            .unwrap()
            .entry_point("main")
            .unwrap();

        let uniform_buffer_allocator = SubbufferAllocator::new(
            memory_allocator.clone(),
            SubbufferAllocatorCreateInfo {
                buffer_usage: BufferUsage::UNIFORM_BUFFER,
                memory_type_filter: MemoryTypeFilter::PREFER_DEVICE
                    | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
                ..Default::default()
            },
        );
        let swapchain_options = helpers::SwapchainOptions::with_fallback(&surface, &physical_device);

        // Before we can draw on the surface, we have to create what is called a swapchain.
        // Creating a swapchain allocates the color buffers that will contain the image that will
        // ultimately be visible on the screen. These images are returned alongside the swapchain.
        let (swapchain, images) = helpers::new_swapchain(
            device.clone(), 
            surface, 
            physical_size,
            &swapchain_options
        );

        // The next step is to create a *render pass*, which is an object that describes where the
        // output of the graphics pipeline will go. It describes the layout of the images where the
        // colors, depth and/or stencil information will be written.
        let render_pass = helpers::create_renderpass(device.clone(), swapchain.clone());
        let shadow_pass = helpers::create_shadow_renderpass(device.clone());

        let (shadow_fbo, shadow_pipeline) = helpers::create_shadow_pipeline(
            device.clone(),
            &shadow_pass, 
            &memory_allocator, 
            &shadow_vs
        );

        // The render pass we created above only describes the layout of our framebuffers. Before
        // we can draw we also need to create the actual framebuffers.
        //
        // Since we need to draw to multiple images, we are going to create a different framebuffer
        // for each image.
        let (framebuffers, graphics_pipeline) = helpers::window_size_dependent_setup(
            window.inner_size(),
            &images,
            &render_pass,
            &memory_allocator,
            &vs,
            &fs
        );

        let cs = shaders::cs::load(device.clone())
            .unwrap()
            .entry_point("main")
            .unwrap();

        let compute_pipeline = helpers::create_compute_pipeline(device.clone(), cs);

        // In some situations, the swapchain will become invalid by itself. This includes for
        // example when the window is resized (as the images of the swapchain will no longer match
        // the window's) or, on Android, when the application went to the background and goes back
        // to the foreground.
        //
        // In this situation, acquiring a swapchain image or presenting it will return an error.
        // Rendering to an image of that swapchain will not produce any error, but may or may not
        // work. To continue rendering, we need to recreate the swapchain by creating a new
        // swapchain. Here, we remember that we need to do this for the next loop iteration.
        let recreate_swapchain = true;

        // In the `window_event` handler below we are going to submit commands to the GPU.
        // Submitting a command produces an object that implements the `GpuFuture` trait, which
        // holds the resources for as long as they are in use by the GPU.
        //
        // Destroying the `GpuFuture` blocks until the GPU is finished executing it. In order to
        // avoid that, we store the submission of the previous frame here.
        let previous_frame_end = Some(sync::now(device.clone()).boxed());

        let scene_manager = SceneDataManager::new(
            device.clone(),
            memory_allocator.clone(),
            command_buffer_allocator.clone(),
            queue.clone()
        );

        let mut context = Context::create(); let window_size = window.inner_size(); 
        context.io_mut().display_size = [window_size.width as f32, window_size.height as f32];
        let dpi_scale = window.scale_factor() as f32;
        let imgui_renderer = ImGUIRenderer::new(
            &mut context, 
            device.clone(), 
            queue.clone(), 
            swapchain.image_format(),
            memory_allocator.clone(), 
            command_buffer_allocator.clone(),
            dpi_scale
        );
        Renderer {
            camera: Camera::new(),
            frame_counter: 0,
            scene_manager,
            device,
            queue,
            window,
            framebuffers,
            shadow_fbo,
            swapchain,
            render_pass,
            recreate_swapchain,
            previous_frame_end,
            pending_flush_future: None,
            config: Config {
                present_mode: swapchain_options.present_mode,
                vendor_id: physical_device.properties().vendor_id,
            },

            renderer_size: physical_size,
            
            graphics_pipeline,
            shadow_pipeline,
            compute_pipeline,

            memory_allocator,
            uniform_buffer_allocator,
            command_buffer_allocator,
            descriptor_set_allocator,

            vs,
            fs,

            imgui_renderer,
            imgui_context: context,

            last_resize: None,
            resize_delay: Duration::from_millis(10),
            start_time: Instant::now(),
        }
    }
    
    // Call this when the window is resized
    pub fn handle_resize(&mut self, new_size: PhysicalSize<u32>) {
        if new_size.width > 0 && new_size.height > 0 {
            self.last_resize = Some(Instant::now());
            self.recreate_swapchain = true;
        }
    }

    // MARK: Render
    pub fn render(&mut self, world: &mut World) {
        profiling::scope!("render");

        // At the start of render, check if we have a pending flush future from the previous frame
        if let Some(pending) = self.pending_flush_future.take() {
            match pending {
                Ok(future) => {
                    // FenceSignalFuture is not boxed, so box it here
                    self.previous_frame_end = Some(Box::new(future));
                }
                Err(e) => {
                    // Handle OutOfDate or other errors
                    if matches!(e, vulkano::Validated::Error(VulkanError::OutOfDate)) {
                        self.recreate_swapchain = true;
                        self.previous_frame_end = Some(sync::now(self.device.clone()).boxed());
                    } else {
                        panic!("failed to flush future: {e}");
                    }
                }
            }
        }

        // Check if the previous frame's GPU work is done. If not, return early to avoid blocking.
        if let Some(ref mut prev_future) = self.previous_frame_end {
            // cleanup_finished returns (), so just call it (no ! operator)
            profiling::scope!("cleanup_finished");
            prev_future.cleanup_finished();
        }

        // TODO: this should block until the next frame is required IF vsync is enabled (PresentMode::Fifo, PresentMode::Mailbox, PresentMode::FifoRelaxed apply)
        //       because of some windows DXGI skill issues, the renderer builds up a ton of latency in such modes
        //       temporary fix: on an NVIDIA GPU, set the "Vulkan/OpenGL present method" to "Prefer native" in the NVIDIA Control Panel
        //       otherwise find something equivalent for AMD or Intel GPUs
        // ZALANDER DO THIS ALREADY!!!!
        let window_size = self.window.inner_size();
        self.frame_counter += 1;

        // Do not draw the frame when the screen size is zero. On Windows, this can occur
        // when minimizing the application.
        if window_size.width == 0 || window_size.height == 0 {
            return;
        }

        {
            profiling::scope!("cleanup");

            let should_recreate = if let Some(last_resize) = self.last_resize {
                if last_resize.elapsed() >= self.resize_delay {
                    self.last_resize = None;
                    self.recreate_swapchain
                } else {
                    false 
                }
            } else {
                self.recreate_swapchain
            };

            // MARK: Recreate Swapchain
            if should_recreate {
                profiling::scope!("recreate_swapchain");
                thread::sleep(Duration::from_millis(10));

                // Use the new dimensions of the window.

                let (new_swapchain, new_images) = self
                    .swapchain
                    .recreate(SwapchainCreateInfo {
                        image_extent: window_size.into(),
                        ..self.swapchain.create_info()
                    })
                    .expect("failed to recreate swapchain");

                self.swapchain = new_swapchain;

                // Because framebuffers contains a reference to the old swapchain, we need to
                // recreate framebuffers as well.
                let (framebuffers, pipeline) = helpers::window_size_dependent_setup(
                    window_size,
                    &new_images,
                    &self.render_pass,
                    &self.memory_allocator,
                    &self.vs,
                    &self.fs,
                );

                self.framebuffers = framebuffers;
                self.graphics_pipeline = pipeline;
                self.renderer_size = window_size;
                self.recreate_swapchain = false;
            }
        }
        self.imgui_context.io_mut().display_size = [window_size.width as f32, window_size.height as f32];
        self.imgui_context.io_mut().display_framebuffer_scale = [1.0, 1.0];

        // In order to draw, we have to record a *command buffer*. The command buffer
        // object holds the list of commands that are going to be executed.
        //
        // Recording a command buffer is an expensive operation (usually a few hundred
        // microseconds), but it is known to be a hot path in the driver and is expected to
        // be optimized.
        //
        // Note that we have to pass a queue family when we create the command buffer. The
        // command buffer will only be executable on that given queue family.
        // MARK: Record cmds
        let mut builder = {
            profiling::scope!("record_commands");
            AutoCommandBufferBuilder::primary(
            self.command_buffer_allocator.clone(),
            self.queue.queue_family_index(),
            CommandBufferUsage::OneTimeSubmit,
            )
            .unwrap()
        };

        // MARK: Uniform buffers
        let uniform_buffer;
        let shadowing_uniform_buffer;
        let lighting_uniform_buffer;
        {
            profiling::scope!("update_uniforms");

            {
            // Update uniform for the vertex shader
            let aspect_ratio = window_size.width as f32 / window_size.height as f32;
            let mut proj = self.camera.get_proj_matrix(aspect_ratio).to_cols_array_2d();
            // invert the Y direction on projection matrix so that we are more similar
            // to opengl and gltf axis
            proj[1][1] *= -1.0;
            let uniform_data = shaders::vs::GlobalUBO {
                view: self.camera.get_view_matrix().to_cols_array_2d(),
                proj: proj,
                view_pos: [
                self.camera.position.x,
                self.camera.position.y,
                self.camera.position.z,
                1.0,
                ],
                time: self.start_time.elapsed().as_secs_f32(),
            };

            let buffer = self.uniform_buffer_allocator.allocate_sized().unwrap();
            *buffer.write().unwrap() = uniform_data;
            uniform_buffer = buffer;
            }

            {
            // Prepare common light-space calculations
            let mut proj = Mat4::orthographic_rh(-10.0, 10.0, -10.0, 10.0, 40.0, 1.0);
            // invert the Y direction on projection matrix so that we are more similar
            // to opengl and gltf axis
            proj.col_mut(1).y *= -1.0;
            let view = glam::Mat4::look_at_rh(
                self.scene_manager.sun_light.position.xyz(),
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.0, 1.0, 0.0),
            );
            let light_space_matrix = (proj * view).to_cols_array_2d();
            let sun_dir =
                (Vec3::new(0.0, 0.0, 0.0) - self.scene_manager.sun_light.position.xyz()).normalize();

            {
                // Update shadowing uniform for the shadow vertex shader
                let uniform_data = shaders::shadow_vs::GlobalUBO { light_space_matrix };
                let buffer = self.uniform_buffer_allocator.allocate_sized().unwrap();
                *buffer.write().unwrap() = uniform_data;
                shadowing_uniform_buffer = buffer;
            }

            {
                let (light_amount, lights) = self.scene_manager.get_gpu_lights(world);
                // Update lighting uniform for the fragment shader
                let uniform_data = shaders::fs::LightUBO {
                    light_space_matrix,
                    ambient_lighting: self.scene_manager.ambient_light.to_array(),
                    sun_lighting: self.scene_manager.sun_light.color.to_array(),
                    light_amount,
                    sun_direction: sun_dir.extend(0.0).to_array(),
                    lights,
                    shadowmap_resolution: settings::SHADOWMAP_DIM as f32,
                };
                let buffer = self.uniform_buffer_allocator.allocate_sized().unwrap();
                *buffer.write().unwrap() = uniform_data;
                lighting_uniform_buffer = buffer;
            }
            }
        }

        let descriptor_set;
        let texture_descriptor_set;
        let lighting_descriptor_set;
        let shadowing_descriptor_set;
        {
            // MARK: Write Descriptors
            profiling::scope!("write_descriptors");
            descriptor_set = DescriptorSet::new_variable(
            self.descriptor_set_allocator.clone(),
            self.graphics_pipeline.layout().set_layouts()[0].clone(),
            MAX_SAMPLERS.try_into().unwrap(),
            [
                WriteDescriptorSet::buffer(0, uniform_buffer),
                WriteDescriptorSet::buffer(1, self.scene_manager.get_gpu_materials(&mut builder)),
                WriteDescriptorSet::sampler_array(2, 0, self.scene_manager.samplers.clone()),
            ],
            [],
            )
            .unwrap();

            texture_descriptor_set = DescriptorSet::new_variable(
            self.descriptor_set_allocator.clone(),
            self.graphics_pipeline.layout().set_layouts()[1].clone(),
            MAX_TEXTURES.try_into().unwrap(),
            [WriteDescriptorSet::image_view_array(0, 0, self.scene_manager.textures.clone())],
            [],
            )
            .unwrap();

            let shadow_sampler = Sampler::new(
            self.device.clone(),
            SamplerCreateInfo {
                mag_filter: Filter::Linear,
                min_filter: Filter::Linear,
                mipmap_mode: SamplerMipmapMode::Nearest,
                border_color: BorderColor::FloatOpaqueWhite,
                ..Default::default()
            },
            )
            .unwrap();

            lighting_descriptor_set = DescriptorSet::new(
            self.descriptor_set_allocator.clone(),
            self.graphics_pipeline.layout().set_layouts()[2].clone(),
            [
                WriteDescriptorSet::buffer(0, lighting_uniform_buffer),
                WriteDescriptorSet::image_view_sampler(1, self.shadow_fbo.attachments()[0].clone(), shadow_sampler),
            ],
            [],
            )
            .unwrap();

            shadowing_descriptor_set = DescriptorSet::new(
            self.descriptor_set_allocator.clone(),
            self.shadow_pipeline.layout().set_layouts()[0].clone(),
            [WriteDescriptorSet::buffer(0, shadowing_uniform_buffer)],
            [],
            )
            .unwrap();
        }


        // Before we can draw on the output, we have to *acquire* an image from the
        // swapchain. If no image is available (which happens if you submit draw commands
        // too quickly), then the function will block. This operation returns the index of
        // the image that we are allowed to draw upon.
        //
        // This function can block if no image is available. The parameter is an optional
        // timeout after which the function call will return an error.
        let (image_index, suboptimal, acquire_future) = match swapchain::acquire_next_image(
            self.swapchain.clone(),
            None,
        )
        .map_err(Validated::unwrap)
        {
            Ok(r) => r,
            Err(VulkanError::OutOfDate) => {
                self.recreate_swapchain = true;
                return;
            }
            Err(e) => panic!("failed to acquire next image: {e}"),
        };

        // `acquire_next_image` can be successful, but suboptimal. This means that the
        // swapchain image will still work, but it may not display correctly. With some
        // drivers this can be when the window resizes, but it may not cause the swapchain
        // to become out of date.
        if suboptimal {
            self.recreate_swapchain = true;
        }

        {
            profiling::scope!("shadow_pass");
            builder
                .bind_pipeline_graphics(self.shadow_pipeline.clone())
                .unwrap()
                .bind_descriptor_sets(
                    vulkano::pipeline::PipelineBindPoint::Graphics,
                    self.shadow_pipeline.layout().clone(),
                    0,
                    vec![shadowing_descriptor_set],
                )
                .unwrap();

            // MARK: Begin Shadow Renderpass
            builder
                .begin_render_pass(
                    RenderPassBeginInfo {
                        clear_values: vec![Some(0f32.into())],
                        ..RenderPassBeginInfo::framebuffer(self.shadow_fbo.clone())
                    },
                    SubpassBeginInfo {
                        contents: SubpassContents::Inline,
                        ..Default::default()
                    },
                )
                .unwrap();

            // TODO: additional query for shadowcaster: bool
            let objects = world.query_mut::<(&Transform, &MeshId)>();

            for (_id, (transform, mesh_id)) in objects {
                let vertex_buffer = self.scene_manager.vertex_buffers[mesh_id.id as usize].clone();
                let index_buffer = self.scene_manager.index_buffers[mesh_id.id as usize].clone();

                let push_constants = shaders::shadow_vs::PushConstants {
                    model: transform.model_matrix().to_cols_array_2d(),
                };

                // binding buffers like its opengl 🗣🔥🔥🔥
                builder
                    .bind_vertex_buffers(0, vertex_buffer.clone())
                    .unwrap()
                    .bind_index_buffer(index_buffer.clone())
                    .unwrap()
                    .push_constants(self.shadow_pipeline.layout().clone(), 0, push_constants)
                    .unwrap();

                unsafe {
                    builder.draw(vertex_buffer.len() as u32, 1, 0, 0).unwrap();
                }
            }

            builder.end_render_pass(SubpassEndInfo::default()).unwrap();
        }

        {
            profiling::scope!("color_pass");
            // MARK: Begin Renderpass
            builder
                .bind_pipeline_graphics(self.graphics_pipeline.clone())
                .unwrap()
                .bind_descriptor_sets(
                    vulkano::pipeline::PipelineBindPoint::Graphics, 
                    self.graphics_pipeline.layout().clone(), 
                    0, 
                    vec![descriptor_set, texture_descriptor_set, lighting_descriptor_set]
                )
                .unwrap()
                .begin_render_pass(
                    RenderPassBeginInfo {
                        clear_values: vec![
                            Some([0.1, 0.1, 0.1, 1.0].into()),
                            Some(0f32.into()),
                        ],
                        ..RenderPassBeginInfo::framebuffer(
                            self.framebuffers[image_index as usize].clone()
                        )
                    },
                    SubpassBeginInfo {
                        contents: SubpassContents::Inline,
                        ..Default::default()
                    },
                )
                .unwrap();

            let objects = world.query_mut::<(&Transform, &MeshId, &MaterialId)>();

            for (_id, (transform, mesh_id, material_id)) in objects {
                let vertex_buffer = self.scene_manager.vertex_buffers[mesh_id.id as usize].clone();
                let normal_buffer = self.scene_manager.normals_buffers[mesh_id.id as usize].clone();
                let index_buffer = self.scene_manager.index_buffers[mesh_id.id as usize].clone();
                let uv_buffer = self.scene_manager.uv_buffers[mesh_id.id as usize].clone();

                let push_constants = shaders::vs::PushConstants {
                    model: transform.model_matrix().to_cols_array_2d(),
                    material_index: material_id.id,
                    albedo_texture_index: self.scene_manager.get_albedo_texture_index(material_id.id),
                    normal_texture_index: self.scene_manager.get_normal_texture_index(material_id.id),
                    metallic_texture_index: self.scene_manager.get_metallic_texture_index(material_id.id),
                    roughness_texture_index: self.scene_manager.get_roughness_texture_index(material_id.id),
                    ao_texture_index: self.scene_manager.get_ao_texture_index(material_id.id),
                    sampler_index: self.scene_manager.get_sampler_index(material_id.id),
                };

                builder
                    .bind_vertex_buffers(
                        0, 
                        (
                            vertex_buffer.clone(),
                            normal_buffer,
                            uv_buffer,
                            self.scene_manager.tangent_buffers[mesh_id.id as usize].clone()
                        )
                    )
                    .unwrap()
                    .bind_index_buffer(index_buffer.clone())
                    .unwrap()
                    .push_constants(
                        self.graphics_pipeline.layout().clone(), 
                        0, 
                        push_constants
                    )
                    .unwrap();

                unsafe {
                    builder.draw(vertex_buffer.len() as u32, 1, 0, 0).unwrap();
                }
            }

            builder
                .end_render_pass(Default::default())
                .unwrap();
        }

        let ui_command_buffer = {
            profiling::scope!("ui_draw");
            let draw_data = self.imgui_context.render();

            let mut ui_builder = AutoCommandBufferBuilder::primary(
            self.command_buffer_allocator.clone(),
            self.queue.queue_family_index(),
            CommandBufferUsage::OneTimeSubmit,
            )
            .unwrap();

            self.imgui_renderer.draw(
            &mut ui_builder, 
            self.descriptor_set_allocator.clone(), 
            self.framebuffers[image_index as usize].clone(), 
            draw_data
            );
            ui_builder.build().unwrap()
        };

        // Finish recording the command buffer by calling `end`.
        let command_buffer = {
            profiling::scope!("record cmdbuffer");
            builder.build().unwrap()
        };

        let future;
        {
            // MARK: Submit commandbuffers
            profiling::scope!("submit");
            future = self
            .previous_frame_end
            .take()
            .unwrap()
            .join(acquire_future)
            .join(self.scene_manager.future.take().unwrap())
            .then_execute(self.queue.clone(), command_buffer)
            .unwrap()
            .then_execute_same_queue(ui_command_buffer)
            .unwrap()
            .then_swapchain_present(
                self.queue.clone(),
                SwapchainPresentInfo::swapchain_image_index(self.swapchain.clone(), image_index),
            )
            .then_signal_fence_and_flush();
        }

        let flush_result = future;
        self.scene_manager.future = Some(Box::new(sync::now(self.device.clone())));
        self.pending_flush_future = Some(flush_result.map(|f| Box::new(f) as Box<dyn GpuFuture>));
        return;
    }

    pub fn reload_imgui_font_texture(&mut self, dpi_scale: f32) {
        self.imgui_renderer.reload_font_texture(
            &mut self.imgui_context,
            self.device.clone(),
            self.queue.clone(),
            self.memory_allocator.clone(),
            self.command_buffer_allocator.clone(),
            dpi_scale,
        );
    }

    pub fn register_gui_texture(&mut self, pixels: &[u8], size: [u32; 2]) -> TextureId {
        self.imgui_renderer.register_texture(
            self.device.clone(),
            self.queue.clone(),
            self.memory_allocator.clone(),
            self.command_buffer_allocator.clone(),
            pixels,
            size,
        )
    }
}