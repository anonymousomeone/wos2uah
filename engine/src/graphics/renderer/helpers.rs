use std::sync::Arc;
use vulkano::descriptor_set::layout::DescriptorBindingFlags;
use vulkano::descriptor_set::layout::DescriptorSetLayoutCreateFlags;
use vulkano::device::physical::PhysicalDevice;
use vulkano::device::physical::PhysicalDeviceType;
use vulkano::device::DeviceExtensions;
use vulkano::device::DeviceOwned;
use vulkano::device::QueueFlags;
use vulkano::format::Format;
use vulkano::image::ImageCreateInfo;
use vulkano::image::ImageLayout;
use vulkano::image::ImageType;
use vulkano::image::SampleCount;
use vulkano::instance::Instance;
use vulkano::instance::InstanceCreateFlags;
use vulkano::instance::InstanceCreateInfo;
use vulkano::instance::InstanceExtensions;
use vulkano::memory::allocator::AllocationCreateInfo;
use vulkano::memory::allocator::StandardMemoryAllocator;
use vulkano::pipeline::compute::ComputePipelineCreateInfo;
use vulkano::pipeline::graphics::depth_stencil::DepthState;
use vulkano::pipeline::graphics::depth_stencil::DepthStencilState;
use vulkano::pipeline::graphics::rasterization::CullMode;
use vulkano::pipeline::graphics::rasterization::FrontFace;
use vulkano::pipeline::graphics::vertex_input::Vertex;
use vulkano::pipeline::graphics::vertex_input::VertexDefinition;
use vulkano::pipeline::graphics::viewport::Viewport;
use vulkano::pipeline::ComputePipeline;
use vulkano::render_pass::AttachmentDescription;
use vulkano::render_pass::AttachmentLoadOp;
use vulkano::render_pass::AttachmentReference;
use vulkano::render_pass::AttachmentStoreOp;
use vulkano::render_pass::RenderPassCreateInfo;
use vulkano::render_pass::SubpassDescription;
use vulkano::shader::EntryPoint;
pub use vulkano::swapchain::PresentMode;
use vulkano::VulkanLibrary;
use winit::dpi::PhysicalSize;
use winit::window::Window;

use vulkano::device::Device;
use vulkano::image::Image;
use vulkano::image::ImageUsage;
use vulkano::image::view::ImageView;
use vulkano::pipeline::graphics::color_blend::ColorBlendAttachmentState;
use vulkano::pipeline::graphics::color_blend::ColorBlendState;
use vulkano::pipeline::graphics::input_assembly::InputAssemblyState;
use vulkano::pipeline::graphics::multisample::MultisampleState;
use vulkano::pipeline::graphics::rasterization::RasterizationState;
use vulkano::pipeline::graphics::viewport::ViewportState;
use vulkano::pipeline::graphics::GraphicsPipelineCreateInfo;
use vulkano::pipeline::layout::PipelineDescriptorSetLayoutCreateInfo;
use vulkano::pipeline::GraphicsPipeline;
use vulkano::pipeline::PipelineLayout;
use vulkano::pipeline::PipelineShaderStageCreateInfo;
use vulkano::render_pass::Framebuffer;
use vulkano::render_pass::FramebufferCreateInfo;
use vulkano::render_pass::RenderPass;
use vulkano::render_pass::Subpass;
use vulkano::swapchain::Surface;
use vulkano::swapchain::Swapchain;
use vulkano::swapchain::SwapchainCreateInfo;

use crate::graphics::settings::SHADOWMAP_DIM;

