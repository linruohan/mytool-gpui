use super::*;

impl Render for ItemInfoState {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let selected_labels = self.selected_labels(cx);
        let has_sections = self
            .section_state
            .read(cx)
            .sections
            .as_ref()
            .is_some_and(|sections| !sections.is_empty());

        let colors = SemanticColors::from_theme(cx);
        let pinned_color = if self.state_manager.item.pinned {
            colors.status_pinned
        } else {
            cx.theme().muted_foreground
        };
        let has_date = !self.schedule_button_state.read(cx).due_date.date.is_empty();
        let label_popover = self.label_popover_list.clone();
        let muted = cx.theme().muted_foreground;

        div()
            .id("item-info-body")
            .w_full()
            .on_mouse_down(gpui::MouseButton::Left, |_event, _window, cx| {
                cx.stop_propagation();
            })
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                v_flex()
                    .w_full()
                    .gap_2()
                    .child(
                        h_flex()
                            .w_full()
                            .items_start()
                            .gap_2()
                            .child(
                                Checkbox::new(format!(
                                    "item-checked-{}",
                                    self.state_manager.item.id
                                ))
                                .checked(self.state_manager.item.checked)
                                .on_click(cx.listener(Self::toggle_finished)),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_1()
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .items_center()
                                            .gap_1()
                                            .child(
                                                Input::new(&self.name_input)
                                                    .appearance(false)
                                                    .focus_bordered(false)
                                                    .flex_1()
                                                    .min_w_0(),
                                            )
                                            .child(
                                                Button::new("item-pin")
                                                    .small()
                                                    .ghost()
                                                    .compact()
                                                    .icon(IconName::PinSymbolic)
                                                    .text_color(pinned_color)
                                                    .tooltip(if self.state_manager.item.pinned {
                                                        t!("todo.item.unpin").to_string()
                                                    } else {
                                                        t!("todo.item.pin").to_string()
                                                    })
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        let item = this.state_manager.item.clone();
                                                        let pinned = !item.pinned;
                                                        this.state_manager.set_pinned(pinned);
                                                        set_item_pinned_optimistic(
                                                            item, pinned, cx,
                                                        );
                                                        cx.emit(ItemInfoEvent::Updated());
                                                        cx.notify();
                                                    })),
                                            )
                                            .when(
                                                self.state_manager.save_status
                                                    != SaveItemStatus::Idle,
                                                |this| match self.state_manager.save_status {
                                                    SaveItemStatus::Saving => this.child(
                                                        Spinner::new()
                                                            .small()
                                                            .color(cx.theme().warning),
                                                    ),
                                                    SaveItemStatus::Succeeded => {
                                                        this.child(Tag::success().small().child(
                                                            t!("todo.notify.saved").to_string(),
                                                        ))
                                                    },
                                                    SaveItemStatus::Failed => this.child(
                                                        Tag::danger().small().child(
                                                            t!("todo.notify.save_failed")
                                                                .to_string(),
                                                        ),
                                                    ),
                                                    _ => this,
                                                },
                                            )
                                            .child(
                                                Button::new("collapse-item")
                                                    .small()
                                                    .ghost()
                                                    .compact()
                                                    .icon(IconName::ChevronUp)
                                                    .tooltip(t!("todo.item.collapse").to_string())
                                                    .on_click(cx.listener(|_, _, _, cx| {
                                                        cx.emit(ItemInfoEvent::Collapse());
                                                    })),
                                            ),
                                    )
                                    .child(
                                        Textarea::new(&self.desc_input)
                                            .appearance(false)
                                            .bordered(false)
                                            .text_sm()
                                            .text_color(muted),
                                    )
                                    .when(!selected_labels.is_empty(), |this| {
                                        this.child(h_flex().gap_1().flex_wrap().children(
                                            selected_labels.iter().map(|label| {
                                                let popover = label_popover.clone();
                                                let remove_popover = label_popover.clone();
                                                let label_id = label.id.clone();
                                                let chip_id =
                                                    format!("edit-label-chip-{}", label.id);
                                                h_flex()
                                                    .id(chip_id)
                                                    .items_center()
                                                    .gap_1()
                                                    .cursor_pointer()
                                                    .on_click(move |_, window, cx| {
                                                        popover.update(cx, |this, cx| {
                                                            this.list_popover_open = true;
                                                            this.label_list.update(
                                                                cx,
                                                                |list, cx| {
                                                                    list.focus(window, cx);
                                                                },
                                                            );
                                                            cx.notify();
                                                        });
                                                    })
                                                    .child(label_chip(
                                                        label.name.clone(),
                                                        &label.color,
                                                    ))
                                                    .child(
                                                        div()
                                                            .id(format!(
                                                                "remove-label-{}",
                                                                label_id
                                                            ))
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                |_, _, cx| cx.stop_propagation(),
                                                            )
                                                            .on_click(move |_, _, cx| {
                                                                cx.stop_propagation();
                                                                remove_popover.update(
                                                                    cx,
                                                                    |this, cx| {
                                                                        this.remove_label_id(
                                                                            &label_id, cx,
                                                                        );
                                                                    },
                                                                );
                                                            })
                                                            .child(
                                                                Button::new(format!(
                                                                    "remove-label-btn-{}",
                                                                    label.id
                                                                ))
                                                                .small()
                                                                .ghost()
                                                                .compact()
                                                                .icon(IconName::UserTrashSymbolic)
                                                                .tooltip(
                                                                    t!("todo.label.delete")
                                                                        .to_string(),
                                                                ),
                                                            ),
                                                    )
                                            }),
                                        ))
                                    }),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .pl(px(28.))
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .min_w_0()
                                    .child(ScheduleButton::new(&self.schedule_button_state))
                                    .when(has_date, |this| {
                                        this.child(RecurrencyButton::new(
                                            &self.recurrency_button_state,
                                        ))
                                    })
                                    .child(
                                        ProjectButton::new(&self.project_state)
                                            .max_w(px(140.))
                                            .flex_shrink_0(),
                                    )
                                    .when(has_sections, |this| {
                                        this.child(
                                            SectionButton::new(&self.section_state)
                                                .max_w(px(120.))
                                                .flex_shrink_0(),
                                        )
                                    }),
                            )
                            .child(
                                h_flex()
                                    .gap_1()
                                    .items_center()
                                    .flex_shrink_0()
                                    .when(!self.state_manager.item.is_subtask(), |this| {
                                        this.child(
                                            Button::new("add-subtask")
                                                .small()
                                                .ghost()
                                                .compact()
                                                .icon(IconName::Plus)
                                                .tooltip(t!("todo.item.add_subtask").to_string())
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.add_subtask(window, cx);
                                                })),
                                        )
                                    })
                                    .child(AttachmentButton::new(&self.attachment_state))
                                    .child(self.label_popover_list.clone())
                                    .child(PriorityButton::new(&self.priority_state))
                                    .child(ReminderButton::new(&self.reminder_state)),
                            ),
                    ),
            )
    }
}

#[derive(IntoElement)]
pub struct ItemInfo {
    id: ElementId,
    style: StyleRefinement,
    size: Size,
    state: Entity<ItemInfoState>,
}

impl Sizable for ItemInfo {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}
impl Focusable for ItemInfo {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.state.focus_handle(cx)
    }
}

impl Styled for ItemInfo {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ItemInfo {
    pub fn new(state: &Entity<ItemInfoState>) -> Self {
        Self {
            id: ("item-info", state.entity_id()).into(),
            state: state.clone(),
            size: Size::default(),
            style: StyleRefinement::default(),
        }
    }
}

impl RenderOnce for ItemInfo {
    fn render(self, _: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .id(self.id.clone())
            .key_context(CONTEXT)
            // 移除 track_focus，让子组件（输入框）自己管理焦点
            .w_full()
            .refine_style(&self.style)
            .child(self.state.clone())
    }
}
