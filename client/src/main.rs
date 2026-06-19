use engine::graphics::model::Model;
use engine::app::App;
use engine::graphics::{Light, MaterialId, MeshId, Transform};
use engine::physics::ColliderBuilder;
use engine::{Icon, WindowAttributes};
use glam::{Quat, Vec3, Vec4};
use image::ImageReader;
use shared::{git::git_commit_hash, git::git_tainted, git::git_user_name};
use std::io::Cursor;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};
use std::mem::drop; // im a genius!
use tracing::info;
use engine::graphics::ui::helpers::{ImGuiStyleScope, Theme, ALL_THEMES};
use engine::pak::decode::PakView;
use image::EncodableLayout;
use tracy_client;
use rfd::{MessageDialog, MessageLevel};
use std::process::exit;
use discord_rich_presence::{activity, DiscordIpc};
static ASSET_PAK: OnceLock<PakView<'static>> = OnceLock::new();
mod rpc;
use rpc::{rich_presence_asset_for_user, init_rpc};
use crate::rpc::DISCORD_CLIENT;
use winit::{
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{Key, KeyCode, NamedKey},
};
mod net;

struct UiState {
    ambient_slider: f32,
    sun_position: Vec4,
    checkbox: bool,
    input_text: String,
    radio_selection: i32,
    theme: Theme,
}

struct GameState {
    paused: bool,
    ui_state: UiState,
    last_sent_text: String,
    pending_text_update: bool,
    last_discord_update: Instant,
    discord_start_timestamp: i64,
}

// #[tokio::main]
fn main() {
    #[cfg(debug_assertions)]
    unsafe { std::env::set_var("RUST_BACKTRACE", "1") }

    // Setup logging
    tracing::subscriber::set_global_default(
        tracing_subscriber::FmtSubscriber::builder()
            // .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
            .with_max_level(tracing::Level::DEBUG)
            .finish(),
    )
    .unwrap();
    tracy_client::Client::start();
    // tokio::spawn(async {
    thread::spawn(|| {
        init_rpc();
    });
    // });
    profiling::register_thread!("Main Thread");
    info!("Git commit hash: {}", git_commit_hash());
    info!("Built by: {}", git_user_name());
    info!("Git tainted: {}", git_tainted());

    let exe_path = std::env::current_exe().expect("Failed to get current exe path");
    let pak_path = exe_path.parent().unwrap().join("paks").join("main.pak");
    let pak_bytes = std::fs::read(&pak_path).expect("PAK file missing. Did you build?");
    let pak_bytes = Box::leak(pak_bytes.into_boxed_slice());
    let pak = match PakView::from_bytes(pak_bytes) {
        Ok(pak) => pak,
        Err(errmsg) => {
            MessageDialog::new()
                .set_level(MessageLevel::Error)
                .set_title("Error")
                .set_description(&format!("Invalid PAK file: {}", errmsg))
                .show();
            exit(1);
        }
    };

    if let Err(_) = ASSET_PAK.set(pak) {
        MessageDialog::new()
            .set_level(MessageLevel::Error)
            .set_title("Error")
            .set_description("PAK already set.")
            .show();
        exit(1);
    }

    info!("Hello, world from the client!");
    // net::connect_to_server();

    // MARK: Run app
    // Create a global object to store the game's state
    let state = GameState {
        paused: true,
        ui_state: UiState {
            ambient_slider: 0.02f32,
            sun_position: Vec4::new(10.0, 10.0, -10.0, 1.0),
            checkbox: false,
            input_text: String::new(),
            radio_selection: 0,
            theme: Theme::Midnight,
        },
        last_sent_text: String::new(),
        pending_text_update: false,
        last_discord_update: Instant::now(),
        discord_start_timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64,
    };
    let get_pak_file = |name: &str| {
        let pak = ASSET_PAK.get().expect("PAK not loaded");
        let entry = pak
            .entries
            .iter()
            .find(|e| pak.get_file_name(e).unwrap() == name)
            .unwrap_or_else(|| panic!("Asset not found in PAK: {}", name));
        PakView::decompress_data(entry, pak.get_compressed_data(entry).unwrap()).unwrap()
    };
    let ruper_bytes = get_pak_file("images/ruper.png");
    let img = image::ImageReader::with_format(Cursor::new(&ruper_bytes), image::ImageFormat::Png)
        .decode()
        .expect("file decoding error");
    let icon = Icon::from_rgba(img.as_bytes().to_vec(), 96, 96).unwrap();

    let attributes = WindowAttributes::default()
        .with_title("kittens of space :3")
        .with_window_icon(Some(icon));

    // Create the app and pass our game's state and the main loop callback
    let mut app = App::new(state, true, attributes, game_loop, game_resumed);

    // Setup event loop
    let event_loop = EventLoop::new().unwrap();
    event_loop.set_control_flow(winit::event_loop::ControlFlow::Poll);

    // Run app
    event_loop.run_app(&mut app).unwrap();

    if let Some(mut client) = DISCORD_CLIENT.lock().unwrap().take() {
        let _ = client.close();
    }
}

