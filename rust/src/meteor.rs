use godot::classes::{Area2D, IArea2D};
use godot::prelude::*;

#[derive(GodotClass)]
#[class(base = Area2D)]
pub struct Meteor {
    #[export]
    speed: f32,

    base: Base<Area2D>,
}

#[godot_api]
impl IArea2D for Meteor {
    fn init(base: Base<Area2D>) -> Self {
        Self {
            speed: 180.0,
            base,
        }
    }

    fn physics_process(&mut self, delta: f64) {
        let mut position = self.base().get_position();
        position.y += self.speed * delta as f32;

        let viewport = self.base().get_viewport_rect();
        let bottom = viewport.position.y + viewport.size.y;

        // 多走 64 个单位再清理，避免陨石还露在屏幕里就消失。
        if position.y > bottom + 64.0 {
            // 请求 Godot 在当前帧结束时删除节点
            self.base_mut().queue_free();
            return;
        }

        self.base_mut().set_position(position);
    }
}