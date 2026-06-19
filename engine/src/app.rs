use std::sync::Arc;
use std::time::{Instant, Duration};
use std::thread;
use std::sync::mpsc;

use hecs::World;

use vulkano::instance::Instance;

use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;
use winit::window::WindowAttributes;
use winit::window::WindowId;

use crate::audio::AudioManager;
use crate::input::ImguiInput;
use crate::input::InputHelper;

use crate::graphics::renderer::renderer::Renderer;
use crate::graphics::renderer::helpers;
use crate::physics::PhysicsEngine;

#[allow(dead_code)]
pub struct App<T> {
    pub window: Option<Arc<Window>>,
    pub imgui_enabled: bool,
    pub renderer: Option<Renderer>,
    pub input: InputHelper,
    imgui_input: Option<ImguiInput>,
    pub audio_manager: AudioManager,
    pub physics_engine: PhysicsEngine,
    instance: Arc<Instance>,

    pub world: World,

    window_attributes: WindowAttributes,

    pub state: T,
    pub last_frame_time: Instant,
    pub last_refresh_poll: Instant,
    pub delta_time: Duration,
    target_frame_duration: Option<Duration>,
    pub refresh_rate_receiver: Option<mpsc::Receiver<Duration>>,
    main_loop_fn: fn(&mut App<T>, &ActiveEventLoop),
    game_resumed_fn: fn(&mut App<T>, &ActiveEventLoop),
}

#[allow(dead_code)]
impl<T> App<T> {
    pub fn new(
        state: T,
        imgui_enabled: bool,
        window_attributes: WindowAttributes,
        main_loop_fn: fn(&mut App<T>, &ActiveEventLoop),
        game_resumed_fn: fn(&mut App<T>, &ActiveEventLoop),
    ) -> Self {
        let instance = helpers::initialize_vk_instance();
        let input = InputHelper::new();
        let audio_manager = AudioManager::new();

        Self {
            window: None,
            imgui_enabled,
            renderer: None,
            input,
            imgui_input: None,
            audio_manager,
            physics_engine: PhysicsEngine::new(),
            instance,
            world: World::new(),
            window_attributes,
            state,
            last_frame_time: Instant::now(),
            last_refresh_poll: Instant::now(),
            delta_time: Duration::from_secs_f64(1.0 / 60.0),
            target_frame_duration: None,
            refresh_rate_receiver: None,
            main_loop_fn: main_loop_fn,
            game_resumed_fn: game_resumed_fn,
        }
    }
}

// aw hell na they put java in my russy
impl<T> ApplicationHandler for App<T> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window = Arc::new(
            event_loop
                .create_window(self.window_attributes.clone())
                .unwrap(),
        );
        let target_duration = window.current_monitor().and_then(|monitor| {
            let refresh_hz = monitor
                .video_modes()
                .find(|m| m.size() == window.inner_size())
                .or_else(|| monitor.video_modes().next())
                .map(|mode| mode.refresh_rate_millihertz() as f64 / 1000.0);
            refresh_hz.map(|hz| {
                if hz > 0.0 {
                    Duration::from_secs_f64(1.0 / hz)
                } else {
                    Duration::from_secs_f64(1.0 / 60.0)
                }
            })
        }).unwrap_or(Duration::from_secs_f64(1.0 / 60.0));
        self.target_frame_duration = Some(target_duration);
        let renderer = Renderer::new(window.clone(), self.instance.clone(), window.inner_size());

        self.window = Some(window.clone());
        self.renderer = Some(renderer);

        // start async refresh-rate polling thread once window is available
        let window_clone = window.clone();
        let (tx, rx) = mpsc::channel();
        self.refresh_rate_receiver = Some(rx);
        thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_secs(1));
                let new_target = window_clone.current_monitor().and_then(|monitor| {
                    let refresh_hz = monitor.video_modes()
                        .find(|m| m.size() == window_clone.inner_size())
                        .or_else(|| monitor.video_modes().next())
                        .map(|mode| mode.refresh_rate_millihertz() as f64 / 1000.0);
                    refresh_hz.map(|hz| if hz > 0.0 { Duration::from_secs_f64(1.0 / hz) } else { Duration::from_secs_f64(1.0 / 60.0) })
                }).unwrap_or(Duration::from_secs_f64(1.0 / 60.0));
                if tx.send(new_target).is_err() { break; }
            }
        });

        (self.game_resumed_fn)(self, event_loop);
    }

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, _cause: winit::event::StartCause) {
        self.input.step();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let should_render = self.input.process_window_event(&event);

        if should_render {
            profiling::scope!("loop_start");
            let frame_start_time = Instant::now();
            let time_since_last_frame = frame_start_time.duration_since(self.last_frame_time);
            self.delta_time = time_since_last_frame;

            // Apply any new async refresh-rate update
            if let Some(rx) = &self.refresh_rate_receiver {
                if let Ok(new_target) = rx.try_recv() {
                    self.target_frame_duration = Some(new_target);
                }
            }

            // imgui input handling
            let renderer = self.renderer.as_mut().unwrap();
            let context = &mut renderer.imgui_context;
            
            if self.imgui_input.is_none() {
                self.imgui_input = Some(ImguiInput::new(context));
            }
            
            let window = self.window.as_ref().unwrap();
            let window_size = window.inner_size();
            let scale_factor = window.scale_factor();
            
            {
                let io = context.io_mut();
                io.delta_time = time_since_last_frame.as_secs_f32();
                io.display_size = [window_size.width as f32, window_size.height as f32];
                io.display_framebuffer_scale = [scale_factor as f32, scale_factor as f32];

                let mut dpi_scale_changed: Option<f32> = None;
                if self.imgui_enabled {
                    if let Some(imgui_input) = &mut self.imgui_input {
                        for event in self.input.window_events() {
                            if let WindowEvent::ScaleFactorChanged { scale_factor, .. } = event {
                                dpi_scale_changed = Some(*scale_factor as f32);
                            }
                            imgui_input.handle_window_event(io, window, event);
                        }
                    }
                }
                if let Some(new_scale) = dpi_scale_changed {
                    renderer.reload_imgui_font_texture(new_scale);
                }
            }

            // Game Logic
            {
                profiling::scope!("game logic");
                (self.main_loop_fn)(self, event_loop);
            }
            
            // Physics
            {
                profiling::scope!("physics");
                self.physics_engine.step(&mut self.world, time_since_last_frame.as_secs_f32());
            }

            // Render
            {
                self.renderer.as_mut().unwrap().render(&mut self.world);
                if let Some(renderer) = &self.renderer {
                    if renderer.config.vendor_id == 0x10DE && renderer.config.present_mode == vulkano::swapchain::PresentMode::Fifo {
                        // NVIDIA patch
                        if let Some(target_duration) = self.target_frame_duration {
                            profiling::scope!("eepy time");
                            let frame_processing_time = Instant::now().duration_since(frame_start_time);
                            if frame_processing_time < target_duration {
                                let sleep_duration = target_duration - frame_processing_time;
                                thread::sleep(sleep_duration);
                            }
                        }
                    }
                }
            }
            self.last_frame_time = frame_start_time;
            profiling::finish_frame!();
        }

        if let Some(window) = self.window.as_ref() {
            window.request_redraw();
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _device_id: winit::event::DeviceId, event: winit::event::DeviceEvent) {
        self.input.process_device_event(&event);
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        // Input handling
        self.input.end_step();
    }
}