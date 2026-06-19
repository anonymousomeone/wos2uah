use glam::{Mat4, Quat, Vec3};

pub struct Camera {
    pub position: Vec3,
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Camera {
    /// Creates a new camera 
    pub fn new() -> Camera {
        Camera {
            position: Vec3::default(),
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            fov: std::f32::consts::FRAC_PI_2,
        }
    }
    
    pub fn translate(&mut self, translation: Vec3) {
        self.position += translation;
    }
    
    pub fn get_view_matrix(&self) -> Mat4 {
        let pitch_rotation: Quat = Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), self.pitch);
        let yaw_rotation: Quat = Quat::from_axis_angle(Vec3::new(0.0, -1.0, 0.0), self.yaw);

        let rotation_mat = Mat4::from_quat(yaw_rotation) * Mat4::from_quat(pitch_rotation);

        let camera_translation = Mat4::IDENTITY * Mat4::from_translation(self.position);
        
        return (camera_translation * rotation_mat).inverse();
    }

    pub fn get_proj_matrix(&self, aspect_ratio: f32) -> Mat4 {
        Mat4::perspective_rh(
            self.fov,
            aspect_ratio,
            100.0,
            0.01,
        )
    }

    /// +Y = top of screen
    /// +X = right of screen
    pub fn pan(&mut self, delta_x: f32, delta_y: f32) {
        let sensitivity = 0.005;
        
        // Update pitch and yaw angles
        self.pitch = (self.pitch + delta_y * sensitivity)
            .clamp(-89.9f32.to_radians(), 89.9f32.to_radians());
        self.yaw = (self.yaw + delta_x * sensitivity) % (std::f32::consts::TAU);
    }
    /// Points the camera at the location `target`
    pub fn look_at(&mut self, target: Vec3, up: Vec3) {
        let view_matrix = Mat4::look_at_rh(self.position, target, up);
        let inverse = view_matrix.inverse();
        self.position = inverse.w_axis.truncate();
        let (angle_x, angle_y, angle_z) = inverse.to_euler(glam::EulerRot::XYZ);
        self.pitch = angle_x;
        self.yaw = angle_y;
        self.roll = angle_z;
    }

    pub fn move_in_direction(&mut self, direction: Vec3) {
        let move_speed = 5.0;
        let timestep = 1.0 / 60.0;
    
        let pitch_rotation: Quat = Quat::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), self.pitch);
        let yaw_rotation: Quat = Quat::from_axis_angle(Vec3::new(0.0, -1.0, 0.0), self.yaw);      

        let rotation = yaw_rotation * pitch_rotation;
        let move_vector = rotation.mul_vec3(direction) * move_speed * timestep;
        self.position += move_vector;
    }
}   