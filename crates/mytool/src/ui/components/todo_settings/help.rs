use super::*;

pub fn show_todo_help_dialog<T: Render>(window: &mut Window, cx: &mut Context<T>) {
    let lines: Vec<String> =
        [
            ShortcutCategory::Task,
            ShortcutCategory::Navigation,
            ShortcutCategory::Search,
            ShortcutCategory::Selection,
            ShortcutCategory::View,
            ShortcutCategory::Project,
        ]
        .into_iter()
        .flat_map(|cat| {
            let mut rows = vec![cat.name().to_string()];
            rows.extend(get_shortcuts_by_category(cat).into_iter().filter(is_bound_shortcut).map(
                |s| format!("  {}  {}", s.key.replace("cmd", "Ctrl"), s.localized_description()),
            ));
            rows
        })
        .collect();

    window.open_dialog(cx, move |dialog, _, cx| {
        dialog.title(t!("todo.help.title").to_string()).overlay(true).overlay_closable(true).child(
            v_flex().gap_1().p_2().w(px(420.)).max_h(px(480.)).children(lines.iter().map(|line| {
                div()
                    .text_sm()
                    .text_color(if line.starts_with("  ") {
                        cx.theme().foreground
                    } else {
                        cx.theme().muted_foreground
                    })
                    .child(line.clone())
            })),
        )
    });
}

fn is_bound_shortcut(s: &crate::core::shortcuts::ShortcutConfig) -> bool {
    matches!(
        s.action,
        "NewTask"
            | "SearchTasks"
            | "ShowInbox"
            | "ShowToday"
            | "ShowScheduled"
            | "ShowLabels"
            | "ShowPinned"
            | "ShowCompleted"
            | "SelectAllTasks"
            | "DeselectAll"
            | "BatchCompleteSelected"
            | "BatchDeleteSelected"
            | "MoveTaskUp"
            | "MoveTaskDown"
            | "IndentTask"
            | "OutdentTask"
            | "OpenSettings"
            | "OpenHelp"
            | "UndoLastTask"
            | "RedoLastTask"
            | "EditTask"
            | "DeleteTask"
            | "ToggleTaskComplete"
            | "DuplicateTask"
            | "ToggleTaskPin"
            | "SetDueDate"
            | "ScheduleToday"
            | "ScheduleTomorrow"
            | "ScheduleNextWeek"
            | "ClearDueDate"
            | "SelectPreviousTask"
            | "SelectNextTask"
            | "ToggleSidebar"
            | "NewProject"
            | "AddLabel"
            | "SetTaskPriority"
            | "SetPriorityHigh"
            | "SetPriorityMedium"
            | "SetPriorityLow"
            | "SetPriorityNone"
            | "MoveTaskToProject"
            | "BatchMoveSelected"
            | "NextView"
            | "PreviousView"
            | "GoBack"
            | "GoForward"
            | "FilterByLabel"
            | "FilterByProject"
            | "FilterByPriority"
            | "ClearFilters"
            | "ShowAllTasks"
            | "NewSection"
            | "EditSection"
            | "DeleteSection"
            | "EditProject"
            | "DeleteProject"
            | "ArchiveProject"
            | "ToggleProjectFavorite"
            | "ToggleLabelFavorite"
            | "ToggleFullscreen"
            | "ZoomIn"
            | "ZoomOut"
            | "ResetZoom"
            | "RefreshView"
    )
}
