use godot::prelude::*;

// 将player.rs纳入编译 
mod player;
mod meteor;
mod game;
mod bullet;
mod explosion;
mod pickup;

// 表示这个扩展库的标记类型
struct SpaceExtension;

// 为该类型实现 ExtensionLibrary trait，并用 #[gdextension] 属性标记
#[gdextension]
unsafe impl ExtensionLibrary for SpaceExtension {}