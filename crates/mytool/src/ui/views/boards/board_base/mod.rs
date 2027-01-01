use std::{cell::Cell, sync::Arc};

use gpui::{App, AppContext, BorrowAppContext, Context, Entity, FocusHandle, Subscription, Window};
use gpui_component::{IndexPath, WindowExt};
use rust_i18n::t;
use sea_orm::sqlx::types::uuid;
use todos::entity::SectionModel;

use crate::{
    ItemInfoState, ItemRowState,
    todo_actions::{add_section, update_section},
    todo_state::TodoStore,
};

/// 所有 Board 类型的基础结构体
pub struct BoardBase {
    pub _subscriptions: Vec<Subscription>,
    pub focus_handle: FocusHandle,
    pub active_index: Option<usize>,
    pub item_rows: Vec<Entity<ItemRowState>>,
    pub item_info: Entity<ItemInfoState>,
    pub no_section_items: Vec<(usize, Arc<todos::entity::ItemModel>)>,
    pub section_items_map:
        std::collections::HashMap<String, Vec<(usize, Arc<todos::entity::ItemModel>)>>,
    pub pinned_items: Vec<(usize, Arc<todos::entity::ItemModel>)>,
    /// 今日到期任务（仅 Today Board 使用）
    pub due_today_items: Vec<(usize, Arc<todos::entity::ItemModel>)>,
    /// 过期任务分组（超过今天但还未完成，仅 Today Board 使用）
    pub past_due_items: Vec<(usize, Arc<todos::entity::ItemModel>)>,
    pub is_today_board: bool,
    pub item_row_ids: Vec<String>,
    pub pending_refresh: Cell<bool>,
    pub observer_registered: Cell<bool>,
}

impl BoardBase {
    /// 创建一个新的 BoardBase 实例
    pub fn new(window: &mut Window, cx: &mut Context<impl gpui::Render>) -> Self {
        let item = std::sync::Arc::new(todos::entity::ItemModel::default());
        let item_info = cx.new(|cx| ItemInfoState::new(item.clone(), window, cx));
        let item_rows = vec![];
        let no_section_items = vec![];
        let section_items_map = std::collections::HashMap::new();
        let pinned_items = vec![];
        let due_today_items = vec![];
        let past_due_items = vec![];

        Self {
            focus_handle: cx.focus_handle(),
            _subscriptions: vec![],
            active_index: None,
            item_rows,
            item_info,
            no_section_items,
            section_items_map,
            pinned_items,
            due_today_items,
            past_due_items,
            is_today_board: false,
            item_row_ids: Vec::new(),
            pending_refresh: Cell::new(false),
            observer_registered: Cell::new(false),
        }
    }

    /// 设置当前激活的索引
    pub fn set_active_index(&mut self, index: Option<usize>) {
        self.active_index = index;
    }

    /// 从 item_rows 获取选中任务（与列表显示一致，避免重复查询 Store）
    pub fn get_selected_item_from_index(
        &self,
        ix: IndexPath,
        cx: &gpui::App,
    ) -> Option<Arc<todos::entity::ItemModel>> {
        self.item_rows.get(ix.row).map(|row| row.read(cx).item.clone())
    }