use super::scene_data_manager::MAX_TEXTURES;
use super::vertex::Position;
use super::vertex::Normal;
use super::vertex::TexCoord;
use super::vertex::Tangent;
/// Selects device for rendering
pub fn select_physical_device(instance: Arc<Instance>, force_index: Option<usize>) -> (Arc<PhysicalDevice>, u32) {
    let device_extensions = DeviceExtensions {
        khr_swapchain: true,
        ..DeviceExtensions::empty()
    };

    let suitable_devices = instance
        .enumerate_physical_devices()
        .unwrap()
        .filter(|p| {
            // Some devices may not support the extensions or features that your application,
            // or report properties and limits that are not sufficient for your application.
            // These should be filtered out here.
            p.supported_extensions().contains(&device_extensions)
        })
        .filter_map(|p| {
            // For each physical device, we try to find a suitable queue family that will
            // execute our draw commands.
            //
            // Devices can provide multiple queues to run commands in parallel (for example a
            // draw queue and a compute queue), similar to CPU threads. This is
            // something you have to have to manage manually in Vulkan. Queues
            // of the same type belong to the same queue family.
            //
            // Here, we look for a single queue family that is suitable for our purposes. In a
            // real-world application, you may want to use a separate dedicated transfer queue
            // to handle data transfers in parallel with graphics operations.
            // You may also need a separate queue for compute operations, if
            // your application uses those.
            p.queue_family_properties()
                .iter()
                .enumerate()
                .position(|(_i, q)| {
                    // We select a queue family that supports graphics operations. When drawing
                    // to a window surface, as we do in this example, we also need to check
                    // that queues in this queue family are capable of presenting images to the
                    // surface.
                    q.queue_flags.intersects(QueueFlags::GRAPHICS)
                })
                // The code here searches for the first queue family that is suitable. If none
                // is found, `None` is returned to `filter_map`, which
                // disqualifies this physical device.
                .map(|i| (p, i as u32))
        })
        .collect::<Vec<_>>();

    if suitable_devices.is_empty() {
        panic!("no suitable physical device found");
    }

    if let Some(idx) = force_index {
        if idx >= suitable_devices.len() {
            panic!("specified GPU index {} is out of range (max: {})", idx, suitable_devices.len() - 1);
        }
        return suitable_devices[idx].clone();
    }

    suitable_devices
        .into_iter()
        .min_by_key(|(p, _)| {
            match p.properties().device_type {
                PhysicalDeviceType::DiscreteGpu => 0,
                PhysicalDeviceType::IntegratedGpu => 1,
                PhysicalDeviceType::VirtualGpu => 2,
                PhysicalDeviceType::Cpu => 3,
                PhysicalDeviceType::Other => 4,
                _ => 5,
            }
        })
        .unwrap()
}

