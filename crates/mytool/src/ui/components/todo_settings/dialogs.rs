use super::*;

#[derive(Clone, Copy)]
pub enum DueQuickPreset {
    Today,
    Tomorrow,
    NextWeek,
    Clear,
}

pub fn apply_due_quick_preset(
    items: Vec<Arc<ItemModel>>,
    preset: DueQuickPreset,
    cx: &mut App,
) -> usize {
    if items.is_empty() {
        return 0;
    }
    let today = todos::utils::today_local();
    let updated: Vec<Arc<ItemModel>> = items
        .into_iter()
        .map(|item| {
            let mut model = (*item).clone();
            match preset {
                DueQuickPreset::Clear => model.set_due_date(None),
                _ => {
                    let date = match preset {
                        DueQuickPreset::Today => today,
                        DueQuickPreset::Tomorrow => today.tomorrow().unwrap_or(today),
                        DueQuickPreset::NextWeek => {
                            today.checked_add(jiff::Span::new().days(7)).unwrap_or(today)
                        },
                        DueQuickPreset::Clear => unreachable!(),
                    };
                    let due = model
                        .due_date()
                        .unwrap_or_else(DueDate::default)
                        .replacing_calendar_date(date);
                    model.set_due_date(Some(due));
                },
            }
            Arc::new(model)
        })
        .collect();
    let n = updated.len();
    batch_update_items(updated, cx);
    n
}

pub fn show_set_due_dialog<T, F>(
    window: &mut Window,
    cx: &mut Context<T>,
    item: Arc<ItemModel>,
    on_done: F,
) where
    T: Render,
    F: Fn(&mut Window, &mut App) + Clone + 'static,
{
    let picker = cx.new(|cx| {
        let mut picker = DatePickerState::new(window, cx);
        if let Some(date) = item.due_date_naive() {
            picker.set_date(date, window, cx);
        }
        picker
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(t!("todo.due.set_title").to_string())
            .overlay(true)
            .overlay_closable(true)
            .child(
                DatePicker::new(&picker)
                    .cleanable(true)
                    .placeholder(t!("todo.due.placeholder").to_string()),
            )
            .on_ok({
                let picker = picker.clone();
                let item = item.clone();
                let on_done = on_done.clone();
                move |_, window, cx| {
                    let ymd = picker.read(cx).date().format("%Y-%m-%d").map(|s| s.to_string());
                    let mut updated = (*item).clone();
                    match ymd.and_then(|ymd| todos::utils::parse_date(&ymd)) {
                        Some(date) => {
                            let due = item
                                .due_date()
                                .unwrap_or_else(DueDate::default)
                                .replacing_calendar_date(date);
                            updated.set_due_date(Some(due));
                        },
                        None => updated.set_due_date(None),
                    }
                    update_item_optimistic(Arc::new(updated), cx);
                    window.push_notification(t!("todo.due.updated").to_string(), cx);
                    on_done(window, cx);
                    true
                }
            })
    });
}

pub fn show_move_to_project_dialog<T, F>(
    window: &mut Window,
    cx: &mut Context<T>,
    items: Vec<Arc<ItemModel>>,
    on_done: F,
) where
    T: Render,
    F: Fn(&mut Window, &mut App) + Clone + 'static,
{
    if items.is_empty() {
        return;
    }
    let count = items.len();
    let projects = cx.global::<TodoStore>().projects_for_sidebar();
    window.open_dialog(cx, move |dialog, _, _cx| {
        dialog
            .title(t!("todo.project.move_title").to_string())
            .overlay(true)
            .overlay_closable(true)
            .child(
                v_flex()
                    .gap_1()
                    .p_2()
                    .w(px(280.))
                    .max_h(px(360.))
                    .child({
                        let items = items.clone();
                        let on_done = on_done.clone();
                        Button::new("move-inbox")
                            .small()
                            .ghost()
                            .label(t!("todo.board.inbox").to_string())
                            .on_click(move |_, window, cx| {
                                apply_move_to_project(&items, None, cx);
                                window.push_notification(
                                    if count == 1 {
                                        t!("todo.project.moved_inbox").to_string()
                                    } else {
                                        t!("todo.project.moved_inbox_n", count => count).to_string()
                                    },
                                    cx,
                                );
                                on_done(window, cx);
                                window.close_dialog(cx);
                            })
                    })
                    .children(projects.iter().enumerate().map(|(ix, (project, nested))| {
                        let items = items.clone();
                        let on_done = on_done.clone();
                        let project = project.clone();
                        let label = if *nested {
                            format!("  {}", project.name)
                        } else {
                            project.name.clone()
                        };
                        Button::new(("move-project", ix)).small().ghost().label(label).on_click(
                            move |_, window, cx| {
                                apply_move_to_project(&items, Some(project.id.clone()), cx);
                                window.push_notification(
                                    if count == 1 {
                                        t!("todo.project.moved", name => project.name.as_str())
                                            .to_string()
                                    } else {
                                        t!("todo.project.moved_n", count => count, name => project.name.as_str())
                                            .to_string()
                                    },
                                    cx,
                                );
                                on_done(window, cx);
                                window.close_dialog(cx);
                            },
                        )
                    })),
            )
    });
}