    /// 显示新建/编辑任务对话框
    pub fn show_item_dialog<V: gpui::Render + BoardView>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<V>,
        is_edit: bool,
        section_id: Option<String>,
    ) {
        self.show_item_dialog_with_due(window, cx, is_edit, section_id, None);
    }

    /// 显示新建/编辑任务对话框，并为新建任务指定截止日期。
    pub fn show_item_dialog_with_due<V: gpui::Render + BoardView>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<V>,
        is_edit: bool,
        section_id: Option<String>,
        due: Option<todos::DueDate>,
    ) {
        let item_info = if is_edit {
            if let Some(active_index) = self.active_index {
                if let Some(item_row) = self.item_rows.get(active_index) {
                    item_row.update(cx, |row, cx| {
                        row.ensure_item_info(window, cx);
                    });
                    item_row.read(cx).item_info.clone().unwrap_or_else(|| self.item_info.clone())
                } else {
                    self.item_info.clone()
                }
            } else {
                self.item_info.clone()
            }
        } else {
            let mut ori_item = todos::entity::ItemModel::default();
            if let Some(sid) = section_id {
                if let Some(section) = cx.global::<TodoStore>().get_section(&sid) {
                    ori_item.project_id = section.project_id.clone().filter(|id| !id.is_empty());
                }
                ori_item.section_id = Some(sid);
            }
            if let Some(due) = due {
                ori_item.set_due_date(Some(due));
            } else if self.is_today_board {
                let mut due = todos::DueDate::default();
                due.date = todos::utils::format_date(todos::utils::today_local());
                ori_item.set_due_date(Some(due));
            }
            self.item_info.update(cx, |state, cx| {
                state.set_item(Arc::new(ori_item.clone()), window, cx);
                cx.notify();
            });
            self.item_info.clone()
        };

        let title = if is_edit {
            t!("todo.item.edit").to_string()
        } else {
            t!("todo.item.new").to_string()
        };
        let button = if is_edit { t!("todo.save").to_string() } else { t!("todo.add").to_string() };
        let config = crate::ui::components::ItemDialogConfig::new(&title, &button, is_edit);

        let view = cx.entity();
        crate::ui::components::show_item_dialog(
            window,
            cx,
            item_info,
            config,
            move |_item, window, cx| {
                view.update(cx, |this, cx| this.request_store_refresh(window, cx));
            },
        );
    }

    /// 显示新建/编辑分区对话框
    pub fn show_section_dialog<V: gpui::Render + BoardView>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<V>,
        section_id: Option<String>,
        is_edit: bool,
    ) {
        let ori_section = if is_edit {
            section_id
                .as_deref()
                .and_then(|id| cx.global::<TodoStore>().get_section(id))
                .map(|s| s.as_ref().clone())
                .unwrap_or_default()
        } else {
            todos::entity::SectionModel::default()
        };

        let name_input = cx.new(|cx| {
            gpui_component::input::InputState::new(window, cx)
                .placeholder(t!("todo.section.name_placeholder").to_string())
        });
        if is_edit {
            name_input.update(cx, |is, cx| {
                is.set_value(ori_section.name.clone(), window, cx);
                cx.notify();
            });
        }

        let title = if is_edit {
            t!("todo.section.edit").to_string()
        } else {
            t!("todo.section.new").to_string()
        };
        let button = if is_edit { t!("todo.save").to_string() } else { t!("todo.add").to_string() };
        let config = crate::ui::components::SectionDialogConfig::new(&title, &button, is_edit)
            .with_overlay(false);

        let view = cx.entity();
        crate::ui::components::show_section_dialog(
            window,
            cx,
            name_input,
            config,
            move |name, window, cx| {
                let section = Arc::new(SectionModel { name, ..ori_section.clone() });
                if is_edit {
                    update_section(section, cx);
                } else {
                    add_section(section, cx);
                }
                view.update(cx, |this, cx| this.request_store_refresh(window, cx));
            },
        );
    }

    /// 显示删除分区确认对话框
    pub fn show_section_delete_dialog<V: gpui::Render + BoardView>(
        window: &mut Window,
        cx: &mut Context<V>,
        section_id: String,
    ) {
        if let Some(section) = cx.global::<TodoStore>().get_section(&section_id) {
            let message = t!("todo.section.delete_confirm").to_string();
            let view = cx.entity();
            crate::ui::components::show_section_delete_dialog(
                window,
                cx,
                &message,
                move |window, cx| {
                    crate::todo_actions::delete_section(section.clone(), cx);
                    view.update(cx, |this, cx| this.request_store_refresh(window, cx));
                },
            );
        }
    }

    /// 复制分区
    pub fn duplicate_section<V: gpui::Render>(
        &self,
        window: &mut Window,
        cx: &mut Context<V>,
        section_id: String,
    ) {
        if let Some(section) = cx.global::<TodoStore>().get_section(&section_id) {
            let mut new_section = section.as_ref().clone();
            new_section.id = uuid::Uuid::new_v4().to_string();
            new_section.name = t!("todo.section.copy_name", name => &new_section.name).to_string();
            add_section(Arc::new(new_section), cx);
            window.push_notification(t!("todo.section.copied").to_string(), cx);
            self.request_refresh(cx);
        }
    }

    /// 归档分区
    pub fn archive_section<V: gpui::Render>(
        &self,
        window: &mut Window,
        cx: &mut Context<V>,
        section_id: String,
    ) {
        if let Some(section) = cx.global::<TodoStore>().get_section(&section_id) {
            let mut updated_section = section.as_ref().clone();
            updated_section.is_archived = true;
            update_section(Arc::new(updated_section), cx);
            window.push_notification(t!("todo.section.archived").to_string(), cx);
            self.request_refresh(cx);
        }
    }

    /// Diff 更新行实体并按当前 Board 规则分组。
    pub fn refresh_from_items(
        &mut self,
        items: &[Arc<todos::entity::ItemModel>],
        window: &mut Window,
        cx: &mut Context<impl gpui::Render>,
    ) {
        diff_update_item_rows(&mut self.item_rows, &mut self.item_row_ids, items, window, cx);
        self.update_items(items);
    }

    /// 统一看板刷新：延迟注册观察者、bootstrap、diff + 分组。
    ///
    /// 返回本次使用的列表；若无需刷新则 `None`。
    pub fn apply_store_refresh<V: gpui::Render + 'static>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<V>,
        affects: fn(&crate::core::state::ChangeMask) -> bool,
        pending_of: fn(&V) -> &Cell<bool>,
        fetch: impl Fn(&App) -> Arc<Vec<Arc<todos::entity::ItemModel>>>,
    ) -> Option<Arc<Vec<Arc<todos::entity::ItemModel>>>> {
        let has_store_data = if !self.pending_refresh.get() && self.item_rows.is_empty() {
            !fetch(cx).is_empty()
        } else {
            false
        };

        if !Self::begin_pending_refresh(
            &self.observer_registered,
            &self.pending_refresh,
            &mut self._subscriptions,
            self.item_rows.is_empty(),
            has_store_data,
            cx,
            affects,
            pending_of,
        ) {
            return None;
        }

        let items = fetch(cx);
        self.refresh_from_items(items.as_slice(), window, cx);
        Some(items)
    }

    /// 当前 ChangeMask 是否影响指定视图
    #[inline]
    pub fn store_change_affects(
        cx: &gpui::App,
        affects: fn(&crate::core::state::ChangeMask) -> bool,
    ) -> bool {
        affects(cx.global::<TodoStore>().peek_change_mask())
    }

    /// 首次渲染兜底：列表为空但 Store 已有数据时强制刷新一次
    pub fn bootstrap_pending_if_needed(
        pending_refresh: &Cell<bool>,
        item_rows_empty: bool,
        has_store_data: bool,
    ) {
        if !pending_refresh.get() && item_rows_empty && has_store_data {
            pending_refresh.set(true);
        }
    }

    /// 若有 pending 则清零并返回 true，否则返回 false
    pub fn take_pending_refresh(pending_refresh: &Cell<bool>) -> bool {
        if !pending_refresh.get() {
            return false;
        }
        pending_refresh.set(false);
        true
    }

    /// 延迟注册 TodoStore 观察者 + 首屏 bootstrap，并消费 pending。
    ///
    /// 返回 `true` 时调用方应继续执行本 Board 的刷新逻辑。
    /// 订阅会推入 `subscriptions`，避免 `observe_global` 立即 drop 失效。
    #[allow(clippy::too_many_arguments)]
    pub fn begin_pending_refresh<V: 'static>(
        observer_registered: &Cell<bool>,
        pending_refresh: &Cell<bool>,
        subscriptions: &mut Vec<Subscription>,
        item_rows_empty: bool,
        has_store_data: bool,
        cx: &mut Context<V>,
        affects: fn(&crate::core::state::ChangeMask) -> bool,
        pending_of: fn(&V) -> &Cell<bool>,
    ) -> bool {
        if !observer_registered.get() {
            observer_registered.set(true);
            let subscription = cx.observe_global::<TodoStore>(move |this, cx| {
                if Self::store_change_affects(cx, affects) {
                    pending_of(this).set(true);
                    cx.notify();
                }
            });
            subscriptions.push(subscription);
            subscriptions.push(cx.observe_global::<crate::core::state::ItemSelection>(|_, cx| {
                cx.notify();
            }));
        }

        Self::bootstrap_pending_if_needed(pending_refresh, item_rows_empty, has_store_data);
        Self::take_pending_refresh(pending_refresh)
    }

    /// 当前看板各分组（用于上移/下移）。
    pub fn reorder_groups(&self) -> Vec<&[(usize, Arc<todos::entity::ItemModel>)]> {
        let mut groups: Vec<&[(usize, Arc<todos::entity::ItemModel>)]> = vec![
            &self.pinned_items,
            &self.past_due_items,
            &self.due_today_items,
            &self.no_section_items,
        ];
        for items in self.section_items_map.values() {
            groups.push(items.as_slice());
        }
        groups
    }

    /// 在当前分组内上移/下移激活任务，并写回 `child_order`。
    pub fn reorder_active<V: gpui::Render>(
        &self,
        delta: i32,
        _window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let Some(active_index) = self.active_index else {
            return;
        };
        let groups = self.reorder_groups();
        let Some(updated) = reorder_in_groups(&groups, active_index, delta) else {
            return;
        };
        crate::core::actions::batch::batch_update_items(updated, cx);
        self.request_refresh(cx);
    }

    /// 看板自身改了 Store 后立刻排队刷新，避免 observe_global 在当前事件里不重入。
    pub fn request_refresh<V: gpui::Render>(&self, cx: &mut Context<V>) {
        self.pending_refresh.set(true);
        cx.notify();
    }

    /// 按任务 id 在当前分组内上移/下移（键盘选中时 `active_index` 可能尚未同步）。
    pub fn reorder_by_item_id<V: gpui::Render>(
        &mut self,
        item_id: &str,
        delta: i32,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let Some(active_index) = self.item_row_ids.iter().position(|id| id == item_id) else {
            return;
        };
        self.active_index = Some(active_index);
        self.reorder_active(delta, window, cx);
    }

    /// 点击看板空白处时收起展开的任务，并取消选中
    pub fn on_background_click<V: gpui::Render>(&mut self, cx: &mut Context<V>) {
        self.collapse_open_rows(cx);
        let had_active = self.active_index.take().is_some();
        let had_multi = !cx.global::<crate::core::state::ItemSelection>().is_empty();
        if had_multi {
            cx.update_global::<crate::core::state::ItemSelection, _>(|sel, _| sel.clear());
        }
        if had_active || had_multi {
            cx.notify();
        }
    }

    /// 点击看板空白处时保存并收起所有已展开的任务
    pub fn collapse_open_rows<V: gpui::Render>(&self, cx: &mut Context<V>) {
        for row in &self.item_rows {
            row.update(cx, |row, cx| {
                row.collapse_if_open(cx);
            });
        }
    }

    /// 修正 active_index，避免越界
    pub fn clamp_active_index(&mut self) {
        clamp_active_index(&mut self.active_index, self.item_rows.len());
    }

    /// 更新项目列表和部分映射
    pub fn update_items(&mut self, items: &[Arc<todos::entity::ItemModel>]) {
        let grouped = group_items(items, PinnedLayout::Exclusive, self.is_today_board);
        self.pinned_items = grouped.pinned;
        self.past_due_items = grouped.past_due;
        self.due_today_items = grouped.due_today;
        self.no_section_items = grouped.no_section;
        self.section_items_map = grouped.sections;
        self.clamp_active_index();
    }

    /// 以 item.id 为 key 复用行实体，仅插入/删除/同步变更项。
    pub fn diff_update_item_rows(
        &mut self,
        new_items: &[Arc<todos::entity::ItemModel>],
        window: &mut Window,
        cx: &mut Context<impl gpui::Render>,
    ) {
        diff_update_item_rows(&mut self.item_rows, &mut self.item_row_ids, new_items, window, cx);
    }
}

