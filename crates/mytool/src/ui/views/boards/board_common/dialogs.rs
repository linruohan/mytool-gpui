use std::sync::Arc;

use gpui::{App, Context, ParentElement, Render, Window};
use gpui_component::{IndexPath, WindowExt, alert::Alert};
use rust_i18n::t;
use todos::entity::ItemModel;

use super::super::board_base::BoardView;
use crate::todo_actions::{
    complete_item_optimistic, delete_item_optimistic, set_item_pinned_optimistic,
};

/// 所有 Board 共享的任务点击事件
#[derive(Debug, Clone)]
pub enum BoardItemClickEvent {
    ShowModal,
    ConnectionError { field1: String },
}

/// 完成任务的确认文案变体（各 Board 行为不同）
#[derive(Debug, Clone, Copy)]
pub enum FinishItemDialogStyle {
    /// Inbox：「Are you sure to finish the item?」
    Inbox,
    /// Pin / Scheduled：「Mark this item as completed?」
    Standard,
}

impl FinishItemDialogStyle {
    fn message(self) -> String {
        match self {
            Self::Inbox => t!("todo.item.finish_confirm_inbox").to_string(),
            Self::Standard => t!("todo.item.finish_confirm").to_string(),
        }
    }

    fn success_notification(self) -> String {
        match self {
            Self::Inbox => t!("todo.item.finished").to_string(),
            Self::Standard => t!("todo.item.marked_complete").to_string(),
        }
    }

    fn cancel_notification(self) -> String {
        match self {
            Self::Inbox => t!("todo.item.cancelled").to_string(),
            Self::Standard => t!("todo.item.op_cancelled").to_string(),
        }
    }
}

pub fn weekday_short(n: u32) -> String {
    match n % 7 {
        0 => t!("todo.weekday.sun").to_string(),
        1 => t!("todo.weekday.mon").to_string(),
        2 => t!("todo.weekday.tue").to_string(),
        3 => t!("todo.weekday.wed").to_string(),
        4 => t!("todo.weekday.thu").to_string(),
        5 => t!("todo.weekday.fri").to_string(),
        _ => t!("todo.weekday.sat").to_string(),
    }
}

/// 通用确认对话框
pub fn show_confirm_dialog<T, F>(
    window: &mut Window,
    cx: &mut Context<T>,
    message: impl Into<gpui::SharedString>,
    _confirm_label: &str,
    on_confirm: F,
    success_notification: &str,
    cancel_notification: &str,
) where
    T: Render + 'static,
    F: Fn(&mut Window, &mut App) + Clone + 'static,
{
    let message = message.into();
    let success_notification = success_notification.to_string();
    let cancel_notification = cancel_notification.to_string();
    let on_confirm = on_confirm.clone();

    window.open_dialog(cx, move |dialog, _, _| {
        let on_confirm = on_confirm.clone();
        let message = message.clone();
        let success_notification = success_notification.clone();
        let cancel_notification = cancel_notification.clone();
        dialog
            .overlay(true)
            .overlay_closable(true)
            .child(Alert::warning("confirm-alert", message.clone()).title(t!("todo.confirm")))
            .on_ok({
                let on_confirm = on_confirm.clone();
                let success_notification = success_notification.clone();
                move |_, window: &mut Window, cx| {
                    on_confirm(window, cx);
                    window.push_notification(success_notification.clone(), cx);
                    true
                }
            })
            .on_cancel({
                let cancel_notification = cancel_notification.clone();
                move |_, window: &mut Window, cx| {
                    window.push_notification(cancel_notification.clone(), cx);
                    true
                }
            })
    });
}

/// 删除任务确认对话框
pub fn show_item_delete_dialog<T>(window: &mut Window, cx: &mut Context<T>, item: Arc<ItemModel>)
where
    T: Render + BoardView + 'static,
{
    let view = cx.entity();
    if !cx.global::<crate::core::state::TodoPrefs>().confirm_on_delete {
        delete_item_optimistic(item, cx);
        window.push_notification(t!("todo.item.deleted").to_string(), cx);
        view.update(cx, |this, cx| this.request_store_refresh(window, cx));
        return;
    }
    show_confirm_dialog(
        window,
        cx,
        t!("todo.item.delete_confirm").to_string(),
        &t!("todo.confirm"),
        move |window, cx| {
            delete_item_optimistic(item.clone(), cx);
            view.update(cx, |this, cx| this.request_store_refresh(window, cx));
        },
        &t!("todo.item.deleted"),
        &t!("todo.item.delete_cancel"),
    );
}

/// 完成任务确认对话框
pub fn show_finish_item_dialog<T>(
    window: &mut Window,
    cx: &mut Context<T>,
    item: Arc<ItemModel>,
    style: FinishItemDialogStyle,
) where
    T: Render + BoardView + 'static,
{
    let view = cx.entity();
    let success = if item.due_date().and_then(|d| d.next_due_after_completion()).is_some() {
        t!("todo.item.next_occurrence").to_string()
    } else {
        style.success_notification()
    };
    show_confirm_dialog(
        window,
        cx,
        style.message(),
        &t!("todo.confirm"),
        move |window, cx| {
            complete_item_optimistic(item.clone(), true, cx);
            view.update(cx, |this, cx| this.request_store_refresh(window, cx));
        },
        &success,
        &style.cancel_notification(),
    );
}

/// 置顶/取消置顶任务确认对话框
pub fn show_pin_item_dialog<T>(window: &mut Window, cx: &mut Context<T>, item: Arc<ItemModel>)
where
    T: Render + BoardView + 'static,
{
    let view = cx.entity();
    let message = if item.pinned {
        t!("todo.item.unpin_confirm").to_string()
    } else {
        t!("todo.item.pin_confirm").to_string()
    };
    let success = if item.pinned {
        t!("todo.item.unpinned").to_string()
    } else {
        t!("todo.item.pinned").to_string()
    };

    show_confirm_dialog(
        window,
        cx,
        message,
        &t!("todo.confirm"),
        move |window, cx| {
            set_item_pinned_optimistic(item.clone(), !item.pinned, cx);
            view.update(cx, |this, cx| this.request_store_refresh(window, cx));
        },
        &success,
        &t!("todo.item.op_cancelled"),
    );
}

/// 标记未完成确认对话框（Completed Board）
pub fn show_item_unfinish_dialog<T>(window: &mut Window, cx: &mut Context<T>, item: Arc<ItemModel>)
where
    T: Render + BoardView + 'static,
{
    let view = cx.entity();
    show_confirm_dialog(
        window,
        cx,
        t!("todo.item.unfinish_confirm").to_string(),
        &t!("todo.confirm"),
        move |window, cx| {
            complete_item_optimistic(item.clone(), false, cx);
            view.update(cx, |this, cx| this.request_store_refresh(window, cx));
        },
        &t!("todo.item.unfinished"),
        &t!("todo.item.cancelled"),
    );
}

/// 若当前有选中项，则对其执行回调
pub fn with_selected_item<V, F>(
    active_index: Option<usize>,
    base: &super::super::board_base::BoardBase,
    cx: &mut Context<V>,
    f: F,
) where
    V: Render,
    F: FnOnce(Arc<ItemModel>, &mut Context<V>),
{
    if let Some(ix) = active_index {
        if let Some(item) = base.get_selected_item_from_index(IndexPath::new(ix), cx) {
            f(item, cx);
        }
    }
}
