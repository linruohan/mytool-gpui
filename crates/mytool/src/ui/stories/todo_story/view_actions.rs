use super::*;

impl TodoStory {
    pub(super) fn on_show_inbox(&mut self, _: &ShowInbox, _: &mut Window, cx: &mut Context<Self>) {
        self.show_board(0, cx);
    }

    pub(super) fn on_show_today(&mut self, _: &ShowToday, _: &mut Window, cx: &mut Context<Self>) {
        self.show_board(1, cx);
    }

    pub(super) fn on_show_scheduled(
        &mut self,
        _: &ShowScheduled,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_board(2, cx);
    }

    pub(super) fn on_show_labels(
        &mut self,
        _: &ShowLabels,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_board(3, cx);
    }

    pub(super) fn on_show_pinned(
        &mut self,
        _: &ShowPinned,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_board(4, cx);
    }

    pub(super) fn on_show_completed(
        &mut self,
        _: &ShowCompleted,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_board(5, cx);
    }

    pub(super) fn on_add_label(
        &mut self,
        _: &AddLabel,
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

    pub(super) fn on_set_priority(
        &mut self,
        _: &SetTaskPriority,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let current = self.primary_item(cx).map(|item| item.priority.unwrap_or(4)).unwrap_or(4);
        let next = match current {
            1 => 2,
            2 => 3,
            3 => 4,
            _ => 1,
        };
        self.apply_priority(next, window, cx);
    }

    pub(super) fn on_set_priority_high(
        &mut self,
        _: &SetPriorityHigh,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_priority(1, window, cx);
    }

    pub(super) fn on_set_priority_medium(
        &mut self,
        _: &SetPriorityMedium,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_priority(2, window, cx);
    }

    pub(super) fn on_set_priority_low(
        &mut self,
        _: &SetPriorityLow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_priority(3, window, cx);
    }

    pub(super) fn on_set_priority_none(
        &mut self,
        _: &SetPriorityNone,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.apply_priority(4, window, cx);
    }

    pub(super) fn apply_priority(
        &mut self,
        next: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = self.selected_or_primary_items(cx);
        let updated: Vec<_> = items
            .into_iter()
            .filter(|item| item.priority.unwrap_or(4) != next)
            .map(|item| {
                let mut updated = (*item).clone();
                updated.priority = Some(next);
                Arc::new(updated)
            })
            .collect();
        if updated.is_empty() {
            return;
        }
        let label = match next {
            1 => t!("todo.priority.high").to_string(),
            2 => t!("todo.priority.medium").to_string(),
            3 => t!("todo.priority.low").to_string(),
            _ => t!("todo.priority.none").to_string(),
        };
        if updated.len() == 1 {
            crate::todo_actions::update_item_optimistic(updated.into_iter().next().unwrap(), cx);
        } else {
            crate::todo_actions::batch_update_items(updated, cx);
        }
        window.push_notification(
            t!("todo.notify.set_priority", label => label.as_str()).to_string(),
            cx,
        );
        self.refresh_active_list(window, cx);
        cx.notify();
    }

    pub(super) fn on_move_to_project(
        &mut self,
        _: &MoveTaskToProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(item) = self.primary_item(cx) {
            let view = cx.entity();
            show_move_to_project_dialog(window, cx, vec![item], move |window, cx| {
                view.update(cx, |this, cx| this.refresh_active_list(window, cx));
            });
        }
    }

    pub(super) fn on_batch_move_selected(
        &mut self,
        _: &BatchMoveSelected,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ids: Vec<String> =
            cx.global::<crate::core::state::ItemSelection>().ids().iter().cloned().collect();
        let store = cx.global::<TodoStore>();
        let mut items: Vec<_> = ids.iter().filter_map(|id| store.get_item(id)).collect();
        if items.is_empty() {
            if let Some(item) = self.primary_item(cx) {
                items.push(item);
            }
        }
        if items.is_empty() {
            return;
        }
        let view = cx.entity();
        show_move_to_project_dialog(window, cx, items, move |window, cx| {
            view.update(cx, |this, cx| this.refresh_active_list(window, cx));
        });
    }

    pub(super) fn reorder_active_task(
        &mut self,
        delta: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.primary_item(cx) else {
            return;
        };
        let id = item.id.clone();
        if self.active_project.is_some() {
            self.project_items_panel.update(cx, |panel, cx| {
                panel.reorder_by_item_id(&id, delta, window, cx);
            });
            return;
        }
        let Some(ix) = self.board_panel.read(cx).active_index else {
            return;
        };
        let Some(container) = self.board_panel.read(cx).boards.get(ix).cloned() else {
            return;
        };
        let Some(board) = container.read(cx).inner_board() else {
            return;
        };
        if let Ok(view) = board.clone().downcast::<InboxBoard>() {
            view.update(cx, |panel, cx| panel.reorder_by_item_id(&id, delta, window, cx));
            return;
        }
        if let Ok(view) = board.clone().downcast::<TodayBoard>() {
            view.update(cx, |panel, cx| panel.reorder_by_item_id(&id, delta, window, cx));
            return;
        }
        if let Ok(view) = board.clone().downcast::<ScheduledBoard>() {
            view.update(cx, |panel, cx| panel.reorder_by_item_id(&id, delta, window, cx));
            return;
        }
        if let Ok(view) = board.clone().downcast::<PinBoard>() {
            view.update(cx, |panel, cx| panel.reorder_by_item_id(&id, delta, window, cx));
            return;
        }
        if let Ok(view) = board.downcast::<CompletedBoard>() {
            view.update(cx, |panel, cx| panel.reorder_by_item_id(&id, delta, window, cx));
        }
    }

    pub(super) fn refresh_active_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_project.is_some() {
            self.project_items_panel.update(cx, |panel, cx| {
                panel.request_store_refresh(window, cx);
            });
            return;
        }
        let Some(ix) = self.board_panel.read(cx).active_index else {
            return;
        };
        let Some(container) = self.board_panel.read(cx).boards.get(ix).cloned() else {
            return;
        };
        let Some(board) = container.read(cx).inner_board() else {
            return;
        };
        if let Ok(view) = board.clone().downcast::<InboxBoard>() {
            view.update(cx, |panel, cx| panel.request_store_refresh(window, cx));
            return;
        }
        if let Ok(view) = board.clone().downcast::<TodayBoard>() {
            view.update(cx, |panel, cx| panel.request_store_refresh(window, cx));
            return;
        }
        if let Ok(view) = board.clone().downcast::<ScheduledBoard>() {
            view.update(cx, |panel, cx| panel.request_store_refresh(window, cx));
            return;
        }
        if let Ok(view) = board.clone().downcast::<PinBoard>() {
            view.update(cx, |panel, cx| panel.request_store_refresh(window, cx));
            return;
        }
        if let Ok(view) = board.downcast::<CompletedBoard>() {
            view.update(cx, |panel, cx| panel.request_store_refresh(window, cx));
        }
    }

