use std::{option::Option, sync::Arc};

use gpui::{prelude::*, *};
use gpui_component::{
    ActiveTheme, Side, Sizable, WindowExt,
    button::{Button, ButtonVariants},
    h_flex,
    input::{Input, InputEvent, InputState},
    scroll::ScrollableElement,
    sidebar::{Sidebar, SidebarMenu},
    switch::Switch,
    v_flex,
};
use gpui_kit::assets::IconName;
use rust_i18n::t;
use serde::Deserialize;
use todos::entity::{ItemModel, ProjectModel};

use crate::{
    AddLabel, ArchiveProject, BatchCompleteSelected, BatchDeleteSelected, BatchMoveSelected,
    BoardPanel, BoardView, ClearDueDate, ClearFilters, CompletedBoard, DeleteProject,
    DeleteSection, DeleteTask, DeselectAll, DuplicateTask, EditProject, EditSection, EditTask,
    FilterByLabel, FilterByPriority, FilterByProject, GoBack, GoForward, InboxBoard, IndentTask,
    ItemListItem, MoveTaskDown, MoveTaskToProject, MoveTaskUp, NewProject, NewSection, NewTask,
    NextView, OpenHelp, OpenSettings, OutdentTask, PinBoard, PreviousView, ProjectEvent,
    ProjectItemEvent, ProjectItemsPanel, ProjectsPanel, RedoLastTask, RefreshView, ResetZoom,
    ScheduleNextWeek, ScheduleToday, ScheduleTomorrow, ScheduledBoard, SearchTasks, SelectAllTasks,
    SelectNextTask, SelectPreviousTask, SetDueDate, SetPriorityHigh, SetPriorityLow,
    SetPriorityMedium, SetPriorityNone, SetTaskPriority, ShowAllTasks, ShowCompleted, ShowInbox,
    ShowLabels, ShowPinned, ShowScheduled, ShowToday, TodayBoard, ToggleFullscreen,
    ToggleLabelFavorite, ToggleProjectFavorite, ToggleSidebar, ToggleTaskComplete, ToggleTaskPin,
    UndoLastTask, ZoomIn, ZoomOut, play_success_sound,
    todo_state::{NavHistory, NavPlace, TodoPrefs, TodoStore},
    ui::components::{
        DueQuickPreset, apply_due_quick_preset, show_existing_item_dialog,
        show_filter_label_dialog, show_filter_priority_dialog, show_filter_project_dialog,
        show_move_to_project_dialog, show_set_due_dialog, show_todo_help_dialog,
        show_todo_settings_dialog,
    },
};

#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = todo_story, no_json)]
pub struct SelectTodo(SharedString);

#[derive(Clone)]
struct ProjectDragPayload {
    project_id: String,
    name: String,
}

impl Render for ProjectDragPayload {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = if self.name.is_empty() { self.project_id.clone() } else { self.name.clone() };
        div()
            .px_3()
            .py_1()
            .rounded_md()
            .bg(cx.theme().popover)
            .border_1()
            .border_color(cx.theme().border)
            .shadow_md()
            .text_sm()
            .max_w(px(220.))
            .child(label)
    }
}

pub struct TodoStory {
    collapsed: bool,
    click_to_open_submenu: bool,
    side: Side,
    focus_handle: gpui::FocusHandle,
    _subscriptions: Vec<Subscription>,
    // 所有看板
    board_panel: Entity<BoardPanel>,
    // projects
    project_panel: Entity<ProjectsPanel>,
    active_project: Option<Arc<ProjectModel>>,
    project_items_panel: Entity<ProjectItemsPanel>,
    search_open: bool,
    search_input: Entity<InputState>,
    nav: NavHistory,
    nav_restoring: bool,
    /// 搜索结果缓存：(query, store_version, hits)
    search_cache: Option<(String, usize, Arc<Vec<Arc<ItemModel>>>)>,
}

impl super::Mytool for TodoStory {
    fn title() -> String {
        t!("todo.story.title").to_string()
    }

    fn description() -> String {
        t!("todo.story.description").to_string()
    }

