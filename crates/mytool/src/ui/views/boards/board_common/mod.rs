//! Board 视图共享组件与事件

use std::sync::Arc;

use gpui::{
    App, AppContext, ClickEvent, Context, ElementId, Entity, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Render, SharedString, Styled, Window, prelude::FluentBuilder, px,
};
use gpui_component::{
    ActiveTheme, Icon, Sizable, StyledExt, WindowExt,
    alert::Alert,
    button::{Button, ButtonVariants},
    h_flex, v_flex,
};
use gpui_kit::assets::IconName;
use rust_i18n::t;
use todos::entity::ItemModel;

use super::board_base::BoardView;
use crate::{
    ScheduleButtonState, VisualHierarchy,
    core::{
        actions::batch::{
            batch_complete_selected, batch_delete_selected, batch_pin_selected, batch_update_items,
        },
        state::ItemSelection,
    },
    todo_state::TodoStore,
};

mod dialogs;
mod render;
mod section_actions;

pub use dialogs::*;
pub use render::*;
pub use section_actions::*;

#[cfg(test)]
mod tests {
    use super::weekday_short;

    #[test]
    fn weekday_short_is_non_empty_for_every_day() {
        for day in 0..8 {
            assert!(!weekday_short(day).trim().is_empty(), "empty weekday for {}", day);
        }
        assert_eq!(weekday_short(0), weekday_short(7));
    }
}
