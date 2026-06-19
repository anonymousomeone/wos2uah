// goofy ahh custom vulkano renderer for imgui gui lib
// trolled from https://github.com/Tenebryo/imgui-vulkano-renderer

use foldhash::fast::RandomState;
use imgui::internal::RawWrapper;
use imgui::DrawCmd;
use imgui::DrawVert;
use imgui::FontConfig;
use imgui::FontSource;
use imgui::TextureId;
use vulkano::descriptor_set::DescriptorSet;
use vulkano::pipeline::graphics::color_blend::AttachmentBlend;
use vulkano::pipeline::graphics::color_blend::ColorBlendAttachmentState;
use vulkano::pipeline::graphics::depth_stencil::DepthStencilState;
use vulkano::pipeline::graphics::input_assembly::InputAssemblyState;
use vulkano::pipeline::graphics::multisample::MultisampleState;
use std::collections::HashSet;
use std::sync::Arc;
use std::usize;
use imgui::Context;
use imgui::Textures;
use vulkano::buffer::allocator::SubbufferAllocator;
use vulkano::buffer::allocator::SubbufferAllocatorCreateInfo;
use vulkano::buffer::Subbuffer;
use vulkano::command_buffer::PrimaryAutoCommandBuffer;
use vulkano::command_buffer::RenderPassBeginInfo;
use vulkano::command_buffer::SubpassBeginInfo;
use vulkano::command_buffer::SubpassEndInfo;
use vulkano::descriptor_set::allocator::StandardDescriptorSetAllocator;
use vulkano::descriptor_set::WriteDescriptorSet;
use vulkano::image::sampler::SamplerCreateInfo;
use vulkano::pipeline::graphics::viewport::Scissor;
use vulkano::pipeline::Pipeline;
use vulkano::render_pass::Framebuffer;
use vulkano::buffer::Buffer;
use vulkano::buffer::BufferCreateInfo;
use vulkano::buffer::BufferUsage;
use vulkano::command_buffer::allocator::StandardCommandBufferAllocator;
use vulkano::command_buffer::AutoCommandBufferBuilder;
use vulkano::command_buffer::CommandBufferUsage;
use vulkano::command_buffer::CopyBufferToImageInfo;
use vulkano::image::ImageCreateInfo;
use vulkano::image::ImageUsage;
use vulkano::image::view::ImageView;
use vulkano::image::Image;
use vulkano::memory::allocator::AllocationCreateInfo;
use vulkano::memory::allocator::MemoryTypeFilter;
use vulkano::memory::allocator::StandardMemoryAllocator;
use vulkano::pipeline::graphics::rasterization::RasterizationState;
use vulkano::render_pass::Subpass;
use vulkano::sync;
use vulkano::sync::GpuFuture;
use vulkano::buffer::BufferContents;
use vulkano::device::Device;
use vulkano::device::Queue;
use vulkano::format::Format;
use vulkano::pipeline::graphics::color_blend::ColorBlendState;
use vulkano::pipeline::graphics::vertex_input::Vertex as Vtx;
use vulkano::pipeline::graphics::vertex_input::VertexDefinition;
use vulkano::pipeline::graphics::viewport::Viewport;
use vulkano::pipeline::graphics::viewport::ViewportState;
use vulkano::pipeline::graphics::GraphicsPipelineCreateInfo;
use vulkano::pipeline::layout::PipelineDescriptorSetLayoutCreateInfo;
use vulkano::pipeline::DynamicState;
use vulkano::pipeline::GraphicsPipeline;
use vulkano::pipeline::PipelineLayout;
use vulkano::pipeline::PipelineShaderStageCreateInfo;
use vulkano::render_pass::RenderPass;
use vulkano::image::sampler::Sampler;
const FONT_DATA: &[u8] = include_bytes!("../../../../resources/font/Anonymous.ttf");
const FONT_SIZE: f32 = 12.0;
#[derive(BufferContents, Vtx, Debug, Clone, Copy)]
#[repr(C)]
struct Vertex {
    #[format(R32G32_SFLOAT)]
    pub pos: [f32; 2],
    #[format(R32G32_SFLOAT)]
    pub uv : [f32; 2],
    #[format(R32_UINT)]
    pub col: u32,
    // pub col: [u8; 4],
}

