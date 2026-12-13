# Space 开发过程与代码笔记

本文记录项目从空场景到 Windows 发布的学习路线、当前职责划分及容易踩坑的知识点。操作、环境与构建命令见 [README.md](README.md)。本文描述当前实现，不代表已经实现了后续扩展建议。

## 1. 开发路线

| 阶段 | 实现内容 | 学习重点 |
| --- | --- | --- |
| Rust 接入 | cdylib、扩展入口、注册 Player | Cargo、GDExtension、原生 DLL |
| 玩家移动 | 输入动作、方向向量、视口边界 | Node2D 变换、delta、局部坐标 |
| 单颗陨石 | 下落、出屏清理、撞击停机 | Area2D、碰撞层、queue_free |
| 连续生成 | Game + Timer 随机生成陨石 | PackedScene、实例化、父子节点 |
| 游戏流程 | 结束提示与 R 重开 | 自定义信号、状态机、延迟调用 |
| 计时与难度 | 存活时间、分级生成节奏 | 数据推导、Timer 重设与 HUD |
| 射击 | 枪口、冷却、子弹飞行 | Marker2D、坐标转换、复用方法 |
| 命中计分 | 子弹与陨石销毁、一次性奖励 | 类型检查、防重入、事件通知 |
| 美术反馈 | 替换图标、单次粒子爆炸 | 资源导入、表现与玩法分离 |
| 道具 | 随机掉落、加速与双僚机 | 枚举、限时状态、场景组合 |
| 发布 | Rust Release + Windows 导出 | 双构建流程、依赖与独立运行 |

计分曾尝试包含生存奖励；当前 `current_score()` 只返回 `destroyed_meteors * 100`，存活时间用于显示和难度计算。

## 2. Godot 概念与 UE 经验的对应

| 概念 | 本项目中的理解 | 与 UE 的近似类比 |
| --- | --- | --- |
| Node | 场景树中的基本单元，有名称、子节点和回调 | Actor/Component 的部分共同职责 |
| Node2D | 具有二维位置、旋转、缩放的节点 | 带 Transform 的对象或组件 |
| Area2D | 检测重叠，默认不产生实体阻挡 | 开启 Overlap 的碰撞组件 |
| Scene / PackedScene | 可保存、复用并实例化的节点树 | Blueprint 模板或关卡的一部分 |
| Signal | 报告事件，接收者自行处理 | Delegate / Event Dispatcher |
| 导出属性 | Inspector 可编辑、可序列化的字段 | UPROPERTY(EditAnywhere) |

这些仅是帮助理解的类比，不是一一对应。场景树的父子关系是**组合**；`Player` 以 `Area2D` 为基类是**类型继承关系**。Sprite2D 是 Player 的子节点，不是 Player 的子类。

Game 使用 Node2D 作为关卡根节点；玩家、陨石、子弹和道具使用 Area2D，因为当前需要命中/拾取检测，无需推挤或撞墙滑动。以后需要阻挡与滑动时再考虑 CharacterBody2D，需要力驱动物理时考虑 RigidBody2D。

## 3. 模块职责与阅读顺序

建议按 `lib → game → player → meteor/bullet → pickup → explosion` 阅读。

| 文件/类型 | 当前职责 | 不负责的部分 |
| --- | --- | --- |
| `lib.rs` / SpaceExtension | 模块声明、扩展初始化入口 | 不承担游戏流程，不是场景节点 |
| `game.rs` / Game | 状态、计时、难度、生成、计分、UI、爆炸实例化 | 不逐帧控制玩家或每颗陨石 |
| `player.rs` / Player | 输入、移动、冷却、主机与僚机齐射、强化时间 | 不管理全局分数 |
| `meteor.rs` / Meteor | 下落、出屏删除、击碎状态和位置通知 | 不寻找 Game，不计算奖励 |
| `bullet.rs` / Bullet | 上移、识别命中目标、消耗自身 | 不直接操作 HUD |
| `pickup.rs` / Pickup | 下落、类型标签、识别玩家、请求应用效果 | 不自己管理强化持续时间 |
| `explosion.rs` / Explosion | 单次粒子启动、完成后删除 | 不参与碰撞或计分 |
| `wingman.tscn` | 小飞船外观和 Muzzle | 没有独立 Rust 类、AI 或碰撞 |

