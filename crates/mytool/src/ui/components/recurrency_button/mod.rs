use gpui::{
    Action, App, AppContext, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, ParentElement, Render, SharedString, Styled, Window, prelude::FluentBuilder, px,
};
use gpui_component::{
    Sizable,
    button::{Button, ButtonVariants},
    date_picker::{DatePicker, DatePickerEvent, DatePickerState},
    input::{InputEvent, InputState, NumberInput},
    popover::Popover,
    radio::{Radio, RadioGroup},
    separator::Separator,
    v_flex,
};
use gpui_kit::assets::IconName;
use rust_i18n::t;
use serde::Deserialize;
use todos::{DueDate, enums::RecurrencyType};

use crate::{create_button_wrapper, impl_button_state_base};

/// 重复按钮动作
#[derive(Action, Clone, PartialEq, Deserialize)]
#[action(namespace = recurrency_button, no_json)]
struct RecurrencyAction(String);

use form::*;
use types::*;

/// 重复按钮状态
pub struct RecurrencyButtonState {
    focus_handle: FocusHandle,
    /// 表单实体
    form: Entity<RecurrencyForm>,
    /// 是否显示弹出面板
    popover_open: bool,
    /// 当前关联的 due_date
    pub due_date: DueDate,
}

impl_button_state_base!(RecurrencyButtonState, RecurrencyButtonEvent);

impl RecurrencyButtonState {
    /// 创建新的重复按钮状态
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let parent = cx.entity();
        let form = cx.new(|cx| RecurrencyForm::new(parent, window, cx));

        Self {
            focus_handle: cx.focus_handle(),
            form,
            popover_open: false,
            due_date: DueDate::default(),
        }
    }

    /// 设置 due_date
    pub fn set_due_date(&mut self, due_date: DueDate, window: &mut Window, cx: &mut Context<Self>) {
        let old_due_date = self.due_date.clone();
        let has_changed = old_due_date != due_date;

        self.due_date = due_date.clone();

        // 同步表单状态
        self.form.update(cx, |form, cx| {
            form.sync_from_parent(&due_date, window, cx);
        });

        if has_changed {
            cx.notify();
        }
    }

    /// 应用重复设置变更
    fn apply_recurrency_change(
        &mut self,
        recurrency: Option<(RecurrencyType, i64, Option<&str>)>,
        cx: &mut Context<Self>,
    ) {
        match recurrency {
            Some((recurrency_type, interval, weeks)) => {
                self.due_date.is_recurring = recurrency_type != RecurrencyType::NONE;
                self.due_date.recurrency_supported = recurrency_type != RecurrencyType::NONE;
                self.due_date.recurrency_type = recurrency_type.clone();
                self.due_date.recurrency_interval = interval;

                if let Some(weeks_str) = weeks {
                    self.due_date.recurrency_weeks = weeks_str.to_string();
                } else {
                    self.due_date.recurrency_weeks.clear();
                }

                cx.emit(RecurrencyButtonEvent::RecurrencyChanged(self.due_date.clone()));
            },
            None => {
                self.due_date.is_recurring = false;
                self.due_date.recurrency_type = RecurrencyType::NONE;
                self.due_date.recurrency_interval = 0;
                self.due_date.recurrency_weeks.clear();
                cx.emit(RecurrencyButtonEvent::Cleared);
            },
        }

        self.popover_open = false;
        cx.notify();
    }

    /// 获取显示文本
    fn get_display_text(&self) -> String {
        if !self.due_date.is_recurring {
            return t!("todo.recur.label").to_string();
        }

        let preset = RecurrencyPreset::from_recurrency_type(
            &self.due_date.recurrency_type,
            Some(&self.due_date.recurrency_weeks),
        );
        preset.to_label().to_string()
    }
}

impl Render for RecurrencyButtonState {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let display_text = self.get_display_text();
        let form = self.form.clone();
        let is_recurring = self.due_date.is_recurring;
        let mut trigger = Button::new(("recurrency-btn", cx.entity_id()))
            .small()
            .ghost()
            .compact()
            .icon(IconName::RefreshCw)
            .tooltip(t!("todo.recur.label").to_string());
        if is_recurring {
            trigger = trigger.label(SharedString::from(display_text));
        }

        v_flex().child(
            Popover::new("recurrency-popover")
                .p_0()
                .text_sm()
                .open(self.popover_open)
                .on_open_change(cx.listener(|this, open, _, cx| {
                    this.popover_open = *open;
                    cx.notify();
                }))
                .trigger(trigger)
                .track_focus(&form.focus_handle(cx))
                .child(form.clone()),
        )
    }
}

create_button_wrapper!(RecurrencyButton, RecurrencyButtonState, "item-recurrency");

mod form;
mod types;

pub use form::*;
pub use types::*;