/// 以 item.id 为 key，保留未变行的 Entity，并向复用行推送最新数据。
pub fn diff_update_item_rows<V: gpui::Render>(
    item_rows: &mut Vec<Entity<ItemRowState>>,
    item_row_ids: &mut Vec<String>,
    new_items: &[Arc<todos::entity::ItemModel>],
    window: &mut Window,
    cx: &mut Context<V>,
) {
    use std::collections::HashMap;

    if item_rows.is_empty() {
        *item_rows = new_items
            .iter()
            .map(|item| cx.new(|cx| ItemRowState::new(item.clone(), window, cx)))
            .collect();
        *item_row_ids = new_items.iter().map(|item| item.id.clone()).collect();
        return;
    }

    if new_items.is_empty() {
        item_rows.clear();
        item_row_ids.clear();
        return;
    }

    let mut old_rows_map: HashMap<String, Entity<ItemRowState>> = HashMap::new();
    for (id, row) in item_row_ids.drain(..).zip(item_rows.drain(..)) {
        old_rows_map.insert(id, row);
    }

    let mut new_rows = Vec::with_capacity(new_items.len());
    let mut new_ids = Vec::with_capacity(new_items.len());
    for item in new_items.iter() {
        let reuse_key = if old_rows_map.contains_key(&item.id) {
            Some(item.id.clone())
        } else {
            cx.global::<TodoStore>().temp_id_for(&item.id).cloned()
        };
        if let Some(old_id) = reuse_key
            && let Some(old_entity) = old_rows_map.remove(&old_id)
        {
            old_entity.update(cx, |row, cx| {
                row.sync_item(item.clone(), window, cx);
            });
            new_rows.push(old_entity);
        } else {
            new_rows.push(cx.new(|cx| ItemRowState::new(item.clone(), window, cx)));
        }
        new_ids.push(item.id.clone());
    }

    *item_rows = new_rows;
    *item_row_ids = new_ids;
}

/// 用于通用渲染的 Board 视图 trait（可设置当前选中项索引）
pub trait BoardView: gpui::Render {
    fn set_active_index(&mut self, index: Option<usize>);

    /// 拖拽/改期等写完 Store 后立刻重拉列表，避免 observe_global 不重入。
    fn request_store_refresh(&mut self, window: &mut Window, cx: &mut Context<Self>);
}

mod ordering;
#[cfg(test)]
mod tests;

pub use ordering::*;