僚机由 Player 统一发射同一种 Bullet。当前没有独立武器系统、生命值、存档、最高分持久化或自动化测试套件。

## 4. 场景树是一份运行时接口

```text
Main [Game]
├─ Player [Player]
│  ├─ Sprite2D
│  ├─ CollisionShape2D
│  ├─ Muzzle [Marker2D]
│  └─ Wingmen [Node2D]
│     └─ 动态 Wingman [Node2D] × 2
│        ├─ Sprite2D
│        └─ Muzzle [Marker2D]
├─ Meteors [Node2D]
├─ Bullets [Node2D]
├─ Effects [Node2D]
├─ Pickups [Node2D]
├─ SpawnTimer [Timer]
├─ PickupTimer [Timer]
└─ HUD [CanvasLayer]
   ├─ StatsLabel [Label]
   └─ GameOverScreen [Control]
      └─ Message [Label]
```

代码中的路径必须与场景一致：Game 使用 `SpawnTimer`、`PickupTimer`、`HUD/StatsLabel` 等；Player 使用 `Muzzle`、`Wingmen` 和 `../Bullets`；Pickup 使用 `Label`。改节点名或层级时，需要同步改代码。

Inspector 资源引用也属于接口：Main 指定陨石、爆炸、道具场景；Player 指定子弹和僚机场景。类型转换要求根节点类型匹配。`wingman.tscn` 根节点只需 Node2D。

## 5. 从 DLL 加载到运行回调

```text
Cargo 构建 DLL
→ Godot 根据 .gdextension 调用 gdext_rust_init
→ 注册 Game、Player 等 Rust 类型
→ 加载 main.tscn，创建节点与 Rust 实例
→ init 默认值、应用场景保存属性、子节点就绪
→ ready 连接信号并启动计时器
→ process / physics_process 持续运行
```

- `mod player;` 将模块纳入编译；不是 C++ 式文本包含。
- `#[derive(GodotClass)]` 与 `#[class(base = ...)]` 建立引擎类型关系。
- `Base<T>` 用于访问底层引擎节点；Rust 没有直接采用 C++ 类继承语法。
- `impl IArea2D/INode2D/...` 实现引擎回调；普通 `impl` 存放玩法方法。
- 自定义 `#[signal]` 放在 `#[godot_api] impl 类型` 中，不写函数体或 self 参数。
- Godot 编辑器显示 `CPUParticles2D`，Rust 类型名为 `CpuParticles2D`。

`init()` 中的值是默认值；场景保存的导出属性可能覆盖它。改 Rust 默认值后，Inspector 已保存的值不一定改变。

## 6. 句柄、借用和内存管理

`Gd<Meteor>` 是 Godot 对象句柄，不是 Meteor 数据副本。

| 写法 | 含义 |
| --- | --- |
| `meteor.clone()` | 复制句柄，不复制节点 |
| `upcast::<Area2D>()` | 用基类类型访问同一个对象 |
| `cast::<Meteor>()` | 要求类型转换成功，适合已知场景根类型 |
| `try_cast::<Meteor>()` | 尝试转换，适合未知碰撞目标 |
| `bind()` / `bind_mut()` | 临时借用用户定义的 Rust 实例 |
| `self.base()` / `base_mut()` | 访问当前节点的引擎基类 |

例如：

```rust
meteor.bind_mut().destroy_from_bullet();
```

取得可变借用守卫，调用 Rust 玩法方法，语句结束后释放借用。直接调用 `meteor.set_position(...)` 则访问引擎基类方法。

同一实例被可变借用期间，不能通过另一个句柄再次借用它。普通信号连接通常在 `emit()` 时同步执行接收回调，因此不要在回调中绕回来重复 `bind_mut()` 正在发信号的对象。保持借用范围短，优先传位置等数据副本。

Node 是手动管理对象：局部 Gd 变量离开作用域不代表节点自动删除。创建节点后要加入场景树，或在不用时显式释放。`queue_free()` 延迟删除节点及其子节点；`remove_child()` 只解除父子关系，不负责删除。

## 7. 命中、通知与重复处理防护

