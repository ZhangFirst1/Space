use godot::classes::{
    Area2D, IArea2D, Input, Marker2D, Node2D, PackedScene,
};
use godot::prelude::*;

use crate::bullet::Bullet;

// 为 Player 生成与 Godot 类型系统集成所需的代码
#[derive(GodotClass)]
// 声明 Player 在 Godot 中以 Area2D 为基类。
#[class(base = Area2D)]
pub struct Player {
    #[export]
    speed: f32,             // 每秒移动多少个二维坐标单位

    speed_boost_remaining: f64,

    #[export]
    screen_margin: f32,     // 玩家中心距离视口边缘保留多少单位

    #[export]
    bullet_scene: Option<Gd<PackedScene>>,      // 子弹

    #[export]
    wingman_scene: Option<Gd<PackedScene>>,     // 僚机

    wingmen_remaining: f64,

    #[export]
    shoot_interval: f64,

    shoot_cooldown: f64,

    has_crashed: bool,      // 是否碰撞

    base: Base<Area2D>,     // 访问引擎基类对象所需的包装字段
}

// #[godot_api] 让绑定宏处理这些引擎回调，使 Godot 能在对应时机调用 Rust 方法
#[godot_api]
impl IArea2D for Player {
    // 初始化函数，参数 base 由绑定提供
    fn init(base: Base<Area2D>) -> Self {
        Self {
            speed: 400.0,
            speed_boost_remaining: 0.0,
            screen_margin: 32.0,
            bullet_scene: None,
            shoot_interval: 0.2,
            wingman_scene: None,
            wingmen_remaining: 0.0,
            shoot_cooldown: 0.0,
            has_crashed: false,
            base,
        }
    }

    // ready 对应 Godot 的 _ready()：节点进入场景树，且子节点准备好之后执行
    fn ready(&mut self) {
        godot_print!("Player ready!");

        // Gd<Player>：指向当前玩家节点的 Godot 句柄，用作回调接收者。
        let player = self.to_gd();
        // clone 复制的是句柄，不是节点；upcast 消耗传给它的句柄，所以先 clone()，以便保留原来的 Gd<Player>
        // upcast 用基类类型访问同一个节点
        let area = player.clone().upcast::<Area2D>();

        // 从 Area2D 取得内置信号，把它接到 Player 的 Rust 方法上。
        area.signals()
            .area_entered()
            .connect_other(&player, Self::on_meteor_entered);
    }

    // 对应 Godot 的 _physics_process()
    fn physics_process(&mut self, delta: f64) {
        if self.wingmen_remaining > 0.0 {
            self.wingmen_remaining = (self.wingmen_remaining - delta).max(0.0);

            if self.wingmen_remaining <= 0.0 {
                self.clear_wingmen();
                godot_print!("Wingmen boost expired.");
            }
        }

        // 获取引擎已有的 Input 单例句柄
        let input = Input::singleton();

        let direction = input.get_vector(
            "move_left",
            "move_right",
            "move_up",
            "move_down",
        );

        self.speed_boost_remaining = (self.speed_boost_remaining - delta).max(0.0);
        let multiplier = if self.speed_boost_remaining > 0.0 {
            1.5
        } else {
            1.0
        };

        let effective_speed = self.speed * multiplier;
        let displacement = direction * effective_speed * delta as f32;
        let mut position = self.base().get_position() + displacement;

        // 获取边界范围
        let viewport_rect = self.base().get_viewport_rect();
        let min = viewport_rect.position;
        let max = min + viewport_rect.size;

        // 将留白限制在视口半尺寸内，避免极小窗口导致 clamp 范围无效。
        let horizontal_margin = if self.wingmen_remaining > 0.0 {
            self.screen_margin.max(64.0)
        } else {
            self.screen_margin
        };

        let margin_x = horizontal_margin.max(0.0).min(viewport_rect.size.x * 0.5);
        let margin_y = self.screen_margin.max(0.0).min(viewport_rect.size.y * 0.5);

        position.x = position.x.clamp(
            min.x + margin_x,
            max.x - margin_x,
        );

        position.y = position.y.clamp(
            min.y + margin_y,
            max.y - margin_y,
        );

        // 将计算结果真正写回 Godot 节点, base_mut()：可变访问基类
        self.base_mut().set_position(position);

        self.shoot_cooldown = (self.shoot_cooldown - delta).max(0.0);

        if input.is_action_pressed("shoot") && self.shoot_cooldown <= 0.0 {
            self.fire_bullet();
            self.shoot_cooldown = self.shoot_interval.max(0.05);
        }
    }
}