pub fn list_all_physical_devices(instance: &Arc<Instance>) -> String {
    let Ok(devices) = instance.enumerate_physical_devices() else {
        return "Failed to enumerate physical devices.".to_string();
    };

    let device_list: Vec<_> = devices.collect();

    if device_list.is_empty() {
        return "No physical devices found.".to_string();
    }

    device_list
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let props = p.properties();
            format!(
                "{}: {} ({:?})",
                i,
                props.device_name.as_str(),
                props.device_type
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}



// Add a options struct to allow selecting a present mode for the swapchain.
pub struct SwapchainOptions {
    pub present_mode: PresentMode,
}

impl SwapchainOptions {
    pub fn with_fallback(surface: &Arc<Surface>, physical_device: &PhysicalDevice) -> Self {
        let supported_present_modes = physical_device
            .surface_present_modes(&surface, Default::default())
            .expect("failed to get supported present modes");

        let present_mode = if supported_present_modes.iter().any(|&mode| mode == PresentMode::Immediate) {
            PresentMode::Immediate
        } else if supported_present_modes.iter().any(|&mode| mode == PresentMode::Mailbox) {
            PresentMode::Mailbox
        } else {
            PresentMode::Fifo
        };
        Self { present_mode }
    }
}


/// Returns the available present modes for the given device and surface.
pub fn list_available_present_modes(device: Arc<Device>, surface: Arc<Surface>) -> Vec<PresentMode> {
    device
        .physical_device()
        .surface_present_modes(&surface, Default::default())
        .unwrap()
        .into_iter()
        .collect()
}

pub fn new_swapchain(
    device: Arc<Device>, 
    surface: Arc<Surface>, 
    window_size: PhysicalSize<u32>,
    options: &SwapchainOptions
) -> (Arc<Swapchain>, Vec<Arc<Image>>) {
    // Before we can draw on the surface, we have to create what is called a swapchain.
    // Creating a swapchain allocates the color buffers that will contain the image that will
    // ultimately be visible on the screen. These images are returned alongside the swapchain.
    let (swapchain, images) = {
        // Querying the capabilities of the surface. When we create the swapchain we can only
        // pass values that are allowed by the capabilities.
        let surface_capabilities = device
            .physical_device()
            .surface_capabilities(&surface, Default::default())
            .unwrap();

        // Choosing the internal format that the images will have.
        let (image_format, _) = device
            .physical_device()
            .surface_formats(&surface, Default::default())
            .unwrap()[0];

        // Please take a look at the docs for the meaning of the parameters we didn't mention.
        Swapchain::new(
            device.clone(),
            surface,
            SwapchainCreateInfo {
                // Some drivers report an `min_image_count` of 1, but fullscreen mode requires
                // at least 2. Therefore we must ensure the count is at least 2, otherwise the
                // program would crash when entering fullscreen mode on those drivers.
                min_image_count: surface_capabilities.min_image_count.max(3),

                image_format,

                // The size of the window, only used to initially setup the swapchain.
                //
                // NOTE:
                // On some drivers the swapchain extent is specified by
                // `surface_capabilities.current_extent` and the swapchain size must use this
                // extent. This extent is always the same as the window size.
                //
                // However, other drivers don't specify a value, i.e.
                // `surface_capabilities.current_extent` is `None`. These drivers will allow
                // anything, but the only sensible value is the window size.
                //
                // Both of these cases need the swapchain to use the window size, so we just
                // use that.
                image_extent: window_size.into(),

                image_usage: ImageUsage::COLOR_ATTACHMENT,

                // The alpha mode indicates how the alpha value of the final image will behave.
                // For example, you can choose whether the window will be
                // opaque or transparent.
                composite_alpha: surface_capabilities
                    .supported_composite_alpha
                    .into_iter()
                    .next()
                    .unwrap(),

                present_mode: options.present_mode,

                ..Default::default()
            },
        )
        .unwrap()
    };

    return (swapchain, images);
}

pub fn create_renderpass(device: Arc<Device>, swapchain: Arc<Swapchain>) -> Arc<RenderPass> {
    // define color attachment
    let color_attachment = AttachmentDescription {
        format: swapchain.image_format(),
        load_op: AttachmentLoadOp::Clear,
        store_op: AttachmentStoreOp::Store,
        samples: SampleCount::Sample1,
        final_layout: ImageLayout::ColorAttachmentOptimal,
        ..Default::default()
    };

    let color_attachment_reference = AttachmentReference {
        attachment: 0,
        layout: ImageLayout::ColorAttachmentOptimal,
        ..Default::default()
    };

    // define depth stencil attachment
    let depth_attachment = AttachmentDescription {
        format: Format::D32_SFLOAT,
        load_op: AttachmentLoadOp::Clear,
        store_op: AttachmentStoreOp::DontCare,
        samples: SampleCount::Sample1,
        final_layout: ImageLayout::DepthStencilAttachmentOptimal,
        ..Default::default()
    };

    let depth_attachment_reference = AttachmentReference {
        attachment: 1,
        layout: ImageLayout::DepthStencilAttachmentOptimal,
        ..Default::default()
    };

    let color_pass = SubpassDescription {
        color_attachments: vec![
            Some(color_attachment_reference)
        ],
        depth_stencil_attachment: Some(depth_attachment_reference),
        ..Default::default()
    };

    let render_pass = RenderPass::new(
        device.clone(), 
        RenderPassCreateInfo {
            attachments: vec![
                color_attachment,
                depth_attachment
            ],
            subpasses: vec![
                color_pass
            ],
            ..Default::default()
        }
    ).unwrap();

    return render_pass;
}

pub fn create_shadow_renderpass(device: Arc<Device>) -> Arc<RenderPass> {
    // define depth attachment
    let depth_attachment = AttachmentDescription {
        format: Format::D32_SFLOAT,
        load_op: AttachmentLoadOp::Clear,
        store_op: AttachmentStoreOp::Store,
        samples: SampleCount::Sample1,
        final_layout: ImageLayout::DepthAttachmentStencilReadOnlyOptimal,
        ..Default::default()
    };

    let depth_attachment_reference = AttachmentReference {
        attachment: 0,
        layout: ImageLayout::DepthStencilAttachmentOptimal,
        ..Default::default()
    };

    let shadow_pass = SubpassDescription {
        depth_stencil_attachment: Some(depth_attachment_reference),
        ..Default::default()
    };

    let render_pass = RenderPass::new(
        device.clone(), 
        RenderPassCreateInfo {
            attachments: vec![
                depth_attachment
            ],
            subpasses: vec![
                shadow_pass
            ],
            ..Default::default()
        }
    ).unwrap();

    return render_pass;
}

/// This function is called once during initialization, then again whenever the window is resized.
pub fn window_size_dependent_setup(
    window_size: PhysicalSize<u32>,
    images: &[Arc<Image>],
    render_pass: &Arc<RenderPass>,
    memory_allocator: &Arc<StandardMemoryAllocator>,
    vs: &EntryPoint,
    fs: &EntryPoint,
) -> (Vec<Arc<Framebuffer>>, Arc<GraphicsPipeline>) {
    let device = memory_allocator.device();

    let depth_buffer = ImageView::new_default(
        Image::new(
            memory_allocator.clone(),
            ImageCreateInfo {
                image_type: ImageType::Dim2d,
                format: Format::D32_SFLOAT,
                extent: images[0].extent(),
                usage: ImageUsage::DEPTH_STENCIL_ATTACHMENT,
                ..Default::default()
            },
            AllocationCreateInfo::default(),
        )
        .unwrap(),
    )
    .unwrap();

    let framebuffers = images
        .iter()
        .map(|image| {
            let view = ImageView::new_default(image.clone()).unwrap();

            Framebuffer::new(
                render_pass.clone(),
                FramebufferCreateInfo {
                    attachments: vec![view, depth_buffer.clone()],
                    ..Default::default()
                },
            )
            .unwrap()
        })
        .collect::<Vec<_>>();

    // In the triangle example we use a dynamic viewport, as its a simple example. However in the
    // teapot example, we recreate the pipelines with a hardcoded viewport instead. This allows the
    // driver to optimize things, at the cost of slower window resizes.
    // https://computergraphics.stackexchange.com/questions/5742/vulkan-best-way-of-updating-pipeline-viewport
    let vertex_input_state = [Position::per_vertex(), Normal::per_vertex(), TexCoord::per_vertex(), Tangent::per_vertex()]
        .definition(vs)
        .unwrap();
    let stages = [
        PipelineShaderStageCreateInfo::new(vs.clone()),
        PipelineShaderStageCreateInfo::new(fs.clone()),
    ];

    let mut layout_create_info =
        PipelineDescriptorSetLayoutCreateInfo::from_stages(&stages);

    layout_create_info.set_layouts[0].flags |= DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL;
    layout_create_info.set_layouts[1].flags |= DescriptorSetLayoutCreateFlags::UPDATE_AFTER_BIND_POOL;

    // Adjust the info for set 0, binding 2 to make it variable with 2 descriptors.
    let binding = layout_create_info.set_layouts[0]
        .bindings
        .get_mut(&2)
        .unwrap();
    binding.binding_flags |= DescriptorBindingFlags::VARIABLE_DESCRIPTOR_COUNT
        | DescriptorBindingFlags::UPDATE_AFTER_BIND
        | DescriptorBindingFlags::PARTIALLY_BOUND;

    binding.descriptor_count = MAX_TEXTURES as u32;

    // same for set 1 binding 0
    let binding = layout_create_info.set_layouts[1]
        .bindings
        .get_mut(&0)
        .unwrap();
    binding.binding_flags |= DescriptorBindingFlags::VARIABLE_DESCRIPTOR_COUNT
        | DescriptorBindingFlags::UPDATE_AFTER_BIND
        | DescriptorBindingFlags::PARTIALLY_BOUND;

    binding.descriptor_count = MAX_TEXTURES as u32;

    let layout = PipelineLayout::new(
        device.clone(),
        layout_create_info
            .into_pipeline_layout_create_info(device.clone())
            .unwrap(),
    )
    .unwrap();
    let subpass = Subpass::from(render_pass.clone(), 0).unwrap();

    let graphics_pipeline = GraphicsPipeline::new(
        device.clone(),
        None,
        GraphicsPipelineCreateInfo {
            stages: stages.into_iter().collect(),
            vertex_input_state: Some(vertex_input_state),
            input_assembly_state: Some(InputAssemblyState::default()),
            viewport_state: Some(ViewportState {
                viewports: [Viewport {
                    offset: [0.0, 0.0],
                    // we love russy
                    // extent: [window_size.width as f32, (window_size.height as i64) as f32],
                    extent: window_size.into(),
                    depth_range: 0.0..=1.0,
                }]
                .into_iter()
                .collect(),
                ..Default::default()
            }),
            rasterization_state: Some(RasterizationState {
                cull_mode: CullMode::Back,
                front_face: FrontFace::CounterClockwise,
                ..Default::default()
            }),
            depth_stencil_state: Some(DepthStencilState {
                depth: Some(DepthState::reverse()),
                ..Default::default()
            }),
            multisample_state: Some(MultisampleState::default()),
            color_blend_state: Some(ColorBlendState::with_attachment_states(
                subpass.num_color_attachments(),
                ColorBlendAttachmentState::default(),
            )),
            subpass: Some(subpass.into()),
            ..GraphicsPipelineCreateInfo::layout(layout)
        },
    )
    .unwrap();

    return (framebuffers, graphics_pipeline);
}

pub fn create_shadow_pipeline(
    device: Arc<Device>,
    shadow_pass: &Arc<RenderPass>,
    memory_allocator: &Arc<StandardMemoryAllocator>,
    vs: &EntryPoint,
) -> (Arc<Framebuffer>, Arc<GraphicsPipeline>) {
    let vertex_input_state = [Position::per_vertex()]
        .definition(vs)
        .unwrap();

    let stages = [
        PipelineShaderStageCreateInfo::new(vs.clone()),
    ];

    let layout_create_info =
        PipelineDescriptorSetLayoutCreateInfo::from_stages(&stages);

    let layout = PipelineLayout::new(
        device.clone(),
        layout_create_info
            .into_pipeline_layout_create_info(device.clone())
            .unwrap(),
    )
    .unwrap();

    let subpass = Subpass::from(shadow_pass.clone(), 0).unwrap();
    let resolution = SHADOWMAP_DIM as f32;
    let graphics_pipeline = GraphicsPipeline::new(
        device.clone(),
        None,
        GraphicsPipelineCreateInfo {
            stages: stages.into_iter().collect(),
            vertex_input_state: Some(vertex_input_state),
            input_assembly_state: Some(InputAssemblyState::default()),
            viewport_state: Some(ViewportState {
                viewports: [Viewport {
                    offset: [0.0, 0.0],
                    // we love russy
                    // extent: [window_size.width as f32, (window_size.height as i64) as f32],
                    extent: [resolution, resolution],
                    depth_range: 0.0..=1.0,
                }]
                .into_iter()
                .collect(),
                ..Default::default()
            }),
            rasterization_state: Some(RasterizationState {
                cull_mode: CullMode::None, // troll
                front_face: FrontFace::CounterClockwise,
                // rasterizer_discard_enable: true, // enable discard as we only need the depth
                ..Default::default()
            }),
            depth_stencil_state: Some(DepthStencilState {
                depth: Some(DepthState::reverse()),
                ..Default::default()
            }),
            subpass: Some(subpass.into()),
            multisample_state: Some(MultisampleState::default()),
            ..GraphicsPipelineCreateInfo::layout(layout)
        },
    )
    .unwrap();

    let depth_buffer = ImageView::new_default(
        Image::new(
            memory_allocator.clone(),
            ImageCreateInfo {
                image_type: ImageType::Dim2d,
                format: Format::D32_SFLOAT,
                extent: [SHADOWMAP_DIM, SHADOWMAP_DIM, 1],
                usage: ImageUsage::DEPTH_STENCIL_ATTACHMENT | ImageUsage::SAMPLED,
                ..Default::default()
            },
            AllocationCreateInfo::default(),
        )
        .unwrap(),
    )
    .unwrap();
    
    let shadow_fbo = Framebuffer::new(
        shadow_pass.clone(),
        FramebufferCreateInfo {
            attachments: vec![depth_buffer],
            ..Default::default()
        },
    )
    .unwrap();

    return (shadow_fbo, graphics_pipeline);
}

pub fn create_compute_pipeline(device: Arc<Device>, cs: EntryPoint) -> Arc<ComputePipeline> {
    let stage = PipelineShaderStageCreateInfo::new(cs);
    let layout = PipelineLayout::new(
        device.clone(),
        PipelineDescriptorSetLayoutCreateInfo::from_stages([&stage])
            .into_pipeline_layout_create_info(device.clone())
            .unwrap(),
    )
    .unwrap();

    let compute_pipeline = ComputePipeline::new(
        device.clone(),
        None,
        ComputePipelineCreateInfo::stage_layout(stage, layout),
    )
    .unwrap();

    return compute_pipeline;
}

pub fn initialize_vk_instance() -> Arc<Instance> {    
    let library = VulkanLibrary::new().unwrap();
    #[allow(unused_variables)]
    let required_extensions = library.supported_extensions();
    let mut instance_extensions = InstanceExtensions {
        khr_surface: true,
        ..InstanceExtensions::empty()
    };
    #[cfg(target_os = "windows")]
    {
        instance_extensions.khr_win32_surface = true;
    }
    #[cfg(unix)]
    {
        instance_extensions.khr_xlib_surface = required_extensions.khr_xlib_surface;
        instance_extensions.khr_wayland_surface = required_extensions.khr_wayland_surface;
    }
    
    let instance = Instance::new(
        library,
        InstanceCreateInfo {
            flags: InstanceCreateFlags::ENUMERATE_PORTABILITY,
            enabled_extensions: instance_extensions,
            ..Default::default()
        },
    )
    .unwrap();

    return instance;
}

pub fn toggle_fullscreen(window: &Window) {
    let current_mode = window.fullscreen();

    if current_mode.is_some() {
        window.set_fullscreen(None);
    } else {
        if let Some(primary_monitor) = window.primary_monitor() {
            window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(Some(primary_monitor))));
        }
    }
}