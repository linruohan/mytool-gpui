use std::sync::Arc;

use form::*;
use gpui::{
    App, AppContext, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, ParentElement, Render, Styled, Subscription, Window, div, prelude::FluentBuilder,
    px,
};
use gpui_component::{
    ActiveTheme, IndexPath, Sizable,
    button::{Button, ButtonVariants},
    date_picker::{DatePicker, DatePickerEvent, DatePickerState},
    h_flex,
    select::{Select, SelectEvent, SelectState},
    v_flex,
};
use gpui_kit::assets::IconName;
use rust_i18n::t;
use sea_orm::prelude::Uuid;
use todos::entity::ReminderModel;
use types::*;

use crate::{
    create_button_wrapper, impl_button_state_base,
    todo_actions::{add_reminder, delete_reminder},
    todo_state::{ReminderChange, ReminderChanges},
    ui::components::{PopoverListMixin, create_list_item_element},
};

/// ReminderButtonState 状态管理
/// 负责管理提醒按钮的 popover 状态、提醒列表展示、添加/删除提醒等操作
pub struct ReminderButtonState {
    focus_handle: FocusHandle,
    pub item_id: String,
    /// 提醒列表项
    items: PopoverListMixin<Arc<ReminderModel>>,
    /// 表单实体
    form: Entity<ReminderForm>,
    /// 当前日期字符串
    pub current_date: String,
    /// 当前时间字符串
    pub current_time: String,
    /// 是否显示添加表单
    show_add_form: bool,
    /// 是否打开 popover
    popover_open: bool,
    /// 待保存的提醒列表（当 item_id 从临时 ID 变为真实 ID 后保存）
    pending_reminders: Vec<ReminderModel>,
    seen_reminder_seq: u64,
    _reminder_changes: Subscription,
}

impl_button_state_base!(ReminderButtonState, ReminderButtonEvent);

impl ReminderButtonState {
    /// 创建新的提醒按钮状态
    pub fn new(item_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let parent = cx.entity();
        let form = cx.new(|cx| ReminderForm::new(parent, window, cx));

        let seen_reminder_seq =
            cx.try_global::<ReminderChanges>().map(|changes| changes.seq()).unwrap_or(0);
        let _reminder_changes = cx.observe_global_in::<ReminderChanges>(window, |this, _, cx| {
            this.apply_reminder_changes(cx)
        });

        let filter_fn = |reminder: &Arc<ReminderModel>, _query: &str| {
            reminder
                .due
                .as_ref()
                .map(|d| d.to_lowercase().contains(&_query.to_lowercase()))
                .unwrap_or(false)
        };

        Self {
            focus_handle: cx.focus_handle(),
            item_id,
            items: PopoverListMixin::new(filter_fn),
            form,
            current_date: String::new(),
            current_time: "09:00".to_string(),
            show_add_form: false,
            popover_open: false,
            pending_reminders: Vec::new(),
            seen_reminder_seq,
            _reminder_changes,
        }
    }

    fn apply_reminder_changes(&mut self, cx: &mut Context<Self>) {
        let Some((seq, latest)) =
            cx.try_global::<ReminderChanges>().map(|changes| changes.latest())
        else {
            return;
        };
        if seq == self.seen_reminder_seq {
            return;
        }
        self.seen_reminder_seq = seq;
        let mut dirty = false;
        for change in latest {
            match change {
                ReminderChange::Dismissed { reminder_id, item_id } => {
                    if item_id != self.item_id {
                        continue;
                    }
                    let before = self.items.items.len();
                    self.items.remove_item(|reminder| reminder.id == reminder_id);
                    dirty |= self.items.items.len() != before;
                },
                ReminderChange::Rescheduled { reminder_id, item_id, due } => {
                    if item_id != self.item_id {
                        continue;
                    }
                    if let Some(slot) =
                        self.items.items.iter_mut().find(|reminder| reminder.id == reminder_id)
                    {
                        let mut model = (**slot).clone();
                        model.due = Some(due);
                        *slot = Arc::new(model);
                        dirty = true;
                    }
                },
            }
        }
        if dirty {
            cx.notify();
        }
    }

    /// 设置提醒列表
    pub fn set_reminders(
        &mut self,
        mut reminders: Vec<Arc<ReminderModel>>,
        cx: &mut Context<Self>,
    ) {
        if let Some(changes) = cx.try_global::<ReminderChanges>() {
            reminders.retain(|reminder| !changes.is_dismissed(&reminder.id));
            for reminder in &mut reminders {
                let Some(due) = changes.rescheduled_due(&reminder.id) else {
                    continue;
                };
                let mut model = (**reminder).clone();
                model.due = Some(due);
                *reminder = Arc::new(model);
            }
        }
        let old_reminders = self.items.items.clone();
        let has_changed = old_reminders.len() != reminders.len()
            || old_reminders
                .iter()
                .zip(reminders.iter())
                .any(|(a, b)| a.id != b.id || a.due != b.due);

        self.items.set_items(reminders);

        if has_changed {
            cx.notify();
        }
    }