#[godot_api]
impl Player {
    #[signal]
    // 它声明一个没有参数的信号
    pub fn crashed();

    // 在指定全局位置创建一颗子弹
    fn spawn_bullet_at(&mut self, world_position: Vector2) {
        let Some(scene) = self.bullet_scene.as_ref() else {
            return;
        };

        let mut container = self.base().get_node_as::<Node2D>("../Bullets");

        let node = scene.instantiate().expect("子弹场景实例化失败");

        let mut bullet = node.cast::<Bullet>();
        let spawn_position = container.to_local(world_position);
        bullet.set_position(spawn_position);
        container.add_child(&bullet);
    }

    // 决定这一轮有哪些枪口需要发射
    fn fire_bullet(&mut self) {
        let muzzle = self.base().get_node_as::<Marker2D>("Muzzle");

        self.spawn_bullet_at(muzzle.get_global_position());

        if self.wingmen_remaining <= 0.0 {
            return;
        }

        let container = self.base().get_node_as::<Node2D>("Wingmen");

        for node in container.get_children().iter_shared() {
            let wingman = node.cast::<Node2D>();
            let muzzle = wingman.get_node_as::<Marker2D>("Muzzle");
            self.spawn_bullet_at(muzzle.get_global_position());
        }
    }

    // _area 是进入玩家检测范围的 Area2D；当前不需要读取它的属性
    fn on_meteor_entered(&mut self, area: Gd<Area2D>) {
        if self.has_crashed || area.is_queued_for_deletion() {
            return;
        }

        self.has_crashed = true;
        // 只停止玩家的 physics_process；原来的输入读取和位移都在里面
        self.base_mut().set_physics_process(false);

        // 发出信号，通知已经连接的接收者
        self.signals().crashed().emit();
    }

    pub fn apply_speed_boost(&mut self) -> bool {
        if self.has_crashed {
            return false;
        }

        self.speed_boost_remaining = 8.0;

        godot_print!("Speed boost: 8 seconds!");

        true
    }

    fn clear_wingmen(&mut self) {
        let mut container = self.base().get_node_as::<Node2D>("Wingmen");

        for mut wingman in container.get_children().iter_shared() {
            container.remove_child(&wingman);
            wingman.queue_free();
        }
    }

    // 生成僚机
    pub fn apply_wingmen_boost(&mut self) -> bool {
        if self.has_crashed {
            return false;
        }

        // 复制资源句柄，不是复制场景实例。它让后面修改 Player 时，不必一直借用 Player 中的资源字段
        let Some(scene) = self.wingman_scene.clone() else {
            godot_error!("Player: 请配置 Wingman Scene");
            return false;
        };

        if self.wingmen_remaining <= 0.0 {
            self.clear_wingmen();

            let mut container = self.base().get_node_as::<Node2D>("Wingmen");

            let offsets = [
                Vector2::new(-46.0, 8.0),
                Vector2::new(46.0, 8.0),
            ];

            for offset in offsets {
                let node = scene.instantiate().expect("僚机场景实例化失败");

                let mut wingman = node.cast::<Node2D>();
                wingman.set_position(offset);
                container.add_child(&wingman);
            }
        }

        self.wingmen_remaining = 12.0;
        godot_print!("Wingmen boost: 12 seconds!");

        true
    }
}