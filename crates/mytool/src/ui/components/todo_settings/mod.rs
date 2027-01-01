//! Todo 设置与快捷键帮助对话框

use std::sync::Arc;

use gpui::{
    App, AppContext, BorrowAppContext, Context, ParentElement, Render, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use gpui_component::{
    ActiveTheme, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    date_picker::{DatePicker, DatePickerState},
    h_flex,
    switch::Switch,
    v_flex,
};
use rust_i18n::t;
use todos::{DueDate, entity::ItemModel, enums::item_priority::ItemPriority};

use crate::{
    core::shortcuts::{ShortcutCategory, get_shortcuts_by_category},
    todo_actions::{batch_update_items, poke_reminder_watcher, update_item_optimistic},
    todo_state::{TodoPrefs, TodoStore},
};

mod dialogs;
mod help;
mod settings;

pub use dialogs::*;
pub use help::*;
pub use settings::*;

#[cfg(test)]
mod tests {
    use super::settings::startup_boards;

    #[test]
    fn startup_boards_cover_all_six_views() {
        let boards = startup_boards();
        assert_eq!(boards.len(), 6);
        let mut indices: Vec<u8> = boards.iter().map(|(_, ix)| *ix).collect();
        indices.sort_unstable();
        assert_eq!(indices, vec![0, 1, 2, 3, 4, 5]);
        for (name, _) in &boards {
            assert!(!name.trim().is_empty());
        }
    }
}
