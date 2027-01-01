use rust_i18n::t;

// ==================== 快捷键配置 ====================

/// 快捷键配置
#[derive(Debug, Clone)]
pub struct ShortcutConfig {
    pub action: &'static str,
    pub key: &'static str,
    pub description: &'static str,
    pub category: ShortcutCategory,
}

/// 快捷键分类
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutCategory {
    Task,
    Navigation,
    Search,
    Selection,
    Project,
    View,
}

impl ShortcutCategory {
    pub fn name(&self) -> String {
        match self {
            Self::Task => t!("todo.shortcut.cat.task").to_string(),
            Self::Navigation => t!("todo.shortcut.cat.navigation").to_string(),
            Self::Search => t!("todo.shortcut.cat.search").to_string(),
            Self::Selection => t!("todo.shortcut.cat.selection").to_string(),
            Self::Project => t!("todo.shortcut.cat.project").to_string(),
            Self::View => t!("todo.shortcut.cat.view").to_string(),
        }
    }
}

impl ShortcutConfig {
    pub fn localized_description(&self) -> String {
        match self.action {
            "NewTask" => t!("todo.item.new").to_string(),
            "EditTask" => t!("todo.item.edit").to_string(),
            "DeleteTask" => t!("todo.item.delete").to_string(),
            "ToggleTaskComplete" => t!("todo.shortcut.toggle_complete").to_string(),
            "ToggleTaskPin" => t!("todo.shortcut.toggle_pin").to_string(),
            "DuplicateTask" => t!("todo.shortcut.duplicate").to_string(),
            "AddLabel" => t!("todo.shortcut.add_label").to_string(),
            "SetDueDate" => t!("todo.due.set_title").to_string(),
            "ScheduleToday" => t!("todo.due.quick_today").to_string(),
            "ScheduleTomorrow" => t!("todo.due.quick_tomorrow").to_string(),
            "ScheduleNextWeek" => t!("todo.due.quick_next_week").to_string(),
            "ClearDueDate" => t!("todo.due.quick_clear").to_string(),
            "SetTaskPriority" => t!("todo.shortcut.cycle_priority").to_string(),
            "SetPriorityHigh" => t!("todo.shortcut.priority_high").to_string(),
            "SetPriorityMedium" => t!("todo.shortcut.priority_medium").to_string(),
            "SetPriorityLow" => t!("todo.shortcut.priority_low").to_string(),
            "SetPriorityNone" => t!("todo.shortcut.priority_none").to_string(),
            "MoveTaskToProject" => t!("todo.project.move_title").to_string(),
            "UndoLastTask" => t!("todo.shortcut.undo").to_string(),
            "RedoLastTask" => t!("todo.shortcut.redo").to_string(),
            "ShowInbox" => t!("todo.shortcut.show_inbox").to_string(),
            "ShowToday" => t!("todo.shortcut.show_today").to_string(),
            "ShowScheduled" => t!("todo.shortcut.show_scheduled").to_string(),
            "ShowCompleted" => t!("todo.shortcut.show_completed").to_string(),
            "ShowPinned" => t!("todo.shortcut.show_pinned").to_string(),
            "ShowLabels" => t!("todo.shortcut.show_labels").to_string(),
            "NextView" => t!("todo.shortcut.next_view").to_string(),
            "PreviousView" => t!("todo.shortcut.prev_view").to_string(),
            "GoBack" => t!("todo.shortcut.go_back").to_string(),
            "GoForward" => t!("todo.shortcut.go_forward").to_string(),
            "SearchTasks" => t!("todo.shortcut.search").to_string(),
            "FilterByLabel" => t!("todo.filter.labels").to_string(),
            "FilterByProject" => t!("todo.filter.projects").to_string(),
            "FilterByPriority" => t!("todo.filter.priority").to_string(),
            "ClearFilters" => t!("todo.shortcut.clear_filters").to_string(),
            "ShowAllTasks" => t!("todo.shortcut.show_all").to_string(),
            "SelectAllTasks" => t!("todo.shortcut.select_all").to_string(),
            "DeselectAll" => t!("todo.shortcut.deselect").to_string(),
            "SelectPreviousTask" => t!("todo.shortcut.select_prev").to_string(),
            "SelectNextTask" => t!("todo.shortcut.select_next").to_string(),
            "BatchCompleteSelected" => t!("todo.batch.complete").to_string(),
            "BatchDeleteSelected" => t!("todo.batch.delete").to_string(),
            "BatchMoveSelected" => t!("todo.batch.move").to_string(),
            "MoveTaskUp" => t!("todo.shortcut.move_up").to_string(),
            "MoveTaskDown" => t!("todo.shortcut.move_down").to_string(),
            "IndentTask" => t!("todo.shortcut.indent").to_string(),
            "OutdentTask" => t!("todo.shortcut.outdent").to_string(),
            "NewProject" => t!("todo.project.new").to_string(),
            "EditProject" => t!("todo.shortcut.edit_project").to_string(),
            "DeleteProject" => t!("todo.shortcut.delete_project").to_string(),
            "ArchiveProject" => t!("todo.project.archive").to_string(),
            "ToggleProjectFavorite" => t!("todo.project.favorite_toggle").to_string(),
            "ToggleLabelFavorite" => t!("todo.label.favorite_toggle").to_string(),
            "NewSection" => t!("todo.section.new").to_string(),
            "EditSection" => t!("todo.section.edit").to_string(),
            "DeleteSection" => t!("todo.section.delete").to_string(),
            "ToggleSidebar" => t!("todo.shortcut.toggle_sidebar").to_string(),
            "ToggleFullscreen" => t!("todo.shortcut.toggle_fullscreen").to_string(),
            "ZoomIn" => t!("todo.shortcut.zoom_in").to_string(),
            "ZoomOut" => t!("todo.shortcut.zoom_out").to_string(),
            "ResetZoom" => t!("todo.shortcut.reset_zoom").to_string(),
            "RefreshView" => t!("todo.shortcut.refresh").to_string(),
            "OpenSettings" => t!("todo.shortcut.open_settings").to_string(),
            "OpenHelp" => t!("todo.shortcut.open_help").to_string(),
            _ => self.description.to_string(),
        }
    }
}
