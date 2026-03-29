//! 地形メッシュ生成（WebGPU レンダリング用）
//!
//! 標高グリッドデータから三角形メッシュを生成し、
//! ルートを地形上に投影する。

pub mod color;
pub mod mesh;
pub mod route_projection;

pub use color::*;
pub use mesh::*;
pub use route_projection::*;
