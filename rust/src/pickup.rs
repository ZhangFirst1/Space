use godot::classes::{Area2D, IArea2D, Label};
use godot::prelude::*;

use crate::player::Player;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickupKind {
    Speed,
    Wingmen,
}

#[derive(GodotClass)]
#[class(base = Area2D)]
pub struct Pickup {
    #[export]
    fall_speed: f32,

    collected: bool,
    kind: PickupKind,

    base: Base<Area2D>,
}

#[godot_api]
impl IArea2D for Pickup {
    fn init(base: Base<Area2D>) -> Self {
        Self {
            fall_speed: 100.0,
            collected: false,
            kind: PickupKind::Speed,
            base,
        }
    }

    fn ready(&mut self) {
        let text = match self.kind {
            PickupKind::Speed => "S",
            PickupKind::Wingmen => "W",
        };

        let mut label = self.base().get_node_as::<Label>("Label");
        label.set_text(text);

        let pickup = self.to_gd();
        let area = pickup.clone().upcast::<Area2D>();

        area.signals()
            .area_entered()
            .connect_other(&pickup, Self::on_area_entered);
    }

    fn physics_process(&mut self, delta: f64) {
        if self.collected {
            return;
        }

        let mut position = self.base().get_position();

        position.y += self.fall_speed * delta as f32;

        let viewport = self.base().get_viewport_rect();
        let bottom = viewport.position.y + viewport.size.y;

        if position.y > bottom + 64.0 {
            self.base_mut().queue_free();
            return;
        }

        self.base_mut().set_position(position);
    }
}

impl Pickup {
    fn on_area_entered(&mut self, area: Gd<Area2D>) {
        if self.collected
            || self.base().is_queued_for_deletion()
            || !self.base().is_physics_processing()
        {
            return;
        }

        if area.is_queued_for_deletion() {
            return;
        }

        let Ok(mut player) = area.try_cast::<Player>() else {
            return;
        };

        let applied = {
            let mut player_state = player.bind_mut();

            // 花括号限制了可变借用的范围：效果应用完成后，player_state 被释放，再继续处理道具本身
            match self.kind {
                PickupKind::Speed => player_state.apply_speed_boost(),
                PickupKind::Wingmen => player_state.apply_wingmen_boost(),
            }
        };

        if !applied {
            return;
        }

        self.collected = true;
        self.base_mut().queue_free();
    }

    pub fn configure_kind(&mut self, kind: PickupKind) {
        self.kind = kind;
    }
}