use godot::classes::{Area2D, IArea2D};
use godot::prelude::*;

use crate::meteor::Meteor;

#[derive(GodotClass)]
#[class(base = Area2D)]
pub struct Bullet {
    #[export]
    speed: f32,

    is_spent: bool,

    base: Base<Area2D>,
}

#[godot_api]
impl IArea2D for Bullet {
    fn init(base: Base<Area2D>) -> Self {
        Self {
            speed: 700.0,
            is_spent: false,
            base,
        }
    }

    fn ready(&mut self) {
        let bullet = self.to_gd();
        let area = bullet.clone().upcast::<Area2D>();

        area.signals()
            .area_entered()
            .connect_other(&bullet, Self::on_area_entered);
    }

    fn physics_process(&mut self, delta: f64) {
        if self.is_spent {
            return;
        }

        let mut position = self.base().get_position();

        position.y -= self.speed * delta as f32;

        let top = self.base().get_viewport_rect().position.y;

        if position.y < top - 64.0 {
            self.base_mut().queue_free();
            return;
        }

        self.base_mut().set_position(position);
    }
}

impl Bullet {
    fn on_area_entered(&mut self, area: Gd<Area2D>) {
        if self.is_spent
            || self.base().is_queued_for_deletion()
            || !self.base().is_physics_processing()
        {
            return;
        }

        if area.is_queued_for_deletion() {
            return;
        }

        // 如果对方是meteor继续处理，否则直接return
        let Ok(mut meteor) = area.try_cast::<Meteor>() else {
            return;
        };

        self.is_spent = true;
        self.base_mut().queue_free();

        // 取得陨石对应的 Rust 实例的可变访问，然后调用它的击碎方法
        // 返回一个可变借用守卫，让你可以访问 Meteor 的字段和普通 Rust 方法
        meteor.bind_mut().destroy_from_bullet();
    }
}