fn apply_move_to_project(items: &[Arc<ItemModel>], project_id: Option<String>, cx: &mut App) {
    let updated = items
        .iter()
        .map(|item| {
            let mut next = (**item).clone();
            next.project_id = project_id.clone();
            next.section_id = None;
            Arc::new(next)
        })
        .collect();
    batch_update_items(updated, cx);
}

pub fn show_filter_label_dialog<T: Render, F>(window: &mut Window, cx: &mut Context<T>, on_pick: F)
where
    F: Fn(String, &mut Window, &mut App) + Clone + 'static,
{
    let labels = cx.global::<TodoStore>().labels_for_picker();
    if labels.is_empty() {
        window.push_notification(t!("todo.empty.labels_title").to_string(), cx);
        return;
    }
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(t!("todo.filter.labels").to_string())
            .overlay(true)
            .overlay_closable(true)
            .child(v_flex().gap_1().p_2().w(px(260.)).max_h(px(360.)).children(
                labels.iter().enumerate().map(|(ix, label)| {
                    let name = label.name.clone();
                    let on_pick = on_pick.clone();
                    Button::new(("filter-label", ix)).small().ghost().label(name.clone()).on_click(
                        move |_, window, cx| {
                            on_pick(name.clone(), window, cx);
                            window.close_dialog(cx);
                        },
                    )
                }),
            ))
    });
}

pub fn show_filter_project_dialog<T: Render, F>(
    window: &mut Window,
    cx: &mut Context<T>,
    on_pick: F,
) where
    F: Fn(Option<Arc<todos::entity::ProjectModel>>, &mut Window, &mut App) + Clone + 'static,
{
    let projects = cx.global::<TodoStore>().projects_for_sidebar();
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(t!("todo.filter.projects").to_string())
            .overlay(true)
            .overlay_closable(true)
            .child(
                v_flex()
                    .gap_1()
                    .p_2()
                    .w(px(280.))
                    .max_h(px(360.))
                    .child({
                        let on_pick = on_pick.clone();
                        Button::new("filter-inbox")
                            .small()
                            .ghost()
                            .label(t!("todo.board.inbox").to_string())
                            .on_click(move |_, window, cx| {
                                on_pick(None, window, cx);
                                window.close_dialog(cx);
                            })
                    })
                    .children(projects.iter().enumerate().map(|(ix, (project, nested))| {
                        let project = project.clone();
                        let on_pick = on_pick.clone();
                        let label = if *nested {
                            format!("  {}", project.name)
                        } else {
                            project.name.clone()
                        };
                        Button::new(("filter-project", ix)).small().ghost().label(label).on_click(
                            move |_, window, cx| {
                                on_pick(Some(project.clone()), window, cx);
                                window.close_dialog(cx);
                            },
                        )
                    })),
            )
    });
}

pub fn show_filter_priority_dialog<T: Render, F>(
    window: &mut Window,
    cx: &mut Context<T>,
    on_pick: F,
) where
    F: Fn(&'static str, &mut Window, &mut App) + Clone + 'static,
{
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(t!("todo.filter.priority").to_string())
            .overlay(true)
            .overlay_closable(true)
            .child(
                v_flex().gap_1().p_2().w(px(220.)).children(
                    [
                        (ItemPriority::HIGH, "p1", t!("todo.priority.high").to_string()),
                        (ItemPriority::MEDIUM, "p2", t!("todo.priority.medium").to_string()),
                        (ItemPriority::LOW, "p3", t!("todo.priority.low").to_string()),
                        (ItemPriority::NONE, "p4", t!("todo.priority.none").to_string()),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(ix, (_p, token, label))| {
                        let on_pick = on_pick.clone();
                        Button::new(("filter-priority", ix)).small().ghost().label(label).on_click(
                            move |_, window, cx| {
                                on_pick(token, window, cx);
                                window.close_dialog(cx);
                            },
                        )
                    }),
                ),
            )
    });
}