// MARK: Game init
fn game_resumed(app: &mut App<GameState>, _event_loop: &ActiveEventLoop) {
    let renderer = app.renderer.as_mut().unwrap();
    let physics_engine = &mut app.physics_engine;
    let world = &mut app.world;
    let pak = ASSET_PAK.get().expect("PAK not loaded");
    // TODO: redundant code, look up
    let get_pak_file = |name: &str| {
        let entry = pak
            .entries
            .iter()
            .find(|e| pak.get_file_name(e).unwrap() == name)
            .unwrap_or_else(|| panic!("Asset not found in PAK: {}", name));
        PakView::decompress_data(entry, pak.get_compressed_data(entry).unwrap()).unwrap()
    };

    let undefined_bytes = get_pak_file("images/undefined.png");
    let undefined_image = ImageReader::with_format(Cursor::new(&undefined_bytes), image::ImageFormat::Png)
        .decode()
        .unwrap();
    renderer.register_gui_texture(undefined_image.as_bytes(), [128, 128]);
    renderer
        .scene_manager
        .register_texture(undefined_image.as_bytes(), [128, 128]);
    renderer.scene_manager.register_material(Vec4::ZERO, 0.0, None, None, None, None, None);

    renderer.imgui_context.new_frame();
    renderer.render(world);


    let albedo_bytes = get_pak_file("images/pbr/fancy-diamond-metal_albedo.png");
    let metallic_bytes = get_pak_file("images/pbr/fancy-diamond-metal_metallic.png");
    let roughness_bytes = get_pak_file("images/pbr/fancy-diamond-metal_roughness.png");
    let normal_bytes = get_pak_file("images/pbr/fancy-diamond-metal_normal-ogl.png");
    let ao_bytes = get_pak_file("images/pbr/fancy-diamond-metal_ao.png");

    let albedo_image = ImageReader::with_format(Cursor::new(&albedo_bytes), image::ImageFormat::Png)
        .decode()
        .unwrap();
    let metallic_image = ImageReader::with_format(Cursor::new(&metallic_bytes), image::ImageFormat::Png)
        .decode()
        .unwrap();
    let roughness_image = ImageReader::with_format(Cursor::new(&roughness_bytes), image::ImageFormat::Png)
        .decode()
        .unwrap();
    let normal_image = ImageReader::with_format(Cursor::new(&normal_bytes), image::ImageFormat::Png)
        .decode()
        .unwrap();
    let ao_image = ImageReader::with_format(Cursor::new(&ao_bytes), image::ImageFormat::Png)
        .decode()
        .unwrap();
    // convert every image to RGBA8
    let albedo_image = albedo_image.to_rgba8();
    let metallic_image = metallic_image.to_rgba8();
    let roughness_image = roughness_image.to_rgba8();
    let normal_image = normal_image.to_rgba8();
    let ao_image = ao_image.to_rgba8();
    let albedo_id = renderer
        .scene_manager
        .register_texture(albedo_image.as_bytes(), [albedo_image.width(), albedo_image.height()]);
    println!("albedo id: {:?}", albedo_id);
    let metallic_id = renderer
        .scene_manager
        .register_texture(metallic_image.as_bytes(), [metallic_image.width(), metallic_image.height()]);
    println!("metallic id: {:?}", metallic_id);
    let roughness_id = renderer
        .scene_manager
        .register_texture(roughness_image.as_bytes(), [roughness_image.width(), roughness_image.height()]);
    println!("roughness id: {:?}", roughness_id);
    let normal_id = renderer
        .scene_manager
        .register_texture(normal_image.as_bytes(), [normal_image.width(), normal_image.height()]);
    println!("normal id: {:?}", normal_id);
    let ao_id = renderer
        .scene_manager
        .register_texture(ao_image.as_bytes(), [ao_image.width(), ao_image.height()]);

    let green_tile = renderer.scene_manager.register_material(
        Vec4::ONE,
        0.0,
        Some(albedo_id),
        Some(normal_id),
        Some(metallic_id),
        Some(roughness_id),
        Some(ao_id),
    );

    let floor_bytes = get_pak_file("images/conc.png");
    let floor_image = ImageReader::with_format(Cursor::new(&floor_bytes), image::ImageFormat::Png)
        .decode()
        .unwrap();
    let floor_id = renderer
        .scene_manager
        .register_texture(floor_image.as_bytes(), [floor_image.width(), floor_image.height()]);
    renderer.register_gui_texture(floor_image.as_bytes(), [floor_image.width(), floor_image.height()]);
    let _baseplate_material = renderer
        .scene_manager
        .register_material(Vec4::ONE, 128.0, Some(floor_id), None, None, None, None);
    let _cube_material = renderer
        .scene_manager
        .register_material(Vec4::ONE, 128.0, Some(floor_id), None, None, None, None);

    let cube_bytes = get_pak_file("models/cube.obj");
    let model = Model::from_bytes(&cube_bytes).unwrap();
    let mesh_id = renderer.scene_manager.register_model(model);
    let cube_transform = Transform {
        position: Vec3::new(0.0, 10.0, 0.0),
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };
    let collider = ColliderBuilder::cuboid(1.0, 1.0, 1.0).restitution(0.1).build();
    let handle = physics_engine.add_rigidbody(cube_transform.position, Some(cube_transform.rotation), collider, false);
    world.spawn((cube_transform, mesh_id, green_tile, handle));

    let baseplate_bytes = get_pak_file("models/plane.obj");
    let baseplate = Model::from_bytes(&baseplate_bytes).unwrap();
    let baseplate_id = renderer.scene_manager.register_model(baseplate);
    let baseplate_transform = Transform {
        position: Vec3::new(0.0, 0.0, 0.0),
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };

    let collider = ColliderBuilder::cuboid(100.0, 0.0, 100.0).build();
    let handle = physics_engine.add_rigidbody(baseplate_transform.position, Some(baseplate_transform.rotation), collider, true);
    world.spawn((baseplate_transform, baseplate_id, green_tile, handle));

    let vulkan_bytes = get_pak_file("models/Vulkan.obj");
    let vulkan = Model::from_bytes(&vulkan_bytes).unwrap();
    let vulkan_id = renderer.scene_manager.register_model(vulkan);
    let vulkan_transform = Transform {
        position: Vec3::new(0.0, 0.0, -5.0),
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };
    world.spawn((vulkan_transform, vulkan_id, green_tile));

    let sphere_bytes = get_pak_file("models/sphere.obj");
    let sphere = Model::from_bytes(&sphere_bytes).unwrap();
    let sphere_id = renderer.scene_manager.register_model(sphere);
    let sphere_transform = Transform {
        position: Vec3::new(0.0, 1.0, -2.5),
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };
    world.spawn((sphere_transform, sphere_id, green_tile));

    let music = get_pak_file("audio/No More (Remastered).mp3");
    let id = app.audio_manager.register_sound(music);

    let light = Light {
        color: Vec4::new(1.0, 0.0, 0.0, 2.0), // Red light
        shadow_casting: false,
    };
    let light_transform = Transform {
        position: Vec3::new(0.0, 2.5, 0.0),
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };
    world.spawn((light_transform, light));

    let sound = app.audio_manager.play_sound(id).unwrap();
    sound.set_volume(0.05);
    // this needs to get called because the sink gets dropped at the end of this function
    sound.detach();
}