    /// 更新 item_id（用于临时ID变为真实ID时）
    pub fn update_item_id(&mut self, new_item_id: String, cx: &mut Context<Self>) {
        if self.item_id != new_item_id {
            let old_id = self.item_id.clone();
            tracing::debug!(
                "ReminderButtonState: updating item_id from {} to {}",
                old_id,
                new_item_id
            );
            self.item_id = new_item_id.clone();

            // 如果有待保存的提醒，现在保存它们
            if !self.pending_reminders.is_empty() {
                tracing::debug!(
                    "Saving {} pending reminders with new item_id: {}",
                    self.pending_reminders.len(),
                    new_item_id
                );

                // 取出待保存的提醒
                let pending = std::mem::take(&mut self.pending_reminders);

                // 更新每个提醒的 item_id 并保存
                for mut reminder in pending {
                    reminder.item_id = Some(new_item_id.clone());
                    add_reminder(reminder, cx);
                }
            }

            cx.notify();
        }
    }

    /// 添加提醒（公开方法，供外部调用）
    pub fn add_reminder(&mut self, reminder: Arc<ReminderModel>, cx: &mut Context<Self>) {
        self.add_reminder_internal(reminder, cx);
    }

    /// 添加提醒（内部方法）
    pub(crate) fn add_reminder_internal(
        &mut self,
        reminder: Arc<ReminderModel>,
        cx: &mut Context<Self>,
    ) {
        self.items.add_item(reminder.clone());
        cx.emit(ReminderButtonEvent::Added(reminder));
        cx.notify();
    }

    /// 删除提醒
    pub fn remove_reminder(&mut self, reminder_id: &str, cx: &mut Context<Self>) {
        self.items.remove_item(|r| r.id == reminder_id);
        cx.emit(ReminderButtonEvent::Removed(reminder_id.to_string()));
        delete_reminder(reminder_id.to_string(), cx);
        cx.notify();
    }
}

impl Render for ReminderButtonState {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let view = cx.entity();
        let show_add_form = self.show_add_form;
        let form = self.form.clone();
        let reminders = self.items.items.clone();

        gpui_component::popover::Popover::new("reminder-popover")
            .p_0()
            .text_sm()
            .open(self.popover_open)
            .on_open_change(cx.listener(move |this, open, _, cx| {
                this.popover_open = *open;
                if !*open {
                    this.show_add_form = false;
                }
                cx.notify();
            }))
            .trigger({
                let mut button = Button::new("open-reminder-dialog")
                    .small()
                    .ghost()
                    .compact()
                    .icon(IconName::AlarmSymbolic)
                    .tooltip(t!("todo.reminder.title").to_string());
                if !reminders.is_empty() {
                    button = button.label(format!("{}", reminders.len()));
                }
                button
            })
            .track_focus(&form.focus_handle(cx))
            .child(
                v_flex()
                    .gap_2()
                    .p_2()
                    .w(px(260.))
                    // 顶部添加按钮
                    .child(
                        Button::new("add-reminder-trigger")
                            .small()
                            .ghost()
                            .label(t!("todo.reminder.add").to_string())
                            .icon(IconName::Plus)
                            .on_click({
                                let view = view.clone();
                                move |_event, window, cx| {
                                    cx.update_entity(&view, |this, cx| {
                                        this.show_add_form = !this.show_add_form;
                                        if this.show_add_form {
                                            this.form.update(cx, |form, cx| {
                                                form.sync_from_parent(this, window, cx);
                                                if this.current_date.is_empty() {
                                                    form.set_default_date(window, cx);
                                                }
                                            });
                                        }
                                        cx.notify();
                                    });
                                }
                            }),
                    )
                    // 添加表单（点击后显示）
                    .when(show_add_form, |this| this.child(form.clone()))
                    .when(reminders.is_empty() && !show_add_form, |this| {
                        this.child(
                            div()
                                .px_1()
                                .py_2()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(t!("todo.reminder.empty").to_string()),
                        )
                    })
                    .when(!reminders.is_empty(), |this| {
                        this.child(v_flex().gap_1().children(reminders.iter().enumerate().map(
                            |(idx, reminder)| {
                                let reminder_id = reminder.id.clone();
                                let view = view.clone();
                                let display_text = reminder
                                    .due
                                    .clone()
                                    .unwrap_or_else(|| t!("todo.date.none").to_string());

                                create_list_item_element(
                                    idx,
                                    display_text,
                                    reminder_id,
                                    view,
                                    move |item_id: String,
                                          view: Entity<ReminderButtonState>,
                                          cx: &mut App| {
                                        cx.update_entity(
                                            &view,
                                            |this: &mut ReminderButtonState, cx| {
                                                this.remove_reminder(&item_id, cx);
                                            },
                                        );
                                    },
                                )
                            },
                        )))
                    }),
            )
    }
}

create_button_wrapper!(ReminderButton, ReminderButtonState, "item-reminder");

mod form;
mod types;

pub use form::*;
pub use types::*;
