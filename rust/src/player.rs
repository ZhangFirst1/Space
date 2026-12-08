use godot::classes::{Area2D, IArea2D, Input};
use godot::prelude::*;

// 为 Player 生成与 Godot 类型系统集成所需的代码
#[derive(GodotClass)]
// 声明 Player 在 Godot 中以 Area2D 为基类。
#[class(base = Area2D)]
pub struct Player {
    #[export]
    speed: f32,             // 每秒移动多少个二维坐标单位

    #[export]
    screen_margin: f32,     // 玩家中心距离视口边缘保留多少单位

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
            screen_margin: 32.0,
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
        // 获取引擎已有的 Input 单例句柄
        let input = Input::singleton(); 

        let direction = input.get_vector(
            "move_left",
            "move_right",
            "move_up",
            "move_down",
        );

        // 位移 = 方向 × 速度 × 时间
        let displacement = direction * self.speed * delta as f32;
        let mut position = self.base().get_position() + displacement;

        // 获取边界范围
        let viewport_rect = self.base().get_viewport_rect();
        let min = viewport_rect.position;
        let max = min + viewport_rect.size;

        // 将留白限制在视口半尺寸内，避免极小窗口导致 clamp 范围无效。
        let margin_x = self
            .screen_margin
            .max(0.0)
            .min(viewport_rect.size.x * 0.5);

        let margin_y = self
            .screen_margin
            .max(0.0)
            .min(viewport_rect.size.y * 0.5);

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
    }
}

impl Player {
    // _area 是进入玩家检测范围的 Area2D；当前不需要读取它的属性
    fn on_meteor_entered(&mut self, _area: Gd<Area2D>) {
        if self.has_crashed {
            return;
        }

        self.has_crashed = true;
        // 只停止玩家的 physics_process；原来的输入读取和位移都在里面
        self.base_mut().set_physics_process(false);
        godot_print!("Game over: hit a meteor!");
    }
}