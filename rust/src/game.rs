use godot::classes::{
    Control, INode2D, Input, Label, Node2D, PackedScene, Timer,
};
use godot::global::randf_range;
use godot::prelude::*;

use crate::meteor::Meteor;
use crate::player::Player;
use crate::explosion::Explosion;
use crate::pickup::{Pickup, PickupKind};


//
#[derive(Clone, Copy, PartialEq, Eq)]
enum GameState {
    Playing,
    GameOver,
    Restarting,
}

#[derive(GodotClass)]
#[class(base = Node2D)]
pub struct Game {
    #[export]
    // 在编辑器里指定一个可用于生成对象的蓝图类/模板
    // Option表示资源可能尚未指定，允许为空
    meteor_scene: Option<Gd<PackedScene>>,

    // 爆炸效果
    #[export]
    explosion_scene: Option<Gd<PackedScene>>,

    // 道具
    #[export]
    pickup_scene: Option<Gd<PackedScene>>,

    state: GameState,

    survival_time: f64,
    difficulty_level: u32,
    destroyed_meteors: u64,

    base: Base<Node2D>,
}

#[godot_api]
impl INode2D for Game {
    fn init(base: Base<Node2D>) -> Self {
        Self {
            meteor_scene: None,
            explosion_scene: None,
            pickup_scene: None,
            state: GameState::Playing,
            survival_time: 0.0,
            difficulty_level: 1,
            destroyed_meteors: 0,
            base,
        }
    }

    fn ready(&mut self) {
        // 结束页面
        let mut game_over_screen = self.base().get_node_as::<Control>("HUD/GameOverScreen");

        game_over_screen.hide();
        self.update_hud();

        if self.meteor_scene.is_none() {
            godot_error!(
                "Game: 请在 Inspector 中为 Meteor Scene 指定 meteor.tscn"
            );
            return;
        }

        // 取得当前 Game 节点的 Godot 句柄
        let game = self.to_gd();

        let player = self.base().get_node_as::<Player>("Player");
        player.signals().crashed().connect_other(&game, Self::on_player_crashed);

        // 寻找当前节点的直接子节点 SpawnTimer，并以 Timer 类型访问它
        let mut timer = self.base().get_node_as::<Timer>("SpawnTimer");

        // Timer 倒计时结束时发出 timeout, 调用spawn_meteor
        timer.signals().timeout().connect_other(
            &game, Self::spawn_meteor
        );

        timer.set_wait_time(self.current_spawn_interval());
        timer.start();

        if self.pickup_scene.is_some() {
            let game = self.to_gd();

            let mut pickup_timer = self
                .base()
                .get_node_as::<Timer>("PickupTimer");

            pickup_timer
                .signals()
                .timeout()
                .connect_other(&game, Self::spawn_pickup);

            pickup_timer.set_one_shot(true);
            pickup_timer.set_wait_time(randf_range(6.0, 10.0));
            pickup_timer.start();
        }
    }

    fn process(&mut self, delta: f64) {
        if self.state == GameState::Playing {
            self.survival_time += delta;
            self.update_difficulty();
            self.update_hud();
            return;
        }

        if self.state != GameState::GameOver {
            return;
        }

        // 只在按键刚按下时触发一次
        if Input::singleton().is_action_just_pressed("restart") {
            self.state = GameState::Restarting;

            let mut tree = self.base().get_tree();

            // 稍后调用 SceneTree 的 reload_current_scene, &[] 表示该方法没有参数
            // 采用延迟调用，是为了让当前 Rust 回调先正常返回，再进行场景销毁与重新创建
            tree.call_deferred("reload_current_scene", &[]);
        }
    }
}

impl Game {
    fn spawn_meteor(&mut self) {
        if self.state != GameState::Playing {
            return;
        }

        // let .. else 有资源继续执行，没有则退出
        // as_ref()：借用 Option 内的资源句柄，不把它从字段中取走
        let Some(scene) = self.meteor_scene.as_ref() else {
            return;
        };

        // 创建 meteor.tscn 保存的整棵节点树
        // instantiate()创建整棵节点树 返回通用的 Gd<Node>
        let node = scene.instantiate().expect("陨石场景实例化失败");

        // 将句柄转换成 Gd<Meteor>，以便访问 Meteor 的 Rust 数据和方法
        let mut meteor = node.cast::<Meteor>();

        // 每刷新一颗陨石绑定一次销毁时的信号
        let game = self.to_gd();
        meteor.signals().destroyed().connect_other(&game, Self::on_meteor_destroyed);

        let viewport = self.base().get_viewport_rect();

        // 保证陨石中心与左右边缘留有一定距离。
        let margin = 32.0_f32.min(viewport.size.x * 0.5);

        let left = viewport.position.x + margin;
        let right = viewport.position.x + viewport.size.x - margin;

        let x = randf_range(left as f64, right as f64) as f32;

        // 从屏幕上方开始下落。
        let y = viewport.position.y - 64.0;

        // bind_mut() 临时取得这个引擎节点所关联的 Rust Meteor 实例的可变访问，再调用刚才添加的普通 Rust 方法。
        let (min_speed, max_speed) = self.current_meteor_speed_range();
        let speed = randf_range(min_speed, max_speed) as f32;

        meteor.bind_mut().configure_speed(speed);
        meteor.set_position(Vector2::new(x, y));

        // 把新节点加入运行中的场景树
        // add_child() 不是复制陨石，而是将刚创建的节点挂到 Meteors 下。
        // 节点的生命周期也交由场景树管理；陨石出屏时，原来的 queue_free() 会删除它。
        let mut container = self.base().get_node_as::<Node2D>("Meteors");
        container.add_child(&meteor);
    }

