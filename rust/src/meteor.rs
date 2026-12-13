use godot::classes::{Area2D, IArea2D};
use godot::prelude::*;

#[derive(GodotClass)]
#[class(base = Area2D)]
pub struct Meteor {
    #[export]
    speed: f32,

    // queue_free() 是延迟删除，调用之后节点不会立刻消失，所以要用布尔状态防止同一帧内重复处理
    is_destroyed: bool,

    base: Base<Area2D>,
}

#[godot_api]
impl IArea2D for Meteor {
    fn init(base: Base<Area2D>) -> Self {
        Self {
            speed: 180.0,
            is_destroyed: false,
            base,
        }
    }

    fn physics_process(&mut self, delta: f64) {
        if self.is_destroyed {
            return;
        }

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

#[godot_api]
impl Meteor {
    // 信号带有位置参数
    #[signal]
    pub fn destroyed(world_position: Vector2);

    pub fn configure_speed(&mut self, speed: f32) {
        self.speed = speed;
    }

    pub fn destroy_from_bullet(&mut self) {
        if self.is_destroyed || self.base().is_queued_for_deletion() || !self.base().is_physics_processing() {
            return;
        }

        self.is_destroyed = true;

        let world_position = self.base().get_global_position();

        self.base_mut().queue_free();
        self.signals().destroyed().emit(world_position);
    }
}