    pub(super) fn on_move_task_up(
        &mut self,
        _: &MoveTaskUp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reorder_active_task(-1, window, cx);
    }

    pub(super) fn on_move_task_down(
        &mut self,
        _: &MoveTaskDown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reorder_active_task(1, window, cx);
    }

    pub(super) fn on_indent_task(
        &mut self,
        _: &IndentTask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.search_open {
            return;
        }
        let Some(item) = self.primary_item(cx) else {
            return;
        };
        if crate::indent_item(&item.id, cx) {
            self.refresh_active_list(window, cx);
        }
    }

    pub(super) fn on_outdent_task(
        &mut self,
        _: &OutdentTask,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.search_open {
            return;
        }
        let Some(item) = self.primary_item(cx) else {
            return;
        };
        if crate::outdent_item(&item.id, cx) {
            self.refresh_active_list(window, cx);
        }
    }

    pub(super) fn on_next_view(&mut self, _: &NextView, _: &mut Window, cx: &mut Context<Self>) {
        self.cycle_board(1, cx);
    }

    pub(super) fn on_previous_view(
        &mut self,
        _: &PreviousView,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cycle_board(-1, cx);
    }

    pub(super) fn on_go_back(&mut self, _: &GoBack, _: &mut Window, cx: &mut Context<Self>) {
        let current = self.current_place(cx);
        if let Some(dest) = self.nav.go_back(current) {
            self.apply_nav(dest, cx);
        }
    }