#[profiling::function]
fn input_handling(ui: &mut imgui::Ui, app: &mut App<GameState>, dt: Duration) {
    let imgui_wants_mouse = ui.io().want_capture_mouse && app.imgui_enabled;
    let imgui_wants_keyboard = ui.io().want_capture_keyboard && app.imgui_enabled;
    let window = app.window.as_ref().unwrap();
    let renderer = app.renderer.as_mut().unwrap();
    {
        if !imgui_wants_keyboard {
            if app.input.key_pressed_logical(Key::Named(NamedKey::Escape)) {
                app.state.paused = !app.state.paused;
                app.imgui_enabled = !app.imgui_enabled;

                if app.state.paused {
                    let _ = window.set_cursor_grab(winit::window::CursorGrabMode::None);
                    window.set_cursor_visible(true);
                } else {
                    let _ = window.set_cursor_grab(winit::window::CursorGrabMode::Confined);
                    let _ = window.set_cursor_grab(winit::window::CursorGrabMode::Locked);
                    window.set_cursor_visible(false);
                }
            }

            let camera = &mut renderer.camera;

            let dt = dt.as_secs_f32();

            let speed = if app.input.key_held(KeyCode::ShiftLeft) {
                60.0 * dt
            } else {
                300.2 * dt
            };

            let mut movement = Vec3::ZERO;
            if app.input.key_held(KeyCode::KeyS) {
                movement += Vec3::Z;
            }
            if app.input.key_held(KeyCode::KeyD) {
                movement += Vec3::X;
            }
            if app.input.key_held(KeyCode::KeyR) {
                movement += Vec3::Y;
            }
            if app.input.key_held(KeyCode::KeyW) {
                movement += Vec3::NEG_Z;
            }
            if app.input.key_held(KeyCode::KeyA) {
                movement += Vec3::NEG_X;
            }
            if app.input.key_held(KeyCode::KeyF) {
                movement += Vec3::NEG_Y;
            }
            if movement != Vec3::ZERO {
                camera.move_in_direction(movement.normalize() * speed);
            }

            if app.input.key_pressed(KeyCode::KeyE) {
                print!(
                    "P: {:.2}, Y: {:.2}",
                    camera.pitch * (180.0 / std::f32::consts::PI),
                    camera.yaw * (180.0 / std::f32::consts::PI)
                );
                print!(" (P: {:.2}, Y: {:.2}); ", camera.pitch, camera.yaw);

                println!("{}", camera.position)
            }
        }

        if !imgui_wants_mouse {
            let camera = &mut renderer.camera;

            let (_, scroll_delta) = app.input.scroll_diff();
            camera.move_in_direction(Vec3::NEG_Z * scroll_delta * 8.0);

            if !app.state.paused {
                let (delta_x, delta_y) = app.input.mouse_diff();
                camera.pan(delta_x, -delta_y);
            }
        }

        if app.input.key_pressed(KeyCode::F11) {
            if let Some(window) = &app.window {
                engine::graphics::renderer::helpers::toggle_fullscreen(window);
            }
        }
    }
}