impl From<DrawVert> for Vertex {
    fn from(v : DrawVert) -> Vertex {
        unsafe{std::mem::transmute(v)}
    }
}

pub type Texture = (Arc<ImageView>, Arc<Sampler>);

pub struct ImGUIRenderer {
    render_pass: Arc<RenderPass>,
    pipeline: Arc<GraphicsPipeline>,
    textures: Textures<Texture>,
    font_texture: Texture,
    vrt_buffer_pool : SubbufferAllocator,
    idx_buffer_pool : SubbufferAllocator,
    dpi_scale: f32, // Track current DPI scale
}

impl ImGUIRenderer {
    /// Creates a new ImGUI renderer from an ImGUI `context` and a vulkan `device`
    pub fn new(
        context: &mut Context, 
        device: Arc<Device>, 
        queue: Arc<Queue>,
        format: Format,
        memory_allocator: Arc<StandardMemoryAllocator>, 
        command_allocator: Arc<StandardCommandBufferAllocator>,
        dpi_scale: f32, // Pass DPI scale
    ) -> ImGUIRenderer {
        context.set_renderer_name(String::from("goofy-vulkano"));

        let vs = super::shaders::vs::load(device.clone()).unwrap()
            .entry_point("main").unwrap();
        let fs = super::shaders::fs::load(device.clone()).unwrap()
            .entry_point("main").unwrap();

        let render_pass = vulkano::single_pass_renderpass!(
            device.clone(),
            attachments: {
                color: {
                    format: format,
                    samples: 1,
                    load_op: Load,
                    store_op: Store,
                },
                depth_stencil: {
                    format: Format::D32_SFLOAT,
                    samples: 1,
                    load_op: Clear,
                    store_op: DontCare,
                },
            },
            pass: {
                color: [color],
                depth_stencil: {depth_stencil},
            },
        ).unwrap();

        let subpass = Subpass::from(render_pass.clone(), 0).unwrap();

        let vertex_input_state = [Vertex::per_vertex()]
            .definition(&vs)
            .unwrap();

        let stages = [
            PipelineShaderStageCreateInfo::new(vs.clone()),
            PipelineShaderStageCreateInfo::new(fs.clone()),
        ];

        let layout = PipelineLayout::new(
            device.clone(),
            PipelineDescriptorSetLayoutCreateInfo::from_stages(&stages)
                .into_pipeline_layout_create_info(device.clone())
                .unwrap(),
        )
        .unwrap();

        #[allow(deprecated)] // todo: 🐟🐟🐟
        let mut color_blending = ColorBlendState::default();
            // .blend_alpha();

        color_blending.attachments = vec![
            ColorBlendAttachmentState {
                blend: Some(AttachmentBlend {
                    dst_color_blend_factor: vulkano::pipeline::graphics::color_blend::BlendFactor::OneMinusSrcAlpha,
                    src_color_blend_factor: vulkano::pipeline::graphics::color_blend::BlendFactor::SrcAlpha,
                    ..Default::default()
                }),
                ..Default::default()
            }
        ];

        let mut dyn_state: HashSet<DynamicState, RandomState> = HashSet::default();
        dyn_state.insert(DynamicState::Viewport);
        dyn_state.insert(DynamicState::Scissor);

        let stages = vec![
            PipelineShaderStageCreateInfo::new(vs.clone()),
            PipelineShaderStageCreateInfo::new(fs.clone()),
        ];

        let pipeline = GraphicsPipeline::new(device.clone(), None, 
        GraphicsPipelineCreateInfo {
                vertex_input_state: Some(vertex_input_state),
                input_assembly_state: Some(InputAssemblyState::default()),
                color_blend_state: Some(color_blending),
                viewport_state: Some(ViewportState {
                    viewports: [Viewport::default()]
                    .into_iter()
                    .collect(),
                    ..Default::default()
                }),
                dynamic_state: dyn_state,
                subpass: Some(subpass.into()),
                rasterization_state: Some(RasterizationState::default()),
                stages: stages.into(),
                multisample_state: Some(MultisampleState::default()),
                depth_stencil_state: Some(DepthStencilState {
                    depth: None,
                    ..Default::default()
                }),
                ..GraphicsPipelineCreateInfo::layout(layout)
            }
        ).unwrap();

        let textures = Textures::new();
        let fonts = context.fonts();
        fonts.clear(); // Remove previous fonts if any
        let _font_id = fonts.add_font(&[
            FontSource::TtfData {
                data: FONT_DATA,
                size_pixels: FONT_SIZE * dpi_scale,
                config: Some(FontConfig {
                    oversample_h: 3,
                    oversample_v: 1,
                    pixel_snap_h: true,
                    ..Default::default()
                }),
            }
        ]);
        let font_texture = Self::upload_font_texture(context.fonts(), device.clone(), queue.clone(), memory_allocator.clone(), command_allocator);

        let vrt_buffer_pool = SubbufferAllocator::new(
            memory_allocator.clone(),
            SubbufferAllocatorCreateInfo {
                buffer_usage: BufferUsage::TRANSFER_SRC | BufferUsage::VERTEX_BUFFER,
                memory_type_filter: MemoryTypeFilter::PREFER_HOST
                    | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
                ..Default::default()
            },
        );
        
        let idx_buffer_pool = SubbufferAllocator::new(
            memory_allocator.clone(),
            SubbufferAllocatorCreateInfo {
                buffer_usage: BufferUsage::TRANSFER_SRC | BufferUsage::INDEX_BUFFER,
                memory_type_filter: MemoryTypeFilter::PREFER_HOST
                    | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
                ..Default::default()
            },
        );

        ImGUIRenderer { 
            render_pass,
            pipeline,
            textures,
            font_texture,
            vrt_buffer_pool,
            idx_buffer_pool,
            dpi_scale,
        }
    }

