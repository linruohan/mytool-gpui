use super::*;

impl Render for TodoStory {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let board_panel = self.board_panel.read(cx);
        let boards = board_panel.boards.clone();
        let board_active_index = board_panel.active_index;
        let project_list = cx.global::<TodoStore>().projects_for_sidebar();
        let _view = cx.entity();
        let search_query = self.search_input.read(cx).value().to_string();
        let search_hits: Arc<Vec<Arc<ItemModel>>> = if self.search_open {
            let store = cx.global::<TodoStore>();
            let version = store.version();
            let hit_cache = match &self.search_cache {
                Some((cached_query, cached_version, hits))
                    if *cached_query == search_query && *cached_version == version =>
                {
                    Some(hits.clone())
                },
                _ => None,
            };
            match hit_cache {
                Some(hits) => hits,
                None => {
                    let hits = Arc::new(store.search_items(&search_query));
                    self.search_cache = Some((search_query.clone(), version, hits.clone()));
                    hits
                },
            }
        } else {
            Arc::new(Vec::new())
        };

        let mut content = div().id("todos").flex_1().min_h_0().overflow_hidden();

        if let Some(active_ix) = board_active_index {
            if let Some(board_view) = boards.get(active_ix) {
                content = content.child(board_view.clone());
            } else {
                content = content.child(Empty);
            }
        } else {
            content = content.child(self.project_items_panel.clone());
        }