    fn paddings() -> Pixels {
        px(0.)
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}
impl Focusable for TodoStory {
    fn focus_handle(&self, _: &gpui::App) -> gpui::FocusHandle {
        self.focus_handle.clone()
    }
}
impl TodoStory {
    pub fn new(_init_story: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let project_panel = ProjectsPanel::view(window, cx);
        let project_items_panel = ProjectItemsPanel::view(window, cx);
        let board_panel = BoardPanel::view(window, cx);
        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t!("todo.search.placeholder").to_string())
        });
        let mut _subscriptions = vec![
            cx.subscribe(&search_input, |_, _, e, cx| {
                if let InputEvent::Change = e {
                    cx.notify();
                }
            }),
            cx.subscribe(&project_panel, |this: &mut Self, _, event: &ProjectEvent, cx| {
                this.project_panel.update(cx, |project_panel, cx| {
                    project_panel.handle_project_event(event, cx);
                });
            }),
            cx.subscribe(
                &project_items_panel,
                |view: &mut Self, _, event: &ProjectItemEvent, cx| {
                    view.project_items_panel.update(cx, |project_items_panel, cx| {
                        project_items_panel.handle_project_item_event(event, cx);
                    });
                },
            ),
            // 监听 TodoStore 的变化，当 active_project 变化时更新 UI
            // 🚀 7.0修复：此观察者保持不变（问题在 InboxBoard 的 observe_global 中）
            cx.observe_global::<TodoStore>(|this, cx| {
                let mask = *cx.global::<TodoStore>().peek_change_mask();
                let active_project = cx.global::<TodoStore>().active_project.clone();
                if mask.items_changed
                    || mask.projects_changed
                    || mask.sections_changed
                    || mask.labels_changed
                {
                    cx.notify();
                }

                // 检查 active_project 是否变化
                match &active_project {
                    Some(active_project) => {
                        // 检查是否与当前 active_project 不同
                        let is_different = this
                            .active_project
                            .as_ref()
                            .map(|p| p.id != active_project.id)
                            .unwrap_or(true);

                        if is_different {
                            tracing::debug!(
                                "TodoStory: 检测到 active_project 变化，切换到项目: {}",
                                active_project.name
                            );

                            // 提前克隆需要的数据，避免借用冲突
                            let active_project_clone = active_project.clone();
                            this.remember_leaving(
                                &NavPlace::Project(active_project_clone.id.clone()),
                                cx,
                            );

                            // 找到新项目在列表中的索引
                            let new_index = cx
                                .global::<TodoStore>()
                                .projects
                                .iter()
                                .position(|p| p.id == active_project_clone.id);

                            // 更新 TodoStory 的 active_project
                            this.active_project = Some(active_project_clone.clone());

                            // 更新 project_panel 的 active_index
                            this.project_panel.update(cx, |panel, cx| {
                                panel.update_active_index(new_index);
                                cx.notify();
                            });

                            // 更新 project_items_panel
                            this.project_items_panel.update(cx, |panel, cx| {
                                panel.set_project(active_project_clone.clone(), cx);
                                cx.notify();
                            });

                            // 清除 board_panel 的选中状态
                            this.board_panel.update(cx, |panel, cx| {
                                panel.update_active_index(None);
                                cx.notify();
                            });

                            cx.notify();
                        }
                    },
                    None => {
                        // active_project 为 None，表示所有项目都被删除
                        // 检查之前是否有活跃项目
                        if this.active_project.is_some() {
                            tracing::debug!("TodoStory: 所有项目已删除，切换到 Inbox 视图");

                            this.remember_leaving(&NavPlace::Board(0), cx);
                            // 清除 TodoStory 的 active_project
                            this.active_project = None;

                            // 清除 project_panel 的 active_index
                            this.project_panel.update(cx, |panel, cx| {
                                panel.update_active_index(None);
                                cx.notify();
                            });

                            // 切换到 Inbox 视图（board_panel 的第一个视图，索引为 0）
                            this.board_panel.update(cx, |panel, cx| {
                                panel.update_active_index(Some(0));
                                cx.notify();
                            });

                            cx.notify();
                        }
                    },
                }
            }),
        ];
        let startup = (cx.global::<TodoPrefs>().startup_board as usize).min(5);
        board_panel.update(cx, |panel, _| {
            panel.update_active_index(Some(startup));
        });
        Self {
            collapsed: false,
            active_project: None,
            focus_handle: cx.focus_handle(),
            _subscriptions,
            board_panel,
            project_panel,
            project_items_panel,
            click_to_open_submenu: false,
            side: Side::Left,
            search_open: false,
            search_cache: None,
            search_input,
            nav: NavHistory::default(),
            nav_restoring: false,
        }
    }

    fn current_place(&self, cx: &App) -> NavPlace {
        if let Some(project) = &self.active_project {
            NavPlace::Project(project.id.clone())
        } else {
            NavPlace::Board(self.board_panel.read(cx).active_index.unwrap_or(0))
        }
    }

    fn remember_leaving(&mut self, arriving: &NavPlace, cx: &App) {
        if self.nav_restoring {
            return;
        }
        let leaving = self.current_place(cx);
        self.nav.record_leaving(leaving, arriving);
    }

    fn apply_nav(&mut self, place: NavPlace, cx: &mut Context<Self>) {
        self.nav_restoring = true;
        match place {
            NavPlace::Board(index) => self.show_board(index, cx),
            NavPlace::Project(id) => {
                if let Some(project) = cx.global::<TodoStore>().get_project(&id) {
                    self.activate_project(project, cx);
                } else {
                    self.show_board(0, cx);
                }
            },
        }
        self.nav_restoring = false;
    }

    fn show_board(&mut self, index: usize, cx: &mut Context<Self>) {
        self.remember_leaving(&NavPlace::Board(index), cx);
        self.active_project = None;
        self.project_panel.update(cx, |panel, cx| {
            panel.update_active_index(None);
            cx.notify();
        });
        self.board_panel.update(cx, |panel, cx| {
            panel.update_active_index(Some(index));
            cx.notify();
        });
        cx.update_global::<TodoStore, _>(|store, _| {
            store.set_active_project(None);
        });
        cx.notify();
    }

    #[allow(unused)]
    fn render_content(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex().gap_3().child(
            h_flex()
                .gap_3()
                .child(
                    Switch::new("side")
                        .label("Placement Right")
                        .checked(self.side.is_right())
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.side = if *checked { Side::Right } else { Side::Left };
                            cx.notify();
                        })),
                )
                .child(
                    Switch::new("click-to-open")
                        .checked(self.click_to_open_submenu)
                        .label("Click to open submenu")
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.click_to_open_submenu = *checked;
                            cx.notify();
                        })),
                ),
        )
    }

    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new(Some(""), window, cx))
    }

    fn open_new_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let _ = play_success_sound();
        self.project_panel.update(cx, |project_panel, cx| {
            project_panel.open_project_dialog(Arc::new(ProjectModel::default()), window, cx);
            cx.notify();
        });
    }

    fn add_project(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.open_new_project(window, cx);
    }
}

mod render;
mod task_actions;
mod view_actions;