    fn upload_font_texture(
        fonts: &mut imgui::FontAtlas,
        device : Arc<Device>,
        queue : Arc<Queue>,
        memory_allocator: Arc<StandardMemoryAllocator>,
        command_allocator: Arc<StandardCommandBufferAllocator>,
    ) -> Texture {
        let texture = fonts.build_rgba32_texture();

        let image = Image::new(memory_allocator.clone(), 
            ImageCreateInfo {
                extent: [
                    texture.width,
                    texture.height,
                    1
                ],
                format: Format::R8G8B8A8_SRGB,
                usage: ImageUsage::SAMPLED | ImageUsage::TRANSFER_DST,

                ..Default::default()
            }, 
            AllocationCreateInfo::default()
        ).unwrap();

        let image_staging_buffer = Buffer::from_iter(
            memory_allocator.clone(),
            BufferCreateInfo {
                usage: BufferUsage::TRANSFER_SRC,
                ..Default::default()
            },
            AllocationCreateInfo {
                memory_type_filter: MemoryTypeFilter::HOST_SEQUENTIAL_WRITE
                    | MemoryTypeFilter::PREFER_HOST,
                ..Default::default()
            },
            texture.data.to_vec(),
        ).unwrap();

        let mut builder = AutoCommandBufferBuilder::primary(
            command_allocator,
            queue.queue_family_index(),
            CommandBufferUsage::OneTimeSubmit
        ).unwrap();

        builder
            .copy_buffer_to_image(CopyBufferToImageInfo::buffer_image(image_staging_buffer, image.clone()))
            .unwrap();

        // upload font data to the gpu
        let _ = sync::now(device.clone())
            .then_execute(queue.clone(), builder.build().unwrap())
            .unwrap()
            .then_signal_fence_and_flush()
            .unwrap()
            .wait(None); // todo: TROLL
        
        let sampler = Sampler::new(device.clone(), 
            SamplerCreateInfo::simple_repeat_linear()
        ).unwrap();

        // game theory
        fonts.tex_id = TextureId::from(usize::MAX - 1);

        let image_view = ImageView::new_default(image).unwrap();

        return (image_view, sampler);
    }

