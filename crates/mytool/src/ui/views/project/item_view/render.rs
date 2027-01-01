use super::*;

impl Render for ProjectItemsPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        let view = cx.entity().clone();
        let project_sections: Vec<_> = cx
            .global::<TodoStore>()
            .sections_for_project(&self.project.id)
            .into_iter()
            .filter(|section| !section.is_archived && !section.is_deleted && !section.hidded)
            .collect();
        let has_project_sections = !project_sections.is_empty();
        let no_section_items = &self.no_section_items;
        let section_items_map = &self.section_items_map;
        let item_rows = &self.item_rows;
        let active_index = self.active_index;
        let active_border = cx.theme().list_active_border;

        v_flex()
            .id("project-items")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &crate::MoveTaskUp, window, cx| {
                this.reorder_active(-1, window, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::MoveTaskDown, window, cx| {
                this.reorder_active(1, window, cx);
            }))
            .relative()
            .size_full()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    for row in this.item_rows.clone() {
                        row.update(cx, |row, cx| row.collapse_if_open(cx));
                    }
                    let had_active = this.active_index.take().is_some();
                    let had_multi = !cx.global::<crate::core::state::ItemSelection>().is_empty();
                    if had_multi {
                        cx.update_global::<crate::core::state::ItemSelection, _>(|sel, _| {
                            sel.clear();
                        });
                    }
                    if had_active || had_multi {
                        cx.notify();
                    }
                }),
            )
            .gap(VisualHierarchy::spacing(4.0))
            .child(
                h_flex()
                    .id("header")
                    .justify_between()
                    .items_center()
                    .px(gpui::px(24.))
                    .pt(gpui::px(18.))
                    .pb(gpui::px(8.))
                    .child(
                        h_flex()
                            .items_center()
                            .gap(VisualHierarchy::spacing(2.0))
                            .child(div().text_xl().font_semibold().child(self.project.name.clone()))
                            .when(!self.item_rows.is_empty(), |this| {
                                this.child(
                                    div()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(self.item_rows.len().to_string()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(VisualHierarchy::spacing(2.0))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .when(has_project_sections, |this| {
                                this.child(
                                    Button::new("add-item-to-section")
                                        .small()
                                        .ghost()
                                        .compact()
                                        .icon(IconName::FolderOpen)
                                        .tooltip(t!("todo.project.add_to_section").to_string())
                                        .dropdown_menu({
                                            let view = view.clone();
                                            let project_id = self.project.id.clone();
                                            move |mut this, window, cx| {
                                                let project_sections: Vec<(String, String)> = cx
                                                    .global::<TodoStore>()
                                                    .sections
                                                    .iter()
                                                    .filter(|s| {
                                                        s.project_id.as_deref() == Some(&project_id)
                                                    })
                                                    .map(|s| (s.name.clone(), s.id.clone()))
                                                    .collect();
                                                for (section_name, section_id) in project_sections {
                                                    this = this.item(
                                                        PopupMenuItem::new(section_name).on_click(
                                                            window.listener_for(
                                                                &view,
                                                                move |this, _, window, cx| {
                                                                    this.show_item_dialog(
                                                                        window,
                                                                        cx,
                                                                        false,
                                                                        Some(section_id.clone()),
                                                                    );
                                                                    cx.notify();
                                                                },
                                                            ),
                                                        ),
                                                    );
                                                }

                                                this
                                            }
                                        }),
                                )
                            })
                            .child(
                                Button::new("section-actions")
                                    .small()
                                    .ghost()
                                    .compact()
                                    .icon(IconName::PlusLargeSymbolic)
                                    .tooltip(t!("todo.section.new").to_string())
                                    .on_click({
                                        let view = view.clone();
                                        move |_event, window, cx| {
                                            view.update(cx, |this, cx| {
                                                this.show_section_dialog(window, cx, None, false);
                                                cx.notify();
                                            })
                                        }
                                    }),
                            )
                            .child(
                                Button::new("project-more")
                                    .small()
                                    .ghost()
                                    .compact()
                                    .icon(IconName::EllipsisVertical)
                                    .tooltip(t!("todo.more").to_string())
                                    .dropdown_menu({
                                        let view = view.clone();
                                        move |this, window, _cx| {
                                            let view = view.clone();
                                            this.item(
                                                PopupMenuItem::new(
                                                    t!("todo.project.edit").to_string(),
                                                )
                                                .on_click(window.listener_for(
                                                    &view,
                                                    |this, _, window, cx| {
                                                        this.show_project_edit_dialog(window, cx);
                                                        cx.notify();
                                                    },
                                                )),
                                            )
                                            .item(
                                                PopupMenuItem::new(
                                                    t!("todo.project.child_new").to_string(),
                                                )
                                                .on_click(window.listener_for(
                                                    &view,
                                                    |this, _, window, cx| {
                                                        this.show_child_project_dialog(window, cx);
                                                        cx.notify();
                                                    },
                                                )),
                                            )
                                            .separator()
                                            .item(
                                                PopupMenuItem::new(
                                                    t!("todo.project.delete").to_string(),
                                                )
                                                .on_click(window.listener_for(
                                                    &view,
                                                    |this, _, window, cx| {
                                                        this.show_project_delete_dialog(window, cx);
                                                        cx.notify();
                                                    },
                                                )),
                                            )
                                        }
                                    }),
                            ),
                    ),
            )
            .child(board_common::render_batch_bar(view.clone(), cx))
            .child(
                v_flex().flex_1().overflow_y_scrollbar().child(
                    v_flex()
                        .gap(VisualHierarchy::spacing(2.0))
                        .px_4()
                        .pt_1()
                        .pb(board_common::FAB_BOTTOM_PAD)
                        .when(item_rows.is_empty() && !has_project_sections, |this| {
                            this.child(board_renderer::render_empty_placeholder(
                                cx,
                                IconName::FolderOpen,
                                t!("todo.empty.add_tasks").to_string(),
                                t!("todo.empty.add_hint").to_string(),
                            ))
                        })
                        .when(!self.pinned_items.is_empty(), |this| {
                            this.child(board_section(t!("todo.board.pin").to_string()).child(
                                board_renderer::render_item_list(
                                    &self.pinned_items,
                                    item_rows,
                                    active_index,
                                    active_border,
                                    view.clone(),
                                    cx,
                                ),
                            ))
                        })
                        .when(!no_section_items.is_empty(), |this| {
                            if has_project_sections {
                                this.child(board_renderer::render_no_section_block(
                                    no_section_items,
                                    item_rows,
                                    active_index,
                                    active_border,
                                    view.clone(),
                                    true,
                                    cx,
                                ))
                            } else {
                                this.child(board_renderer::render_item_list(
                                    no_section_items,
                                    item_rows,
                                    active_index,
                                    active_border,
                                    view.clone(),
                                    cx,
                                ))
                            }
                        })
                        .children(project_sections.iter().map(|sec| {
                            let items =
                                section_items_map.get(&sec.id).map(|v| v.as_slice()).unwrap_or(&[]);
                            board_renderer::render_section_block(
                                sec.name.clone(),
                                sec.id.clone(),
                                items,
                                item_rows,
                                active_index,
                                active_border,
                                view.clone(),
                                cx,
                            )
                        })),
                ),
            )
            .child(board_common::render_add_task_fab(
                "fab-add-project",
                cx.listener(|this, _, window, cx| {
                    this.show_item_dialog(window, cx, false, None);
                }),
            ))
    }
}