        h_flex()
            .id("todo-story")
            .key_context("TodoStory")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_new_task))
            .on_action(cx.listener(Self::on_search_tasks))
            .on_action(cx.listener(Self::on_deselect))
            .on_action(cx.listener(Self::on_select_all))
            .on_action(cx.listener(Self::on_batch_complete))
            .on_action(cx.listener(Self::on_batch_delete))
            .on_action(cx.listener(Self::on_open_settings))
            .on_action(cx.listener(Self::on_open_help))
            .on_action(cx.listener(Self::on_undo_last))
            .on_action(cx.listener(Self::on_redo_last))
            .on_action(cx.listener(Self::on_edit_task))
            .on_action(cx.listener(Self::on_delete_task))
            .on_action(cx.listener(Self::on_toggle_complete))
            .on_action(cx.listener(Self::on_duplicate_task))
            .on_action(cx.listener(Self::on_toggle_pin))
            .on_action(cx.listener(Self::on_set_due_date))
            .on_action(cx.listener(Self::on_schedule_today))
            .on_action(cx.listener(Self::on_schedule_tomorrow))
            .on_action(cx.listener(Self::on_schedule_next_week))
            .on_action(cx.listener(Self::on_clear_due_date))
            .on_action(cx.listener(Self::on_select_previous))
            .on_action(cx.listener(Self::on_select_next))
            .on_action(cx.listener(Self::on_toggle_sidebar))
            .on_action(cx.listener(Self::on_toggle_fullscreen))
            .on_action(cx.listener(Self::on_new_project))
            .on_action(cx.listener(Self::on_new_section))
            .on_action(cx.listener(Self::on_edit_section))
            .on_action(cx.listener(Self::on_delete_section))
            .on_action(cx.listener(Self::on_edit_project))
            .on_action(cx.listener(Self::on_delete_project))
            .on_action(cx.listener(Self::on_archive_project))
            .on_action(cx.listener(Self::on_toggle_project_favorite))
            .on_action(cx.listener(Self::on_toggle_label_favorite))
            .on_action(cx.listener(Self::on_show_inbox))
            .on_action(cx.listener(Self::on_show_today))
            .on_action(cx.listener(Self::on_show_scheduled))
            .on_action(cx.listener(Self::on_show_labels))
            .on_action(cx.listener(Self::on_show_pinned))
            .on_action(cx.listener(Self::on_show_completed))
            .on_action(cx.listener(Self::on_add_label))
            .on_action(cx.listener(Self::on_set_priority))
            .on_action(cx.listener(Self::on_set_priority_high))
            .on_action(cx.listener(Self::on_set_priority_medium))
            .on_action(cx.listener(Self::on_set_priority_low))
            .on_action(cx.listener(Self::on_set_priority_none))
            .on_action(cx.listener(Self::on_move_to_project))
            .on_action(cx.listener(Self::on_batch_move_selected))
            .on_action(cx.listener(Self::on_move_task_up))
            .on_action(cx.listener(Self::on_move_task_down))
            .on_action(cx.listener(Self::on_indent_task))
            .on_action(cx.listener(Self::on_outdent_task))
            .on_action(cx.listener(Self::on_next_view))
            .on_action(cx.listener(Self::on_previous_view))
            .on_action(cx.listener(Self::on_go_back))
            .on_action(cx.listener(Self::on_go_forward))
            .on_action(cx.listener(Self::on_filter_label))
            .on_action(cx.listener(Self::on_filter_project))
            .on_action(cx.listener(Self::on_filter_priority))
            .on_action(cx.listener(Self::on_clear_filters))
            .on_action(cx.listener(Self::on_show_all_tasks))
            .on_action(cx.listener(Self::on_refresh_view))
            .on_action(cx.listener(Self::on_zoom_in))
            .on_action(cx.listener(Self::on_zoom_out))
            .on_action(cx.listener(Self::on_reset_zoom))
            .size_full()
            .bg(cx.theme().background)
            .child(
                Sidebar::<SidebarMenu>::new("sidebar-story")
                    .side(self.side)
                    .collapsed(self.collapsed)
                    .w(px(248.))
                    .gap_0()
                    .p_2()
                    .board(
                        v_flex()
                            .w_full()
                            .gap_1()
                            .child(self.board_panel.clone())
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .justify_between()
                                    .px_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(t!("todo.sidebar.this_computer").to_string()),
                                    )
                                    .child(
                                        Button::new("add-project")
                                            .small()
                                            .ghost()
                                            .compact()
                                            .icon(IconName::Plus)
                                            .tooltip(t!("todo.project.new").to_string())
                                            .on_click(cx.listener(|this, ev, window, cx| {
                                                this.add_project(ev, window, cx);
                                            })),
                                    ),
                            )
                            .when(project_list.is_empty(), |this| {
                                this.child(
                                    div()
                                        .px_2()
                                        .py_1()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(t!("todo.project.empty").to_string()),
                                )
                            })
                            .children(project_list.iter().map(|(project, nested)| {
                                let count =
                                    cx.global::<TodoStore>().unchecked_project_count(&project.id);
                                let active = self
                                    .active_project
                                    .as_ref()
                                    .is_some_and(|p| p.id == project.id);
                                let story = project.clone();
                                let drag_id = project.id.clone();
                                let drop_id = project.id.clone();
                                let can_drop_id = project.id.clone();
                                let drag_name = project.name.clone();
                                let has_children =
                                    cx.global::<TodoStore>().has_child_projects(&project.id);
                                let collapsed = project.collapsed;
                                let collapse_id = project.id.clone();
                                let favorite = project.is_favorite;
                                let favorite_id = project.id.clone();
                                let favorite_project = project.clone();
                                h_flex()
                                    .id(SharedString::from(format!(
                                        "sidebar-project-{}",
                                        project.id
                                    )))
                                    .w_full()
                                    .h_7()
                                    .px_2()
                                    .when(*nested, |this| this.pl(px(22.)))
                                    .items_center()
                                    .justify_between()
                                    .rounded(cx.theme().radius)
                                    .border_l(px(2.))
                                    .border_color(
                                        if active {
                                            cx.theme().accent
                                        } else {
                                            cx.theme().border.opacity(0.0)
                                        },
                                    )
                                    .text_sm()
                                    .when(active, |this| {
                                        this.bg(cx.theme().sidebar_accent)
                                            .text_color(cx.theme().sidebar_accent_foreground)
                                    })
                                    .hover(|this| {
                                        this.bg(cx.theme().sidebar_accent.opacity(0.65))
                                    })
                                    .on_drag(
                                        ProjectDragPayload { project_id: drag_id, name: drag_name },
                                        |drag, _, _, cx| cx.new(|_| drag.clone()),
                                    )
                                    .drag_over::<ProjectDragPayload>(|style, _, _, cx| {
                                        style.bg(cx.theme().accent.opacity(0.18))
                                    })
                                    .can_drop(move |drag, _, _| {
                                        drag.downcast_ref::<ProjectDragPayload>().is_some_and(
                                            |payload| payload.project_id != can_drop_id,
                                        )
                                    })
                                    .on_drop(move |drag: &ProjectDragPayload, _, cx| {
                                        crate::todo_actions::drop_reorder_projects(
                                            &drag.project_id,
                                            &drop_id,
                                            cx,
                                        );
                                    })
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        this.activate_project(story.clone(), cx);
                                    }))
                                    .when(has_children, |this| {
                                        this.child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "collapse-project-{collapse_id}"
                                                )))
                                                .flex_shrink_0()
                                                .on_mouse_down(
                                                    gpui::MouseButton::Left,
                                                    |_, _, cx| cx.stop_propagation(),
                                                )
                                                .on_click({
                                                    let project = project.clone();
                                                    move |_, _, cx| {
                                                        cx.stop_propagation();
                                                        crate::todo_actions::set_project_collapsed(
                                                            project.clone(),
                                                            !project.collapsed,
                                                            cx,
                                                        );
                                                    }
                                                })
                                                .child(
                                                    Button::new(format!(
                                                        "collapse-project-btn-{collapse_id}"
                                                    ))
                                                    .small()
                                                    .ghost()
                                                    .compact()
                                                    .icon(if collapsed {
                                                        IconName::ChevronRight
                                                    } else {
                                                        IconName::ChevronDown
                                                    })
                                                    .tooltip(if collapsed {
                                                        t!("todo.project.expand").to_string()
                                                    } else {
                                                        t!("todo.project.collapse").to_string()
                                                    }),
                                                ),
                                        )
                                    })
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_x_hidden()
                                            .whitespace_nowrap()
                                            .child(project.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "favorite-project-{favorite_id}"
                                            )))
                                            .flex_shrink_0()
                                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                                cx.stop_propagation()
                                            })
                                            .on_click({
                                                move |_, window, cx| {
                                                    cx.stop_propagation();
                                                    let next = !favorite_project.is_favorite;
                                                    crate::todo_actions::set_project_favorite(
                                                        favorite_project.clone(),
                                                        next,
                                                        cx,
                                                    );
                                                    window.push_notification(
                                                        if next {
                                                            t!("todo.project.favorited").to_string()
                                                        } else {
                                                            t!("todo.project.unfavorited")
                                                                .to_string()
                                                        },
                                                        cx,
                                                    );
                                                }
                                            })
                                            .child(
                                                Button::new(format!(
                                                    "favorite-project-btn-{favorite_id}"
                                                ))
                                                .small()
                                                .ghost()
                                                .compact()
                                                .icon(IconName::StarOutlineThickSymbolic)
                                                .text_color(if favorite {
                                                    cx.theme().warning
                                                } else {
                                                    cx.theme().muted_foreground
                                                })
                                                .opacity(if favorite { 1.0 } else { 0.5 })
                                                .tooltip(if favorite {
                                                    t!("todo.project.unfavorite").to_string()
                                                } else {
                                                    t!("todo.project.favorite").to_string()
                                                }),
                                            ),
                                    )
                                    .when(count > 0, |this| {
                                        this.child(
                                            div()
                                                .px(px(6.))
                                                .rounded(cx.theme().radius)
                                                .bg(cx.theme().sidebar_accent)
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(count.to_string()),
                                        )
                                    })
                            })),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .bg(cx.theme().background)
                    .overflow_x_hidden()
                    .when(self.search_open, |this| {
                        this.child(
                            v_flex()
                                .w_full()
                                .px_3()
                                .py_2()
                                .gap_1()
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .child(Input::new(&self.search_input).cleanable(true))
                                .when(search_query.trim().is_empty(), |this| {
                                    this.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(t!("todo.search.hint").to_string()),
                                    )
                                })
                                .when(
                                    !search_query.trim().is_empty() && search_hits.is_empty(),
                                    |this| {
                                        this.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(t!("todo.search.empty").to_string()),
                                        )
                                    },
                                )
                                .when(!search_hits.is_empty(), |this| {
                                    this.child(
                                        div()
                                            .id("search-results")
                                            .w_full()
                                            .max_h(px(320.))
                                            .overflow_y_scrollbar()
                                            .children(search_hits.iter().cloned().enumerate().map(
                                                |(ix, item)| {
                                                    let selected = cx
                                                        .global::<crate::core::state::ItemSelection>()
                                                        .contains(&item.id);
                                                    let item_for_click = item.clone();
                                                    div()
                                                        .id(("search-hit", ix))
                                                        .w_full()
                                                        .rounded(cx.theme().radius)
                                                        .hover(|this| {
                                                            this.bg(cx.theme().sidebar_accent)
                                                        })
                                                        .on_click(cx.listener(
                                                            move |this,
                                                                  _: &ClickEvent,
                                                                  window,
                                                                  cx| {
                                                                this.jump_to_item(
                                                                    item_for_click.clone(),
                                                                    window,
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                        .child(ItemListItem::new(
                                                            ("search-hit-item", ix),
                                                            item,
                                                            selected,
                                                        ))
                                                },
                                            )),
                                    )
                                }),
                        )
                    })
                    .child(content),
            )
    }
}