    pub fn draw(
        &mut self, 
        command_buffer_builder: &mut AutoCommandBufferBuilder<PrimaryAutoCommandBuffer>,
        descriptor_allocator: Arc<StandardDescriptorSetAllocator>,
        target: Arc<Framebuffer>,
        draw_data: &imgui::DrawData
    ) {
        let fb_width = draw_data.display_size[0] * draw_data.framebuffer_scale[0];
        let fb_height = draw_data.display_size[1] * draw_data.framebuffer_scale[1];
        if !(fb_width > 0.0 && fb_height > 0.0) {
            return;
        }
        let left = draw_data.display_pos[0];
        let right = draw_data.display_pos[0] + draw_data.display_size[0];
        let top = draw_data.display_pos[1];
        let bottom = draw_data.display_pos[1] + draw_data.display_size[1];

        // imgui nukes itself if you call draw_data.draw_lists() when theres nothing in the list
        if draw_data.draw_lists_count() == 0 {
            return;
        }

        let pc = super::shaders::vs::VertPC {
            matrix : [
                [(2.0 / (right - left)), 0.0, 0.0, 0.0],
                [0.0, (2.0 / (bottom - top)), 0.0, 0.0],
                [0.0, 0.0, -1.0, 0.0],
                [
                    (right + left) / (left - right),
                    (top + bottom) / (top - bottom),
                    0.0,
                    1.0,
                ],
            ]
        };

        let dims = target.extent();

        let clip_off = draw_data.display_pos;
        let clip_scale = draw_data.framebuffer_scale;

        command_buffer_builder
            .begin_render_pass(
                RenderPassBeginInfo {
                    clear_values: vec![
                        None, 
                        Some(vulkano::format::ClearValue::Depth(1f32)),
                    ],
                    render_pass: self.render_pass.clone(),
                    ..RenderPassBeginInfo::framebuffer(target.clone())
                }, SubpassBeginInfo::default()
            ).unwrap();

        for draw_list in draw_data.draw_lists() {
            let verticies = draw_list.vtx_buffer().iter().map(|&v| Vertex::from(v)).collect::<Vec<Vertex>>();
            let indicies = draw_list.idx_buffer();

            let vertex_buffer: Subbuffer<[Vertex]> = self.vrt_buffer_pool.allocate_slice(verticies.len().try_into().unwrap()).unwrap();
            let index_buffer: Subbuffer<[u16]>  = self.idx_buffer_pool.allocate_slice(indicies.len().try_into().unwrap()).unwrap();

            vertex_buffer.write().unwrap().copy_from_slice(&verticies);
            index_buffer.write().unwrap().copy_from_slice(indicies);

            for command in draw_list.commands() {
                match command {
                    DrawCmd::Elements { count, cmd_params: params } => {
                        let clip_rect = [
                            (params.clip_rect[0] - clip_off[0]) * clip_scale[0],
                            (params.clip_rect[1] - clip_off[1]) * clip_scale[1],
                            (params.clip_rect[2] - clip_off[0]) * clip_scale[0],
                            (params.clip_rect[3] - clip_off[1]) * clip_scale[1],
                        ];

                        if clip_rect[0] < fb_width
                            && clip_rect[1] < fb_height
                            && clip_rect[2] >= 0.0
                            && clip_rect[3] >= 0.0 
                        {
                            let tex = self.lookup_texture(params.texture_id);

                            let layout = &self.pipeline.layout().set_layouts()[0];
                            let set = DescriptorSet::new(
                                descriptor_allocator.clone(),
                                layout.clone(),
                                [
                                    WriteDescriptorSet::image_view_sampler(0, tex.0, tex.1),
                                ],
                                []
                            ).unwrap();

                            command_buffer_builder
                                .bind_pipeline_graphics(self.pipeline.clone()).unwrap()
                                .bind_vertex_buffers(0, vertex_buffer.clone()).unwrap()
                                .set_scissor(0, vec![Scissor {
                                    offset: [
                                        f32::max(0.0, clip_rect[0]).floor() as u32,
                                        f32::max(0.0, clip_rect[1]).floor() as u32
                                    ],
                                    extent: [
                                        (clip_rect[2] - clip_rect[0]).abs().ceil() as u32,
                                        (clip_rect[3] - clip_rect[1]).abs().ceil() as u32
                                    ],
                                }].into()).unwrap()
                                .set_viewport(0, vec![Viewport {
                                    offset: [0.0, 0.0],
                                    extent: [dims[0] as f32, dims[1] as f32],
                                    depth_range: 0.0 ..= 1.0
                                }].into()).unwrap()
                                .push_constants(self.pipeline.layout().clone(), 0, pc).unwrap()
                                .bind_descriptor_sets(self.pipeline.bind_point(), self.pipeline.layout().clone(), 0, set).unwrap()
                                .bind_index_buffer(index_buffer.clone()).unwrap();

                            unsafe {
                                command_buffer_builder.draw_indexed(
                                    count.try_into().unwrap(),
                                    1,
                                    params.idx_offset.try_into().unwrap(),
                                    0,
                                    0
                                ).unwrap();
                            };
                        }
                    },
                    DrawCmd::ResetRenderState => (), // TODO
                    DrawCmd::RawCallback { callback, raw_cmd } => unsafe {
                        callback(draw_list.raw(), raw_cmd)
                    },
                }
            }
        }

        command_buffer_builder.end_render_pass(SubpassEndInfo::default()).unwrap();

    }