```text
Bullet.area_entered
→ try_cast Meteor
→ 标记 is_spent，申请删除子弹
→ Meteor.destroy_from_bullet
→ 标记 is_destroyed，保存全局位置，申请删除
→ destroyed(world_position)
→ Game 更新击碎数、HUD，并生成 Explosion
```

子弹直接调用明确目标的方法，是请求执行行为；陨石发信号，是报告已经发生的结果。Game 自行订阅，不需要陨石查找或依赖 Game。

`queue_free()` 不立即删除对象，所以使用 `is_spent`、`is_destroyed`、`collected`、`has_crashed` 和待删除检查来避免重复处理。先标记已处理，再执行通知或后续操作。

陨石出屏只删除，不发 destroyed，不能加分。Player 忽略待删除陨石，减少已击碎对象的残留重叠通知造成误伤。同一物理步既撞玩家又中弹时，当前按事件先后处理，没有额外的优先级仲裁。

## 8. 碰撞层是筛选，类型检查是确认

| 对象 | 所属层编号 | 文件中的 layer 位掩码 | 检测 mask | 主动监测 |
| --- | --- | --- | --- | --- |
| Player | 1 | 1 | 2（陨石） | 是 |
| Meteor | 2 | 2 | 0 | 否 |
| Bullet | 3 | 4 | 2（陨石） | 是 |
| Pickup | 4 | 8 | 1（玩家，场景使用默认值） | 是 |

编辑器的“第 3 层”对应数值 4，不是 3。关闭陨石的 monitoring 只停止它主动检测，不等于禁止别人检测它；monitorable 仍需开启。

Area2D + CollisionShape2D 提供重叠检测，不产生实体阻挡。只关闭 physics_process 不会关闭所有重叠信号，因此命中/拾取回调还检查物理更新状态；Game 计分也检查 Playing。

Player 当前主要依靠 mask 将重叠目标限制为陨石。以后扩展检测层时，需要同步调整识别逻辑，不能只根据回调名称判断对象类型。

## 9. 坐标、运动和图片替换

- Godot 2D 中 X 向右、Y 向下。移动使用 `方向 × 每秒速度 × delta`，不能固定每帧加同样的大位移。
- `Input.get_vector()` 限制方向长度，避免斜向移动更快。
- Node2D 的 position 是相对父节点的局部位置。图片应围绕对象原点，出生位置应设置在对象根节点/主场景实例上。
- 枪口在 Player/僚机下，子弹放在 Main/Bullets 下：先取枪口 global_position，再用 `Bullets.to_local()` 转换。
- 爆炸同样使用击碎全局位置转换到 Effects 下，不能挂在即将删除的陨石下面。
- 当前玩家边界、陨石/道具生成和出屏检测直接使用视口矩形，依赖 Main 和各容器的默认变换及无相机偏移。加入 Camera2D、移动/缩放父节点时，要统一坐标系。
- 强化时水平留白扩大为至少 64；否则左右僚机可能伸出边缘。极窄视口仍可能放不下整个编队，需要另行设计。
- 更换图片只改 Sprite2D 的纹理/缩放；碰撞形状单独调整。检查 Modulate 是否残留染色，不要缩放整个对象来补偿图片尺寸。
- 当前子弹靠离散重叠检测命中；速度大幅提高或帧步变大时可能穿透，届时再考虑射线/形状扫掠。

## 10. 计时器与游戏状态

GameState：`Playing → GameOver → Restarting`，重载主场景后创建新的 Playing 实例。

| 计时用途 | 实现 |
| --- | --- |
| 陨石生成 | 循环 SpawnTimer，随难度更新间隔 |
| 道具生成 | 单次 PickupTimer，生成后随机 6～10 秒并重启 |
| 游戏时间/难度 | Game.process 累计 delta，只在 Playing 更新 |
| 射击冷却/强化 | Player.physics_process 扣减剩余时间 |

难度每 10 秒变化一次，只在等级变化时重设并 start 陨石 Timer；每帧重启会不断清零倒计时。升级会从新间隔重新计时，不立即补刷。

结束时停止两个生成 Timer，并关闭玩家、陨石、子弹、道具的相关物理更新。没有暂停整个 SceneTree，所以 Game.process 仍能响应 R。现有爆炸继续播放并清理。

重开通过 SceneTree 的 `call_deferred("reload_current_scene", &[])` 提交，先返回当前 Rust 回调，再重建场景。Restarting 防止重复请求。新建节点会初始化时间、成绩、受击与强化状态，不需要逐个复位旧对象。

