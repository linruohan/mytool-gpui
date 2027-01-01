use super::*;

impl TodoStory {
    pub(super) fn on_new_task(&mut self, _: &NewTask, window: &mut Window, cx: &mut Context<Self>) {
        let mut item = ItemModel::default();
        if let Some(project) = &self.active_project {
            item.project_id = Some(project.id.clone());
        }
        let item_info = cx.new(|cx| crate::ItemInfoState::new(Arc::new(item), window, cx));
        let view = cx.entity();
        crate::ui::components::show_item_dialog(
            window,
            cx,
            item_info,
            crate::ui::components::ItemDialogConfig::new(
                &t!("todo.item.new"),
                &t!("todo.add"),
                false,
            ),
            move |_item, window, cx| {
                view.update(cx, |this, cx| this.refresh_active_list(window, cx));
            },
        );
    }

    pub(super) fn on_search_tasks(
        &mut self,
        _: &SearchTasks,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_search_with("", window, cx);
    }

    pub(super) fn open_search_with(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.search_open = true;
        self.search_input.update(cx, |input, cx| {
            input.set_value(query, window, cx);
        });
        self.search_input.read(cx).focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(super) fn activate_project(&mut self, project: Arc<ProjectModel>, cx: &mut Context<Self>) {
        self.remember_leaving(&NavPlace::Project(project.id.clone()), cx);
        self.active_project = Some(project.clone());
        let store_ix = cx.global::<TodoStore>().projects.iter().position(|p| p.id == project.id);
        self.project_panel.update(cx, |panel, cx| {
            panel.update_active_index(store_ix);
            cx.notify();
        });
        self.project_items_panel.update(cx, |panel, cx| {
            panel.set_project(project.clone(), cx);
            cx.notify();
        });
        self.board_panel.update(cx, |panel, cx| {
            panel.update_active_index(None);
            cx.notify();
        });
        cx.update_global::<TodoStore, _>(|store, _| {
            store.set_active_project(Some(project));
        });
        cx.notify();
    }

    pub(super) fn jump_to_item(
        &mut self,
        item: Arc<ItemModel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.search_open = false;
        if item.checked {
            self.show_board(5, cx);
        } else if let Some(pid) = item.project_id.as_deref().filter(|id| !id.is_empty()) {
            if let Some(project) = cx.global::<TodoStore>().get_project(pid) {
                self.activate_project(project, cx);
            } else {
                self.show_board(0, cx);
            }
        } else if item.pinned {
            self.show_board(4, cx);
        } else if item.is_due_today() {
            self.show_board(1, cx);
        } else if item.due_date().is_some() {
            self.show_board(2, cx);
        } else {
            self.show_board(0, cx);
        }
        let id = item.id.clone();
        cx.update_global::<crate::core::state::ItemSelection, _>(|sel, _| sel.select_only(id));
        let view = cx.entity();
        show_existing_item_dialog(window, cx, item, move |_item, window, cx| {
            view.update(cx, |this, cx| this.refresh_active_list(window, cx));
        });
        cx.notify();
    }

    pub(super) fn on_deselect(&mut self, _: &DeselectAll, _: &mut Window, cx: &mut Context<Self>) {
        if self.search_open {
            self.search_open = false;
        }
        cx.update_global::<crate::core::state::ItemSelection, _>(|sel, _| sel.clear());
        cx.notify();
    }

    pub(super) fn on_select_all(
        &mut self,
        _: &SelectAllTasks,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.search_open {
            return;
        }
        let ids = self.visible_item_ids(cx).into_iter().collect();
        cx.update_global::<crate::core::state::ItemSelection, _>(|sel, _| sel.set_ids(ids));
        cx.notify();
    }

    pub(super) fn visible_item_ids(&self, cx: &App) -> Vec<String> {
        if self.search_open {
            let q = self.search_input.read(cx).value().to_string();
            return cx
                .global::<TodoStore>()
                .search_items(&q)
                .into_iter()
                .map(|item| item.id.clone())
                .collect();
        }
        let store = cx.global::<TodoStore>();
        let cache = cx.global::<crate::core::state::QueryCache>();
        let items = if let Some(ix) = self.board_panel.read(cx).active_index {
            match ix {
                0 => store.inbox_items_cached(cache).as_ref().clone(),
                1 => store.today_items_cached(cache).as_ref().clone(),
                2 => store.scheduled_items_cached(cache).as_ref().clone(),
                4 => store.pinned_items_cached(cache).as_ref().clone(),
                5 => store.completed_items_cached(cache).as_ref().clone(),
                _ => Vec::new(),
            }
        } else if let Some(project) = &self.active_project {
            store.items_by_project(&project.id).to_vec()
        } else {
            Vec::new()
        };
        items.into_iter().map(|item| item.id.clone()).collect()
    }

    pub(super) fn step_selection(&mut self, delta: i32, cx: &mut Context<Self>) {
        let ids = self.visible_item_ids(cx);
        let current =
            cx.global::<crate::core::state::ItemSelection>().primary_id().map(str::to_string);
        let Some(next) = crate::todo_state::step_visible_id(&ids, current.as_deref(), delta) else {
            return;
        };
        cx.update_global::<crate::core::state::ItemSelection, _>(|sel, _| sel.select_only(next));
        cx.notify();
    }

    pub(super) fn on_batch_complete(
        &mut self,
        _: &BatchCompleteSelected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let n = crate::todo_actions::batch_complete_selected(cx);
        if n > 0 {
            window.push_notification(t!("todo.batch.completed_n", count => n).to_string(), cx);
            self.refresh_active_list(window, cx);
        }
        cx.notify();
    }

    pub(super) fn on_batch_delete(
        &mut self,
        _: &BatchDeleteSelected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let n = crate::todo_actions::batch_delete_selected(cx);
        if n > 0 {
            window.push_notification(t!("todo.batch.deleted_n", count => n).to_string(), cx);
            self.refresh_active_list(window, cx);
        }
        cx.notify();
    }

    pub(super) fn on_open_settings(
        &mut self,
        _: &OpenSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        show_todo_settings_dialog(window, cx);
    }

    pub(super) fn on_open_help(
        &mut self,
        _: &OpenHelp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        show_todo_help_dialog(window, cx);
    }

    pub(super) fn on_undo_last(
        &mut self,
        _: &UndoLastTask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.search_open {
            return;
        }
        if let Some(msg) = crate::todo_actions::undo_last_task(cx) {
            window.push_notification(msg, cx);
            self.refresh_active_list(window, cx);
        }
        cx.notify();
    }

    pub(super) fn on_redo_last(
        &mut self,
        _: &RedoLastTask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.search_open {
            return;
        }
        if let Some(msg) = crate::todo_actions::redo_last_task(cx) {
            window.push_notification(msg, cx);
            self.refresh_active_list(window, cx);
        }
        cx.notify();
    }

    pub(super) fn primary_item(&self, cx: &App) -> Option<Arc<ItemModel>> {
        let id = cx.global::<crate::core::state::ItemSelection>().primary_id()?.to_string();
        cx.global::<TodoStore>().get_item(&id)
    }

    pub(super) fn on_edit_task(
        &mut self,
        _: &EditTask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(item) = self.primary_item(cx) {
            let view = cx.entity();
            show_existing_item_dialog(window, cx, item, move |_item, window, cx| {
                view.update(cx, |this, cx| this.refresh_active_list(window, cx));
            });
        }
    }

    pub(super) fn on_delete_task(
        &mut self,
        _: &DeleteTask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.primary_item(cx) else {
            return;
        };
        if !cx.global::<crate::core::state::TodoPrefs>().confirm_on_delete {
            crate::todo_actions::delete_item_optimistic(item, cx);
            window.push_notification(t!("todo.item.deleted").to_string(), cx);
            self.refresh_active_list(window, cx);
            return;
        }
        let view = cx.entity();
        crate::show_item_delete_dialog(
            window,
            cx,
            &t!("todo.item.delete_confirm"),
            move |window, cx| {
                crate::todo_actions::delete_item_optimistic(item.clone(), cx);
                view.update(cx, |this, cx| this.refresh_active_list(window, cx));
            },
        );
    }

    pub(super) fn on_toggle_complete(
        &mut self,
        _: &ToggleTaskComplete,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(item) = self.primary_item(cx) {
            crate::todo_actions::complete_item_optimistic(item.clone(), !item.checked, cx);
            window.push_notification(
                if item.checked {
                    t!("todo.item.unfinished").to_string()
                } else {
                    t!("todo.item.finished").to_string()
                },
                cx,
            );
            self.refresh_active_list(window, cx);
        }
    }

    pub(super) fn on_duplicate_task(
        &mut self,
        _: &DuplicateTask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.primary_item(cx) else {
            return;
        };
        let mut copy = (*item).clone();
        copy.id = uuid::Uuid::new_v4().to_string();
        copy.content = t!("todo.section.copy_name", name => copy.content.as_str()).to_string();
        copy.checked = false;
        copy.completed_at = None;
        crate::todo_actions::add_item_optimistic(Arc::new(copy), cx);
        window.push_notification(t!("todo.item.copied").to_string(), cx);
        self.refresh_active_list(window, cx);
    }

    pub(super) fn on_toggle_pin(
        &mut self,
        _: &ToggleTaskPin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(item) = self.primary_item(cx) {
            let pinned = !item.pinned;
            crate::todo_actions::set_item_pinned_optimistic(item, pinned, cx);
            window.push_notification(
                if pinned {
                    t!("todo.item.pinned").to_string()
                } else {
                    t!("todo.item.unpinned").to_string()
                },
                cx,
            );
            self.refresh_active_list(window, cx);
        }
    }

    pub(super) fn on_set_due_date(
        &mut self,
        _: &SetDueDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(item) = self.primary_item(cx) {
            let view = cx.entity();
            show_set_due_dialog(window, cx, item, move |window, cx| {
                view.update(cx, |this, cx| this.refresh_active_list(window, cx));
            });
        }
    }

    pub(super) fn selected_or_primary_items(&self, cx: &App) -> Vec<Arc<ItemModel>> {
        let ids: Vec<String> =
            cx.global::<crate::core::state::ItemSelection>().ids().iter().cloned().collect();
        let store = cx.global::<TodoStore>();
        let mut items: Vec<_> = ids.iter().filter_map(|id| store.get_item(id)).collect();
        if items.is_empty() {
            if let Some(item) = self.primary_item(cx) {
                items.push(item);
            }
        }
        items
    }

    pub(super) fn apply_due_preset(
        &mut self,
        preset: DueQuickPreset,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = self.selected_or_primary_items(cx);
        let n = apply_due_quick_preset(items, preset, cx);
        if n == 0 {
            return;
        }
        let msg = if n > 1 {
            t!("todo.today.rescheduled_n", count => n).to_string()
        } else {
            match preset {
                DueQuickPreset::Today => t!("todo.due.scheduled_today").to_string(),
                DueQuickPreset::Tomorrow => t!("todo.due.scheduled_tomorrow").to_string(),
                DueQuickPreset::NextWeek => t!("todo.due.scheduled_next_week").to_string(),
                DueQuickPreset::Clear => t!("todo.due.cleared").to_string(),
            }
        };
        window.push_notification(msg, cx);
        self.refresh_active_list(window, cx);
        cx.notify();
    }

    pub(super) fn on_schedule_today(
        &mut self,
        _: &ScheduleToday,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_due_preset(DueQuickPreset::Today, window, cx);
    }

    pub(super) fn on_schedule_tomorrow(
        &mut self,
        _: &ScheduleTomorrow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_due_preset(DueQuickPreset::Tomorrow, window, cx);
    }

    pub(super) fn on_schedule_next_week(
        &mut self,
        _: &ScheduleNextWeek,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_due_preset(DueQuickPreset::NextWeek, window, cx);
    }

    pub(super) fn on_clear_due_date(
        &mut self,
        _: &ClearDueDate,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_due_preset(DueQuickPreset::Clear, window, cx);
    }

    pub(super) fn on_select_previous(
        &mut self,
        _: &SelectPreviousTask,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_selection(-1, cx);
    }

    pub(super) fn on_select_next(
        &mut self,
        _: &SelectNextTask,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_selection(1, cx);
    }

    pub(super) fn on_toggle_sidebar(
        &mut self,
        _: &ToggleSidebar,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.collapsed = !self.collapsed;
        cx.notify();
    }

    pub(super) fn on_toggle_fullscreen(
        &mut self,
        _: &ToggleFullscreen,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        window.toggle_fullscreen();
    }

    pub(super) fn on_new_project(
        &mut self,
        _: &NewProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_new_project(window, cx);
    }

    pub(super) fn current_section_id(&self, cx: &App) -> Option<String> {
        let store = cx.global::<TodoStore>();
        if let Some(sid) = self
            .primary_item(cx)
            .and_then(|item| item.section_id.clone())
            .filter(|id| !id.is_empty())
        {
            if let Some(section) = store.get_section(&sid) {
                if !section.is_archived && !section.is_deleted && !section.hidded {
                    return Some(sid);
                }
            }
        }
        let mut sections = if let Some(project) = &self.active_project {
            store.sections_for_project(&project.id)
        } else if self.board_panel.read(cx).active_index == Some(0) {
            store
                .sections_in_order()
                .into_iter()
                .filter(|section| section.project_id.as_deref().unwrap_or("").is_empty())
                .collect()
        } else {
            return None;
        };
        sections.retain(|s| !s.is_archived && !s.is_deleted && !s.hidded);
        sections.first().map(|s| s.id.clone())
    }

    pub(super) fn with_inbox_board(
        &self,
        cx: &mut Context<Self>,
        f: impl FnOnce(Entity<InboxBoard>, &mut Context<Self>),
    ) {
        if self.board_panel.read(cx).active_index != Some(0) {
            return;
        }
        let Some(container) = self.board_panel.read(cx).boards.first().cloned() else {
            return;
        };
        let Some(board) = container.read(cx).inner_board() else {
            return;
        };
        if let Ok(inbox) = board.downcast::<InboxBoard>() {
            f(inbox, cx);
        }
    }

    pub(super) fn on_new_section(
        &mut self,
        _: &NewSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_project.is_some() {
            self.project_items_panel.update(cx, |panel, cx| {
                panel.show_section_dialog(window, cx, None, false);
            });
            return;
        }
        self.with_inbox_board(cx, |inbox, cx| {
            inbox.update(cx, |panel, cx| {
                panel.show_section_dialog(window, cx, None, false);
            });
        });
    }

    pub(super) fn on_edit_section(
        &mut self,
        _: &EditSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(section_id) = self.current_section_id(cx) else {
            return;
        };
        if self.active_project.is_some() {
            self.project_items_panel.update(cx, |panel, cx| {
                panel.show_section_dialog(window, cx, Some(section_id), true);
            });
            return;
        }
        self.with_inbox_board(cx, |inbox, cx| {
            inbox.update(cx, |panel, cx| {
                panel.show_section_dialog(window, cx, Some(section_id), true);
            });
        });
    }

    pub(super) fn on_delete_section(
        &mut self,
        _: &DeleteSection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(section_id) = self.current_section_id(cx) else {
            return;
        };
        if self.active_project.is_some() {
            self.project_items_panel.update(cx, |panel, cx| {
                panel.show_section_delete_dialog(window, cx, section_id);
            });
            return;
        }
        self.with_inbox_board(cx, |inbox, cx| {
            inbox.update(cx, |panel, cx| {
                panel.show_section_delete_dialog(window, cx, section_id);
            });
        });
    }

    pub(super) fn on_edit_project(
        &mut self,
        _: &EditProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_project.is_none() {
            return;
        }
        self.project_items_panel.update(cx, |panel, cx| {
            panel.show_project_edit_dialog(window, cx);
        });
    }

    pub(super) fn on_delete_project(
        &mut self,
        _: &DeleteProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.active_project.is_none() {
            return;
        }
        self.project_items_panel.update(cx, |panel, cx| {
            panel.show_project_delete_dialog(window, cx);
        });
    }

    pub(super) fn on_archive_project(
        &mut self,
        _: &ArchiveProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self.active_project.clone() else {
            return;
        };
        let mut archived = (*project).clone();
        archived.is_archived = true;
        crate::todo_actions::update_project(Arc::new(archived), cx);
        window.push_notification(t!("todo.project.archived").to_string(), cx);
        self.show_board(0, cx);
    }

    pub(super) fn on_toggle_project_favorite(
        &mut self,
        _: &ToggleProjectFavorite,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.active_project.as_ref().map(|p| p.id.clone()) else {
            return;
        };
        let Some(project) = cx.global::<TodoStore>().get_project(&id) else {
            return;
        };
        let next = !project.is_favorite;
        crate::todo_actions::set_project_favorite(project, next, cx);
        window.push_notification(
            if next {
                t!("todo.project.favorited").to_string()
            } else {
                t!("todo.project.unfavorited").to_string()
            },
            cx,
        );
        cx.notify();
    }

    pub(super) fn on_toggle_label_favorite(
        &mut self,
        _: &ToggleLabelFavorite,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(board) = self.board_panel.read(cx).labels_board(cx) else {
            return;
        };
        let panel = board.read(cx).labels_panel.clone();
        panel.update(cx, |panel, cx| {
            panel.toggle_selected_favorite(window, cx);
        });
        cx.notify();
    }
}