// MARK: Game Loop
#[profiling::function]
fn game_loop(app: &mut App<GameState>, event_loop: &ActiveEventLoop) {
    let delta_time = app.delta_time;

    if app.input.close_requested() {
        event_loop.exit();
        return;
    }
    if let Some(new_size) = app.input.window_resized() {
        if let Some(renderer) = &mut app.renderer {
            renderer.handle_resize(new_size);
        }
    }

    let app_ptr = app as *mut App<GameState>;
    let context = unsafe {
        let renderer = (*app_ptr).renderer.as_mut().unwrap();
        &mut renderer.imgui_context
    };

    let window = unsafe { (*app_ptr).window.as_ref().unwrap() };
    let window_size = window.inner_size();
    let scale_factor = window.scale_factor();

    let ui = context.new_frame();
    unsafe {
        input_handling(ui, &mut *app_ptr, delta_time);
    }
    let renderer = unsafe { (*app_ptr).renderer.as_mut().unwrap() };
    let world = &mut app.world;
    let physics_engine = &mut app.physics_engine;

    // MARK: UI
    {
        profiling::scope!("UI");
        let style = ImGuiStyleScope::new(&ui, Theme::try_from(app.state.ui_state.theme).unwrap());
        ui.window("amoug us")
            .size([300.0, 100.0], imgui::Condition::FirstUseEver)
            .build(|| {
                ui.text("Hello world!");
                // idk print the frametime and fps
                ui.text(format!(
                    "Frame time: {:.2}ms",
                    delta_time.as_secs_f32() * 1000.0
                ));
                #[cfg(not(debug_assertions))]
                ui.text("release mode :3");
                #[cfg(debug_assertions)]
                ui.text("debug mode :3");
                ui.text(format!("FPS: {:.2}", 1.0 / delta_time.as_secs_f32()));
                ui.text("こんにちは世界！");
                ui.text("This...is...imgui-rs!");
                ui.separator();
                let mouse_pos = ui.io().mouse_pos;
                ui.text(format!(
                    "Mouse Position: ({:.1},{:.1})",
                    mouse_pos[0], mouse_pos[1]
                ));

                let camera_pos = renderer.camera.position;
                ui.text(format!(
                    "Camera Position: ({:.3},{:.3},{:.3})",
                    camera_pos.x, camera_pos.y, camera_pos.z
                ));

                ui.text(format!(
                    "Window Size: {}x{}",
                    window_size.width, window_size.height
                ));
                ui.text(format!("Scale Factor: {}", scale_factor));

                ui.text("Input Testing:");

                if ui.button("pet the kitty cat") {
                    println!("meow meow");
                }

                if ui.button("spawn box") {
                    // wonderful!
                    let cube_transform = Transform {
                        position: Vec3::new(0.0, 10.0, 0.0),
                        rotation: Quat::IDENTITY,
                        scale: Vec3::ONE,
                    };
                    let collider = ColliderBuilder::cuboid(1.0, 1.0, 1.0).restitution(0.1).build();
                    let handle = physics_engine.add_rigidbody(cube_transform.position, Some(cube_transform.rotation), collider, false);
                    world.spawn((cube_transform, MeshId{id:0}, MaterialId{id:0}, handle));
                }

                let ui_text_changed = ui
                    .input_text("Input Text", &mut app.state.ui_state.input_text)
                    .build();

                // If text changed and is different from what was last sent to Discord
                if ui_text_changed && app.state.ui_state.input_text != app.state.last_sent_text {
                    app.state.pending_text_update = true;
                }

                if app.state.pending_text_update {
                    let now = Instant::now();
                    let time_since_last_update = now.duration_since(app.state.last_discord_update);

                    if time_since_last_update >= Duration::from_secs(1) {
                        if let Some(client) = DISCORD_CLIENT.lock().unwrap().as_mut() {
                            let _ = client.set_activity(
                                activity::Activity::new()
                                    .state(&format!(
                                        "wos 2 game engin {}",
                                        if git_tainted() { " (tainted)" } else { "" }
                                    ))
                                    .details(&format!(
                                        "{}, built by {}, hash {}",
                                        app.state.ui_state.input_text,
                                        git_user_name(),
                                        git_commit_hash()
                                    ))
                                    .assets(
                                        activity::Assets::new()
                                            .small_image(rich_presence_asset_for_user(git_user_name())),
                                    )
                                    .timestamps(
                                        activity::Timestamps::new()
                                            .start(app.state.discord_start_timestamp),
                                    ),
                            );
                            app.state.last_sent_text = app.state.ui_state.input_text.clone();
                            app.state.pending_text_update = false;
                            app.state.last_discord_update = now;
                        }
                    }
                }

                ui.checkbox("Checkbox", &mut app.state.ui_state.checkbox);

                ui.radio_button("Radio 1", &mut app.state.ui_state.radio_selection, 0);
                ui.same_line();
                ui.radio_button("Radio 2", &mut app.state.ui_state.radio_selection, 1);
                ui.same_line();
                ui.radio_button("Radio 3", &mut app.state.ui_state.radio_selection, 2);
                if let Some(_combo_token) = ui.begin_combo("Theme", &app.state.ui_state.theme.to_string()) {
                    for &theme in ALL_THEMES {
                        if ui
                            .selectable_config(&theme.to_string())
                            .selected(theme == app.state.ui_state.theme)
                            .build()
                        {
                            app.state.ui_state.theme = theme;
                        }
                    }
                }
                
                ui.separator();
                ui.text(format!("ImGui wants mouse: {}", ui.io().want_capture_mouse));
                ui.text(format!(
                    "ImGui wants keyboard: {}",
                    ui.io().want_capture_keyboard
                ));
            });
            
        // MARK: Renderer debug
        ui.window("Renderer")
            .size([300.0, 100.0], imgui::Condition::FirstUseEver)
            .build(|| {
            ui.slider("Ambient", 0.0, 1.0, &mut app.state.ui_state.ambient_slider);
            ui.separator();
            ui.slider("Sun X", -10.0, 10.0, &mut app.state.ui_state.sun_position.x);
            ui.slider("Sun Y", -10.0, 10.0, &mut app.state.ui_state.sun_position.y);
            ui.slider("Sun Z", -10.0, 10.0, &mut app.state.ui_state.sun_position.z);

            for (i, material) in renderer.scene_manager.materials.iter_mut().enumerate() {
                ui.separator();
                ui.text(format!("Material {}", i));
                ui.slider(
                &format!("Metallic##{}", i),
                0.0,
                1.0,
                &mut material.metallic,
                );
                ui.slider(
                &format!("Roughness##{}", i),
                0.0,
                1.0,
                &mut material.roughness,
                );
            }
        });
        // forcefully drop style
        drop(style);
        ui.end_frame_early();
    }

    renderer.scene_manager.ambient_light.w = app.state.ui_state.ambient_slider;
    renderer.scene_manager.sun_light.position = app.state.ui_state.sun_position;
}
