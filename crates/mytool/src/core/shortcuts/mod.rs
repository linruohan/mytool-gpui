/// 键盘快捷键系统
///
/// 提供统一的快捷键管理和注册功能
///
/// 快捷键分类：
/// - 任务操作：添加、编辑、删除、完成任务
/// - 导航：在不同视图间切换
/// - 搜索和过滤：快速查找任务
/// - 窗口管理：关闭、最小化等
mod actions;
mod bindings;
mod config;
mod help;
mod list;
#[cfg(test)]
mod tests;

pub use actions::*;
pub use bindings::*;
pub use config::*;
pub use help::*;
pub use list::*;