## 11. 道具与僚机的设计

```text
Game 随机选择 PickupKind
→ 实例化并 configure_kind
→ 加入场景树，Pickup.ready 设置 S/W 标签
→ 检测 Player，借用玩家并请求应用效果
→ 成功才标记 collected 并删除道具
```

先配置类型再 add_child，确保 ready 看到正确类型。Pickup 不自己保存玩家强化倒计时。

加速保留基础 speed，用剩余时间决定倍率；不反复乘除基础速度。僚机剩余时间大于零时仅刷新 12 秒，不再创建更多节点。首次生效创建左右两架，局部偏移为 (-46, 8) 与 (46, 8)。到期先从 Wingmen 移除再排队删除，避免同一帧重新拾取后旧节点参与齐射。

Player.fire_bullet 决定本轮枪口，spawn_bullet_at 负责真正创建子弹。主机和僚机共享射击冷却、子弹场景与命中规则。僚机只有图片和 Marker2D，无独立碰撞或 AI。

## 12. 开发中遇到的具体问题

| 问题 | 原因与处理 |
| --- | --- |
| 飞船左上边界停在画面中部 | 出生位置错设给 Sprite2D；将图片局部位置归零，把出生点放在 Player 实例上 |
| `set_speed` 重复定义 | 导出字段生成访问器，与手写方法同名；自定义方法改为 configure_speed |
| `get_node_as<Control>` 编译失败 | 表达式泛型调用需要 `get_node_as::<Control>` |
| `get_tree().expect(...)` 编译失败 | 当前绑定返回 Gd<SceneTree>，不是 Option，直接使用 |
| unused dependency godot | 初始 Cargo 示例没有使用绑定；完成扩展入口后不应为此删除依赖 |
| VS Code 代码变暗 | 先看诊断与宏展开/工作区状态，不能仅凭颜色判断是否参与编译；确认 mod 声明和 rust/Cargo.toml 发现情况 |
| target 约 GB 级 | Rust 构建缓存；源码打包排除即可，cargo clean 后需要重建 |
| cargo clean 拒绝删除宏 DLL | rust-analyzer 等进程可能正在加载；保存并关闭相关编辑器/进程后重试 |
| 新逻辑不生效 | 构建 DLL 与 Godot 实际加载副本不同；重新复制正确配置目录并重载 |

## 13. 构建与发布知识点

Rust 构建与 Godot 导出是两套流程：

```text
Rust 源码 → cargo build --release → release/space.dll
→ 复制到 extensions/bin/release
→ Godot 非调试导出 → EXE + PCK + 原生 DLL
```

当前 `.gdextension` 有 debug/release 两条规则，没有启用热重载。Windows 模板架构必须与 DLL 一致。API 目标版本、编辑器版本、导出模板版本不要混为一谈；模板与编辑器需要精确匹配。

Cargo.lock 固定依赖解析结果，`--locked` 防止构建时悄悄更新锁文件。Rust edition 2024 是语言规则选择，不是 Godot 或 rustc 版本号。

需要复核的源码/API 资料：

- [godot-rust 接入教程](https://godot-rust.github.io/book/intro/hello-world.html)
- [Godot API 版本选择](https://godot-rust.github.io/book/toolchain/godot-version.html)
- [godot-rust 信号](https://godot-rust.github.io/book/register/signals.html)
- [Godot 节点与场景](https://docs.godotengine.org/en/stable/getting_started/step_by_step/nodes_and_scenes.html)

## 14. 当前验证范围与后续方向

开发者已完成各功能手动验证，并确认 Windows 发布版独立运行正常。文档整理没有替代新一轮运行测试，也没有自动化回归测试或跨机器兼容性保证。

维护时重点回归：重复拾取、僚机到期同时射击、玩家死亡同时命中/拾取、连续重开，以及 Remote 中 Meteors/Bullets/Pickups/Effects/Wingmen 的节点是否正确清理。

可选改进：最高分持久化、强化剩余时间 UI、集中管理平衡参数、用更少的硬编码节点路径组织依赖。若以后增加独立僚机行为，再提取僚机/武器类；当前规模不必提前引入复杂框架或对象池。
