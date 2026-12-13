# Space

使用 Godot + Rust 制作的 2D 太空射击练习项目。玩家驾驶飞船躲避、击碎陨石，拾取加速与僚机道具，在逐步提升的难度中争取更高分。

本文说明项目结构、操作、构建运行和 Windows 发布；设计思路与开发笔记见 [DEVELOPMENT.md](DEVELOPMENT.md)。

## 当前功能

- 飞船移动与画面边界限制，按住射击键连续开火。
- 陨石随机生成，击碎后播放一次爆炸粒子效果。
- HUD 显示存活时间、得分、难度和击碎数量。
- 碰撞结束游戏，按 R 重新开始。
- S 加速道具与 W 僚机道具随机掉落。
- 已完成 Windows x64 发布导出，并由开发者独立运行验证。

## 操作与规则

| 操作 | 按键 |
| --- | --- |
| 移动 | WASD 或方向键 |
| 连续射击 | 按住 **J** |
| 结束后重开 | R |
| 退出 | 关闭游戏窗口 |

按键以 `project.godot` 的 Input Map 为准；当前没有绑定空格射击或 Esc 退出。

- **分数**：每击碎一颗陨石获得 100 分。当前 `Game.current_score()` 不计入生存时间奖励。
- **难度**：每存活 10 秒提高一级，最高 6 级。生成间隔从 1 秒缩短到 0.4 秒；新陨石速度范围从 140～260 提高到 240～360。已有陨石不突然加速。
- **道具**：每次间隔随机为 6～10 秒，横向位置随机，两类道具各约 50% 概率。
- **S**：移动速度变为基础值的 1.5 倍，持续 8 秒；重复拾取刷新时间。
- **W**：左右各出现一架僚机，持续 12 秒；与主机同步射击。重复拾取刷新时间，不增加数量。
- 两种强化可以共存；僚机没有碰撞体。玩家接触陨石即结束本局，重开清空成绩与强化。

## 环境

| 项目 | 当前配置 |
| --- | --- |
| 目标平台 | Windows x64 |
| Godot | `project.godot` 标记 4.7，Forward Plus，Windows 使用 D3D12 |
| 基准视口 | 960 × 720，`canvas_items`，宽高比策略 `expand` |
| Rust | 支持 edition 2024 的稳定工具链；Windows 建议 MSVC x64 |
| Godot Rust 绑定 | `godot = "=0.5.6"`，启用 `api-4-2` |
| 构建产物 | `cdylib` → `space.dll` |

Godot 的**完整编辑器版本**请在“帮助 → 关于”确认，导出模板必须与之匹配。项目中的 4.7 标记不代表已记录精确补丁号或开发版编号；不要据此混用模板。绑定目标 API 4.2 与编辑器版本是不同概念，也不表示整个项目适合用 Godot 4.2 编辑。

安装 Rust/Cargo，以及 Visual Studio Build Tools 的 C++ 构建工具和 Windows SDK。仅运行导出游戏不需要 Rust 或 Godot 编辑器。

## 项目结构

```text
Space/                         Git 与 Godot 项目根目录
├─ project.godot               项目、输入、主场景和渲染配置
├─ export_presets.cfg          Windows Desktop 导出预设
├─ README.md
├─ DEVELOPMENT.md
├─ assets/textures/            ship.png、meteor.png、bullet.png
├─ scenes/
│  ├─ main.tscn                主场景，根节点类型 Game
│  ├─ player.tscn              飞船、枪口、僚机容器
│  ├─ meteor.tscn              陨石
│  ├─ bullet.tscn              子弹
│  ├─ pickup.tscn              同时用于 S/W 道具
│  ├─ wingman.tscn             僚机外观与枪口，无独立 Rust 类
│  └─ explosion.tscn           单次粒子爆炸
├─ extensions/
│  ├─ space.gdextension        扩展入口与 debug/release DLL 路径
│  └─ bin/                    本机生成，不提交 Git
│     ├─ debug/space.dll
│     └─ release/space.dll
└─ rust/
   ├─ .gdignore                Godot 跳过 Rust 工程
   ├─ Cargo.toml
   ├─ Cargo.lock
   ├─ src/
   │  ├─ lib.rs                扩展入口和模块声明
   │  ├─ game.rs               状态、生成、计分和 HUD
   │  ├─ player.rs             移动、射击和强化
   │  ├─ meteor.rs             下落、击碎和清理
   │  ├─ bullet.rs             上移、命中和清理
   │  ├─ pickup.rs             道具类型、拾取和效果请求
   │  └─ explosion.rs          粒子播放与完成清理
   └─ target/                  Cargo 缓存与构建产物，不提交 Git
```

## 从源码构建并运行

如果尚未获取工程，可先克隆，再进入项目根目录：

```powershell
git clone https://github.com/ZhangFirst1/Space.git
cd Space
```

已有工程不要重复克隆到同一目录。以下命令均以 **Space 根目录**为工作目录。

### 1. 构建调试 DLL

```powershell
cargo build --locked --manifest-path rust/Cargo.toml
```

确认命令成功后，再执行复制：

```powershell
New-Item -ItemType Directory -Path extensions/bin/debug -Force
Copy-Item -LiteralPath rust/target/debug/space.dll -Destination extensions/bin/debug/space.dll -Force
```