    pub fn textures(&mut self) -> &mut Textures<Texture> {
        &mut self.textures
    }

    pub fn reload_font_texture(
        &mut self,
        ctx: &mut imgui::Context,
        device : Arc<Device>,
        queue : Arc<Queue>,
        memory_allocator: Arc<StandardMemoryAllocator>,
        command_allocator: Arc<StandardCommandBufferAllocator>,
        dpi_scale: f32,
    ) {
        self.dpi_scale = dpi_scale;
        let fonts = ctx.fonts();
        fonts.clear();
        fonts.add_font(&[
            FontSource::TtfData {
                data: FONT_DATA,
                size_pixels: FONT_SIZE * dpi_scale,
                config: Some(FontConfig {
                    oversample_h: 3,
                    oversample_v: 1,
                    pixel_snap_h: true,
                    ..Default::default()
                }),
            }
        ]);
        self.font_texture = Self::upload_font_texture(fonts, device, queue, memory_allocator, command_allocator);
    }

    pub fn register_texture(
        &mut self,
        device: Arc<Device>,
        queue: Arc<Queue>,
        memory_allocator: Arc<StandardMemoryAllocator>,
        command_allocator: Arc<StandardCommandBufferAllocator>,
        pixels: &[u8],
        size: [u32; 2],
    ) -> TextureId {
        let image = Image::new(
            memory_allocator.clone(),
            ImageCreateInfo {
                extent: [size[0], size[1], 1],
                format: Format::R8G8B8A8_SRGB,
                usage: ImageUsage::SAMPLED | ImageUsage::TRANSFER_DST,
                ..Default::default()
            },
            AllocationCreateInfo::default(),
        ).unwrap();

        let staging = Buffer::from_iter(
            memory_allocator.clone(),
            BufferCreateInfo { usage: BufferUsage::TRANSFER_SRC, ..Default::default() },
            AllocationCreateInfo { memory_type_filter: MemoryTypeFilter::PREFER_HOST | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE, ..Default::default() },
            pixels.to_vec(),
        ).unwrap();

        let mut builder = AutoCommandBufferBuilder::primary(
            command_allocator.clone(),
            queue.queue_family_index(),
            CommandBufferUsage::OneTimeSubmit
        ).unwrap();
        builder.copy_buffer_to_image(CopyBufferToImageInfo::buffer_image(staging, image.clone())).unwrap();

        let _ = sync::now(device.clone())
            .then_execute(queue.clone(), builder.build().unwrap())
            .unwrap()
            .then_signal_fence_and_flush()
            .unwrap()
            .wait(None);

        let sampler = Sampler::new(device.clone(), SamplerCreateInfo::simple_repeat_linear()).unwrap();
        let view = ImageView::new_default(image).unwrap();
        let texture = (view, sampler);
        self.textures.insert(texture)
    }

    fn lookup_texture(&self, texture_id: TextureId) -> Texture {
        if texture_id.id() == usize::MAX - 1 {
            return self.font_texture.clone()
        } else if let Some(texture) = self.textures.get(texture_id) {
            return texture.clone();
        } else {
            panic!("never cook 💔");
        }
    }
}