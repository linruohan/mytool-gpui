use std::sync::Arc;

use gpui::{
    App, AppContext, BorrowAppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, Hsla,
    InteractiveElement as _, MouseButton, ParentElement, Render, Styled, Subscription, Window, div,
    prelude::FluentBuilder,
};
use gpui_component::{
    ActiveTheme as _, Colorize, IndexPath, Sizable, StyledExt, WindowExt,
    button::{Button, ButtonVariants},
    color_picker::{ColorPickerEvent, ColorPickerState},
    date_picker::{DatePicker, DatePickerEvent, DatePickerState},
    dialog::{DialogAction, DialogClose, DialogFooter},
    form::{field, v_form},
    h_flex,
    input::{Input, InputState},
    menu::{DropdownMenu, PopupMenuItem},
    scroll::ScrollableElement,
    v_flex,
};
use gpui_kit::assets::IconName;
use rust_i18n::t;
use sea_orm::sqlx::types::uuid;
use todos::entity::{ItemModel, ProjectModel};

use crate::{
    ItemEvent, ItemInfoEvent, ItemInfoState, ItemRowState, VisualHierarchy, board_section,
    todo_actions::{
        add_project, add_section, delete_project, delete_project_item, delete_section,
        load_project_items, update_project, update_project_item, update_section,
    },
    todo_color_picker,
    todo_state::TodoStore,
    ui::views::boards::{
        BoardView, PinnedLayout, board_common, board_renderer, clamp_active_index,
        diff_update_item_rows, group_items, reorder_in_groups,
    },
};

pub enum ProjectItemEvent {
    Loaded,
    Added(Arc<ItemModel>),
    Modified(Arc<ItemModel>),
    Deleted(Arc<ItemModel>),
}

impl EventEmitter<ProjectItemEvent> for ProjectItemsPanel {}
impl EventEmitter<ItemInfoEvent> for ProjectItemsPanel {}
impl EventEmitter<ItemEvent> for ProjectItemsPanel {}

pub struct ProjectItemsPanel {
    project: Arc<ProjectModel>,
    pub active_index: Option<usize>,
    item_rows: Vec<Entity<ItemRowState>>,
    item_info: Entity<ItemInfoState>,
    _subscriptions: Vec<Subscription>,
    focus_handle: FocusHandle,
    pinned_items: Vec<(usize, Arc<ItemModel>)>,
    no_section_items: Vec<(usize, Arc<ItemModel>)>,
    section_items_map: std::collections::HashMap<String, Vec<(usize, Arc<ItemModel>)>>,
    color: Entity<ColorPickerState>,
    selected_color: Option<Hsla>,
    project_due: Option<String>,
    item_row_ids: Vec<String>,
}

