use super::*;

/// Section 区块操作（供渲染辅助与 listener_for 使用）
pub trait BoardSectionActions: BoardView + Render {
    fn show_item_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        is_edit: bool,
        section_id: Option<String>,
    );

    fn show_section_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        section_id: Option<String>,
        is_edit: bool,
    );

    fn show_section_delete_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        section_id: String,
    );

    fn duplicate_section(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        section_id: String,
    );

    fn archive_section(&mut self, window: &mut Window, cx: &mut Context<Self>, section_id: String);
}

/// 为 Board 生成委托给 `BoardBase` 的 section 相关固有方法
#[macro_export]
macro_rules! impl_board_section_forwards {
    ($board:ty) => {
        impl $board {
            pub fn show_item_dialog(
                &mut self,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
                is_edit: bool,
                section_id: Option<String>,
            ) {
                self.base.show_item_dialog(window, cx, is_edit, section_id);
            }

            pub fn show_section_dialog(
                &mut self,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
                section_id: Option<String>,
                is_edit: bool,
            ) {
                self.base.show_section_dialog(window, cx, section_id, is_edit);
            }

            pub fn show_section_delete_dialog(
                &mut self,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
                section_id: String,
            ) {
                $crate::BoardBase::show_section_delete_dialog(window, cx, section_id);
            }

            pub fn duplicate_section(
                &mut self,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
                section_id: String,
            ) {
                self.base.duplicate_section(window, cx, section_id);
            }

            pub fn archive_section(
                &mut self,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
                section_id: String,
            ) {
                self.base.archive_section(window, cx, section_id);
            }
        }
    };
}

/// 将 Board 已有的同名固有方法委托给 `BoardSectionActions`
#[macro_export]
macro_rules! impl_board_section_actions {
    ($board:ty) => {
        impl $crate::ui::views::boards::board_common::BoardSectionActions for $board {
            fn show_item_dialog(
                &mut self,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
                is_edit: bool,
                section_id: Option<String>,
            ) {
                Self::show_item_dialog(self, window, cx, is_edit, section_id);
            }

            fn show_section_dialog(
                &mut self,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
                section_id: Option<String>,
                is_edit: bool,
            ) {
                Self::show_section_dialog(self, window, cx, section_id, is_edit);
            }

            fn show_section_delete_dialog(
                &mut self,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
                section_id: String,
            ) {
                Self::show_section_delete_dialog(self, window, cx, section_id);
            }

            fn duplicate_section(
                &mut self,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
                section_id: String,
            ) {
                Self::duplicate_section(self, window, cx, section_id);
            }

            fn archive_section(
                &mut self,
                window: &mut gpui::Window,
                cx: &mut gpui::Context<Self>,
                section_id: String,
            ) {
                Self::archive_section(self, window, cx, section_id);
            }
        }
    };
}

/// 显示 section 的 schedule popover（批量设置 section 内任务日期）
pub fn show_schedule_popover<V: BoardView + Render>(
    window: &mut Window,
    cx: &mut App,
    section_id: String,
    view: Entity<V>,
) {
    let store = cx.global::<TodoStore>();
    let section_items: Vec<Arc<ItemModel>> = store
        .all_items
        .iter()
        .filter(|item| item.section_id.as_deref() == Some(&section_id) && !item.checked)
        .cloned()
        .collect();

    if section_items.is_empty() {
        window.push_notification(t!("todo.section.no_schedulable").to_string(), cx);
        return;
    }

    let schedule_state = cx.new(|cx| ScheduleButtonState::new(window, cx));

    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(t!("todo.section.schedule_title").to_string())
            .overlay(true)
            .overlay_closable(true)
            .child(
                v_flex()
                    .gap_2()
                    .child(gpui::div().child(t!("todo.section.schedule_hint").to_string()))
                    .child(crate::ui::components::ScheduleButton::new(&schedule_state)),
            )
            .footer(
                gpui_component::dialog::DialogFooter::new()
                    .child(gpui_component::dialog::DialogClose::new().child(
                        Button::new("cancel").label(t!("todo.cancel").to_string()).outline(),
                    ))
                    .child(
                        gpui_component::dialog::DialogAction::new().child(
                            Button::new("schedule")
                                .label(t!("todo.section.schedule").to_string())
                                .primary(),
                        ),
                    ),
            )
            .on_ok({
                let schedule_state = schedule_state.clone();
                let section_items = section_items.clone();
                let view = view.clone();
                move |_, window, cx| {
                    let due_date = schedule_state.read(cx).due_date.clone();
                    if due_date.date.is_empty() {
                        return false;
                    }

                    let mut updated_items = Vec::new();
                    for item in &section_items {
                        let mut item_clone = (**item).clone();
                        item_clone.set_due_date(Some(due_date.clone()));
                        updated_items.push(Arc::new(item_clone));
                    }

                    let count = updated_items.len();

                    batch_update_items(updated_items, cx);

                    window.push_notification(
                        t!("todo.section.scheduled_n", count => count).to_string(),
                        cx,
                    );
                    view.update(cx, |this, cx| this.request_store_refresh(window, cx));
                    true
                }
            })
    });
}