    pub(super) fn on_go_forward(&mut self, _: &GoForward, _: &mut Window, cx: &mut Context<Self>) {
        let current = self.current_place(cx);
        if let Some(dest) = self.nav.go_forward(current) {
            self.apply_nav(dest, cx);
        }
    }

    pub(super) fn cycle_board(&mut self, delta: i32, cx: &mut Context<Self>) {
        let current = self.board_panel.read(cx).active_index.unwrap_or(0);
        let next = (current as i32 + delta).rem_euclid(6) as usize;
        self.show_board(next, cx);
    }

    pub(super) fn on_filter_label(
        &mut self,
        _: &FilterByLabel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity();
        show_filter_label_dialog(window, cx, move |name, window, cx| {
            view.update(cx, |this, cx| {
                this.open_search_with(&name, window, cx);
            });
        });
    }

    pub(super) fn on_filter_project(
        &mut self,
        _: &FilterByProject,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        show_filter_project_dialog(window, cx, {
            let view = cx.entity();
            move |project, _window, cx| {
                view.update(cx, |this, cx| match project {
                    Some(project) => this.activate_project(project, cx),
                    None => this.show_board(0, cx),
                });
            }
        });
    }

    pub(super) fn on_filter_priority(
        &mut self,
        _: &FilterByPriority,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity();
        show_filter_priority_dialog(window, cx, move |token, window, cx| {
            view.update(cx, |this, cx| {
                this.open_search_with(token, window, cx);
            });
        });
    }

    pub(super) fn on_clear_filters(
        &mut self,
        _: &ClearFilters,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.search_open = false;
        self.search_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        cx.notify();
    }

    pub(super) fn on_show_all_tasks(
        &mut self,
        _: &ShowAllTasks,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.on_clear_filters(&ClearFilters, window, cx);
        cx.update_global::<crate::core::state::ItemSelection, _>(|sel, _| sel.clear());
        self.show_board(0, cx);
    }

    pub(super) fn on_refresh_view(
        &mut self,
        _: &RefreshView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.push_notification(t!("todo.notify.refreshed").to_string(), cx);
        self.refresh_active_list(window, cx);
        cx.notify();
    }

    pub(super) fn bump_ui_scale(
        &mut self,
        delta: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.update_global::<TodoPrefs, _>(|prefs, _| {
            prefs.apply_ui_scale_delta(delta);
        });
        window.set_rem_size(px(cx.global::<TodoPrefs>().rem_px()));
        cx.notify();
    }

    pub(super) fn on_zoom_in(&mut self, _: &ZoomIn, window: &mut Window, cx: &mut Context<Self>) {
        self.bump_ui_scale(0.1, window, cx);
    }

    pub(super) fn on_zoom_out(&mut self, _: &ZoomOut, window: &mut Window, cx: &mut Context<Self>) {
        self.bump_ui_scale(-0.1, window, cx);
    }

    pub(super) fn on_reset_zoom(
        &mut self,
        _: &ResetZoom,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.update_global::<TodoPrefs, _>(|prefs, _| {
            prefs.ui_scale = 1.0;
            prefs.save();
        });
        window.set_rem_size(px(cx.global::<TodoPrefs>().rem_px()));
        cx.notify();
    }
}
