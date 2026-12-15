//! Yörünge kamerası

use glam::{Mat4, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// Y ekseni etrafında açı (0 = oyuncuya önden bakar)
    pub yaw: f32,
    /// Yukarı/aşağı açı (+ = yukarıdan bakar)
    pub pitch: f32,
    /// Hedefe uzaklık
    pub dist: f32,
    /// Dikey görüş açısı (radyan)
    pub fov: f32,
    pub target: Vec3,
}

impl Default for Camera {
    fn default() -> Self {
        Self { yaw: 0.5, pitch: 0.12, dist: 80.0, fov: 28f32.to_radians(), target: Vec3::new(0.0, 16.0, 0.0) }
    }
}

impl Camera {
    pub const MIN_DIST: f32 = 40.0;
    pub const MAX_DIST: f32 = 180.0;

    pub fn eye(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        self.target + Vec3::new(sy * cp, sp, cy * cp) * self.dist
    }

    pub fn view(&self) -> Mat4 {
        Mat4::look_at_rh(self.eye(), self.target, Vec3::Y)
    }

    pub fn proj(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_rh(self.fov, aspect, 1.0, 1000.0)
    }

    /// Fare sürüklemesi (piksel) ile döndür
    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * 0.01;
        self.pitch = (self.pitch + dy * 0.01).clamp(-1.4, 1.4);
    }

    /// Tekerlek: pozitif = uzaklaş
    pub fn zoom(&mut self, delta: f32) {
        self.dist = (self.dist * (1.0 + delta * 0.0015)).clamp(Self::MIN_DIST, Self::MAX_DIST);
    }
}