    fn on_player_crashed(&mut self) {
        if self.state != GameState::Playing {
            return;
        }

        self.state = GameState::GameOver;

        let mut timer = self.base().get_node_as::<Timer>("SpawnTimer");
        timer.stop();

        let mut pickup_timer = self.base().get_node_as::<Timer>("PickupTimer");
        pickup_timer.stop();

        let container = self.base().get_node_as::<Node2D>("Meteors");

        // 遍历 Meteors 的直接子节点，停止它们的物理更新
        for mut meteor in container.get_children().iter_shared() {
            meteor.set_physics_process(false);
        }

        let bullets = self.base().get_node_as::<Node2D>("Bullets");
        for mut bullet in bullets.get_children().iter_shared() {
            bullet.set_physics_process(false);
        }

        let pickups = self.base().get_node_as::<Node2D>("Pickups");
        for mut pickup in pickups.get_children().iter_shared() {
            pickup.set_physics_process(false);
        }

        self.update_hud();

        let text = format!(
            "游戏结束\n存活：{:.1} 秒\n得分：{}\n按 R 重新开始",
            self.survival_time,
            self.current_score(),
        );

        let mut message = self.base().get_node_as::<Label>("HUD/GameOverScreen/Message");
        message.set_text(text.as_str());

        let mut game_over_screen = self.base().get_node_as::<Control>("HUD/GameOverScreen");
        game_over_screen.show();

        godot_print!(
            "Game over! Time: {:.1}s, Score: {}",
            self.survival_time,
            self.current_score(),
        );
    }

    fn current_score(&self) -> u64 {
        let _survival_score = self.survival_time.floor() as u64 * 10;
        let destruction_score = self.destroyed_meteors * 100;

        destruction_score
        // survival_score + destruction_score
    }

    fn update_hud(&self) {
        let text = format!(
            "存活：{:.1} 秒\n得分：{}\n难度：{}\n击碎：{}",
            self.survival_time,
            self.current_score(),
            self.difficulty_level,
            self.destroyed_meteors,
        );

        let mut label = self
            .base()
            .get_node_as::<Label>("HUD/StatsLabel");

        label.set_text(text.as_str());
    }

    // 生成间隔 = 1.0 - 升级次数 × 0.12
    fn current_spawn_interval(&self) -> f64 {
        let steps = (self.difficulty_level - 1) as f64;

        (1.0 - steps * 0.12).max(0.4)
    }

    // 生成的最低和最高速度
    fn current_meteor_speed_range(&self) -> (f64, f64) {
        let bonus = (self.difficulty_level - 1) as f64 * 20.0;

        (140.0 + bonus, 260.0 + bonus)
    }

    // 更新游戏难度
    fn update_difficulty(&mut self) {
        // 根据存活时间计算难度
        let new_level = ((self.survival_time / 10.0).floor() as u32 + 1).min(6);

        // 只有等级改变时才更新 Timer
        if new_level == self.difficulty_level {
            return;
        }

        self.difficulty_level = new_level;

        let interval = self.current_spawn_interval();

        let mut timer = self.base().get_node_as::<Timer>("SpawnTimer");

        timer.set_wait_time(interval);
        timer.start();

        godot_print!(
            "Difficulty level: {}, spawn interval: {:.2}s",
            self.difficulty_level,
            interval,
        );
    }

    fn on_meteor_destroyed(&mut self, world_position: Vector2) {
        if self.state != GameState::Playing {
            return;
        }

        self.destroyed_meteors += 1;

        self.update_hud();
        self.play_explosion(world_position);

        godot_print!(
            "Meteor destroyed! Count: {}, Score: {}",
            self.destroyed_meteors,
            self.current_score(),
        );
    }

    fn play_explosion(&mut self, world_position: Vector2) {
        let Some(scene) = self.explosion_scene.as_ref() else {
            return;
        };

        let mut container = self.base().get_node_as::<Node2D>("Effects");

        let node = scene.instantiate().expect("爆炸场景实例化失败");

        let mut explosion = node.cast::<Explosion>();

        let local_position = container.to_local(world_position);
        explosion.set_position(local_position);
        container.add_child(&explosion);
    }

    fn spawn_pickup(&mut self) {
        if self.state != GameState::Playing {
            return;
        }

        let Some(scene) = self.pickup_scene.as_ref() else {
            return;
        };

        let mut container = self
            .base()
            .get_node_as::<Node2D>("Pickups");

        let node = scene
            .instantiate()
            .expect("道具场景实例化失败");

        // 随机生成道具
        let mut pickup = node.cast::<Pickup>();
        let kind = if randf_range(0.0, 1.0) < 0.5 {
            PickupKind::Speed
        } else {
            PickupKind::Wingmen
        };

        pickup.bind_mut().configure_kind(kind);

        let viewport = self.base().get_viewport_rect();

        let margin = 32.0_f32.min(viewport.size.x * 0.5);
        let left = viewport.position.x + margin;
        let right = viewport.position.x + viewport.size.x - margin;

        let x = randf_range(left as f64, right as f64) as f32;
        let y = viewport.position.y - 32.0;

        pickup.set_position(Vector2::new(x, y));

        container.add_child(&pickup);

        let mut timer = self
            .base()
            .get_node_as::<Timer>("PickupTimer");

        timer.set_wait_time(randf_range(6.0, 10.0));
        timer.start();
    }
}