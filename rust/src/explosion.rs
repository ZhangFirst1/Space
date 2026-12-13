use godot::classes::{CpuParticles2D, ICpuParticles2D};
use godot::prelude::*;

#[derive(GodotClass)]
#[class(base = CpuParticles2D)]
pub struct Explosion {
    base: Base<CpuParticles2D>,
}

#[godot_api]
impl ICpuParticles2D for Explosion {
    fn init(base: Base<CpuParticles2D>) -> Self {
        Self { base }
    }

    fn ready(&mut self) {
        let explosion = self.to_gd();
        let particles = explosion.clone().upcast::<CpuParticles2D>();

        particles.signals().finished().connect_other(&explosion, Self::on_finished);

        // one_shot 表示只发射一轮粒子
        self.base_mut().set_one_shot(true);
        self.base_mut().restart();
        self.base_mut().set_emitting(true);
    }
}

impl Explosion {
    fn on_finished(&mut self) {
        self.base_mut().queue_free();
    }
}