impl ProjectItemsPanel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let item = Arc::new(ItemModel::default());
        let item_info = cx.new(|cx| ItemInfoState::new(item.clone(), window, cx));
        let item_rows = vec![];
        let pinned_items = vec![];
        let no_section_items = vec![];
        let section_items_map = std::collections::HashMap::new();
        let color =
            cx.new(|cx| ColorPickerState::new(window, cx).default_value(cx.theme().primary));

        let _subscriptions = vec![
            cx.observe_global_in::<TodoStore>(window, move |this, window, cx| {
                if !cx.global::<TodoStore>().peek_change_mask().affects_project() {
                    return;
                }
                this.reload_project_items(window, cx);
            }),
            cx.subscribe(&color, |this, _, ev, _| match ev {
                ColorPickerEvent::Change(color) => {
                    this.selected_color = *color;
                },
            }),
            cx.observe_global::<crate::core::state::ItemSelection>(|_, cx| {
                cx.notify();
            }),
        ];

        Self {
            active_index: None,
            item_rows,
            item_info,
            _subscriptions,
            project: Arc::new(ProjectModel::default()),
            focus_handle: cx.focus_handle(),
            pinned_items,
            no_section_items,
            section_items_map,
            color,
            selected_color: None,
            project_due: None,
            item_row_ids: Vec::new(),
        }
    }

    pub fn set_project(&mut self, project: Arc<ProjectModel>, cx: &mut Context<Self>) {
        tracing::debug!(
            "ProjectItemsPanel::set_project, project_id: {}, project_name: {}",
            project.id,
            project.name
        );

        self.project = project.clone();
        self.active_index = None;

        // 检查 project_id 是否有效
        if project.id.is_empty() {
            tracing::debug!("ProjectItemsPanel::set_project: project_id 为空,跳过加载 items");
            return;
        }

        load_project_items(project.clone(), cx);
    }

    fn reload_project_items(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.id.is_empty() {
            tracing::debug!("ProjectItemsPanel: project.id 为空,跳过加载 items");
            return;
        }
        let state_items = cx.global::<TodoStore>().items_by_project(&self.project.id).to_vec();
        diff_update_item_rows(
            &mut self.item_rows,
            &mut self.item_row_ids,
            &state_items,
            window,
            cx,
        );
        let grouped = group_items(&state_items, PinnedLayout::Inclusive, false);
        self.pinned_items = grouped.pinned;
        self.no_section_items = grouped.no_section;
        self.section_items_map = grouped.sections;
        clamp_active_index(&mut self.active_index, self.item_rows.len());
        tracing::debug!("ProjectItemsPanel 已更新, items 数量: {}", self.item_rows.len());
        cx.notify();
    }

    pub(crate) fn get_selected_item(&self, ix: IndexPath, cx: &App) -> Option<Arc<ItemModel>> {
        let todo_store = cx.global::<TodoStore>();
        let item_list = todo_store.items_by_project(&self.project.id);
        item_list.get(ix.row).cloned()
    }

    pub fn update_active_index(&mut self, value: Option<usize>) {
        self.active_index = value;
    }

    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new(window, cx))
    }

    pub fn handle_project_item_event(&mut self, event: &ProjectItemEvent, cx: &mut Context<Self>) {
        match event {
            // 注意：Added 事件不再调用 add_project_item，因为 save_all_changes 已经处理了保存
            // add_item_optimistic 会在保存时自动添加到 TodoStore
            ProjectItemEvent::Added(_item) => {
                // 已经在 save_all_changes 中通过 add_item_optimistic 处理
                tracing::debug!(
                    "ProjectItemEvent::Added - item already saved via save_all_changes"
                );
            },
            ProjectItemEvent::Modified(item) => {
                update_project_item(self.project.clone(), item.clone(), cx)
            },
            ProjectItemEvent::Deleted(item) => {
                delete_project_item(self.project.clone(), item.clone(), cx)
            },
            _ => {},
        }
    }

    fn initialize_item_model(&self, is_edit: bool, _: &mut Window, cx: &mut App) -> ItemModel {
        // 新建 item 时直接返回默认值，不复制选中 item 的内容
        if !is_edit {
            return ItemModel::default();
        }

        // 编辑时才获取当前选中的 item
        self.active_index
            .and_then(|index| self.get_selected_item(IndexPath::new(index), cx))
            .map(|item| {
                let item_ref = item.as_ref();
                ItemModel { ..item_ref.clone() }
            })
            .unwrap_or_default()
    }
}

impl Focusable for ProjectItemsPanel {
    fn focus_handle(&self, _: &gpui::App) -> gpui::FocusHandle {
        self.focus_handle.clone()
    }
}

impl BoardView for ProjectItemsPanel {
    fn set_active_index(&mut self, index: Option<usize>) {
        self.active_index = index;
    }

    fn request_store_refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reload_project_items(window, cx);
    }
}

impl ProjectItemsPanel {
    fn reorder_active(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(active_index) = self.active_index else {
            return;
        };
        let mut groups: Vec<&[_]> =
            vec![self.pinned_items.as_slice(), self.no_section_items.as_slice()];
        for items in self.section_items_map.values() {
            groups.push(items.as_slice());
        }
        let Some(updated) = reorder_in_groups(&groups, active_index, delta) else {
            return;
        };
        crate::core::actions::batch::batch_update_items(updated, cx);
        self.reload_project_items(window, cx);
    }

    pub fn reorder_by_item_id(
        &mut self,
        item_id: &str,
        delta: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(active_index) = self.item_row_ids.iter().position(|id| id == item_id) else {
            return;
        };
        self.active_index = Some(active_index);
        self.reorder_active(delta, window, cx);
    }
}

crate::impl_board_section_actions!(ProjectItemsPanel);

mod dialogs;
mod render;