首次构建较慢，`target` 目录可能达到 GB 级，这是编译缓存，不是游戏发布体积。新克隆的工程没有 DLL，建议先构建再打开 Godot。

### 2. 用 Godot 运行

1. 在项目管理器导入 `project.godot`，等待资源导入。
2. 按 **F5** 运行整个项目。主场景已配置为 `scenes/main.tscn`。
3. F6 只运行当前场景；单独运行 Player 等子场景可能缺少其依赖的主场景节点。

当前 `.gdextension` 没有启用 `reloadable`。日常修改 Rust 后，停止游戏并关闭编辑器，重新构建、复制 debug DLL，再打开项目。只改图片、场景或 Inspector 参数时，无需重新编译 Rust。

也可以另行启用 `reloadable = true` 改善编辑器工作流，但它不等于运行中游戏状态的无缝热更新；修改类型结构或遇到重载问题时仍可能需要重启。

## Windows Release 构建与导出

### 1. 构建发布版 DLL

关闭正在运行的游戏。从 Space 根目录执行：

```powershell
cargo build --release --locked --manifest-path rust/Cargo.toml
```

成功后复制：

```powershell
New-Item -ItemType Directory -Path extensions/bin/release -Force
Copy-Item -LiteralPath rust/target/release/space.dll -Destination extensions/bin/release/space.dll -Force
```

上述输出路径适用于未另外指定 Cargo target/target-dir 的本机默认构建。若使用了 `--target` 或自定义配置，需要按实际产物路径复制。Rust DLL 与 Godot 导出目标均应为 Windows x86_64。

### 2. 确认扩展加载配置

`extensions/space.gdextension` 已配置：

```ini
[configuration]
entry_symbol = "gdext_rust_init"
compatibility_minimum = "4.2"

[libraries]
windows.debug.x86_64 = "res://extensions/bin/debug/space.dll"
windows.release.x86_64 = "res://extensions/bin/release/space.dll"
```

编辑器使用 debug DLL，正式导出使用 release DLL。`res://` 指向包含 `project.godot` 的目录。

### 3. 安装模板并确认预设

1. Godot：“编辑器 → 管理导出模板”，安装与当前编辑器完整版本匹配的模板。
2. “项目 → 导出”，选择已有 **Windows Desktop** 预设。
3. 当前预设为 x86_64、导出全部资源、不嵌入 PCK、不启用代码签名。
4. 默认输出为 `../Builds/Space-Windows-v0.1.0/Space.exe`，即项目外的同级 Builds 目录。

可先创建输出目录：

```powershell
New-Item -ItemType Directory -Path ../Builds/Space-Windows-v0.1.0 -Force
```

### 4. 导出并独立测试

1. 保存全部场景。
2. 点击“导出项目 / Export Project”，不是“导出 PCK/ZIP”。
3. 选择输出路径，**取消勾选 Export With Debug**。
4. 完成后关闭编辑器，直接运行导出的 EXE。
5. 把整个输出目录复制到其他位置再次运行；条件允许时在另一台 Windows x64 电脑验证。

当前发布目录包含：

```text
Space-Windows-v0.1.0/
├─ Space.exe
├─ Space.pck
└─ space.dll
```

以后若导出额外依赖，也应一并保留。发送时压缩**整个输出目录**，不要只发送 EXE。Godot 导出不会自动执行 Cargo，也不会把旧 DLL 自动更新为最新代码。

可从输出目录运行 `./Space.exe --verbose` 查看更多日志。将来更换机器时，也应验证中文字体、渲染驱动和原生库依赖是否正常。

## 发布前手动检查

- 移动、J 射击、R 重开；图片与中文 HUD 正常。
- 命中只计分一次；陨石出屏不加分；爆炸结束后 Effects 节点减少。
- S 加速到期恢复；W 僚机到期清理；重复拾取只刷新时间；两种效果能共存。
- 结束后不再生成、计分、拾取或射击；连续重开没有节点残留。
- 复制发布目录后仍可独立运行。

## Git、源码打包与常见问题

- 提交源码、场景、素材、`Cargo.lock`、`export_presets.cfg` 及项目相关 `.uid`/`.import` 文件。
- `.godot/`、`rust/target/`、`extensions/bin/` 已被忽略，克隆后必须重新生成 DLL。
- 源码压缩可排除 `.godot/`、`rust/target/`；若保留匹配的 debug DLL，接收方可更方便打开工程。`.git/` 是否携带取决于是否需要历史。
- `.gitignore` 不会让普通压缩软件自动排除目录；导出凭据位于缓存目录时也不要提交。

| 问题 | 检查方向 |
| --- | --- |
| Godot 找不到 Game/Player 等类型 | DLL 是否构建并复制、入口名称与平台架构是否正确 |
| 代码改了但行为没变 | 是否复制了新 DLL、是否更新了正确的 debug/release 目录、是否重新加载编辑器 |
| 发布版原生库加载失败 | release 路径、导出文件、架构与系统运行库依赖 |
| 找不到节点或场景转换失败 | 节点名称/层级、Inspector 资源是否赋值、场景根节点类型 |
| `cargo clean` 报 DLL 拒绝访问 | 关闭 VS Code/rust-analyzer、Godot 和相关编译进程后重试；仅打包源码时可直接排除 target |

进一步说明见 [开发过程与代码笔记](DEVELOPMENT.md)。
