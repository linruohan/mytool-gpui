//! 统一的任务状态管理
//!
//! 这个模块提供了一个统一的 TodoStore，用于替代之前分散的多个状态结构。
//! 通过在内存中进行过滤，避免了多次数据库查询，提高了性能。
//!
//! ## 优化特性
//! - **增量索引更新**: 只更新变化的索引，避免全量重建
//! - **版本号机制**: 视图可以通过版本号判断是否需要更新
//! - **变更掩码**: 🚀 6.4优化，视图可按域筛选，避免无关回调执行
//! - **缓存集成**: 支持查询结果缓存，避免重复计算
//! - **索引操作抽象**: 通过 IndexOperation trait 统一索引操作逻辑

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use gpui::Global;
use todos::entity::{ItemModel, LabelModel, ProjectModel, SectionModel};

// ==================== 变更掩码 ====================

/// 🚀 6.4优化：变更掩码，用于标记 TodoStore 中哪些数据发生了变化
///
/// 视图可以通过检查掩码来判断本次变更是否影响自己，
/// 避免不必要的列表重建和渲染。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChangeMask {
    pub items_changed: bool,
    pub projects_changed: bool,
    pub sections_changed: bool,
    pub labels_changed: bool,
    pub active_project_changed: bool,
}

impl ChangeMask {
    /// 创建空掩码（无任何变更）
    pub const fn none() -> Self {
        Self {
            items_changed: false,
            projects_changed: false,
            sections_changed: false,
            labels_changed: false,
            active_project_changed: false,
        }
    }

    /// 创建全掩码（所有数据都变更）
    pub const fn all() -> Self {
        Self {
            items_changed: true,
            projects_changed: true,
            sections_changed: true,
            labels_changed: true,
            active_project_changed: true,
        }
    }

    /// 收件箱 / 今日 / 计划：任务、分区或当前项目变化即需刷新
    #[inline]
    pub fn affects_item_filter_boards(&self) -> bool {
        self.items_changed || self.sections_changed || self.active_project_changed
    }

    pub fn affects_inbox(&self) -> bool {
        self.affects_item_filter_boards()
    }

    pub fn affects_today(&self) -> bool {
        self.affects_item_filter_boards()
    }

    pub fn affects_scheduled(&self) -> bool {
        self.affects_item_filter_boards()
    }

    /// 检查是否影响已完成视图
    pub fn affects_completed(&self) -> bool {
        self.items_changed
    }

    /// 检查是否影响置顶视图
    pub fn affects_pinned(&self) -> bool {
        self.items_changed
    }

    /// 检查是否影响项目视图
    pub fn affects_project(&self) -> bool {
        self.items_changed
            || self.projects_changed
            || self.sections_changed
            || self.active_project_changed
    }

    /// 检查是否影响标签看板（任务列表 + 标签集合）
    pub fn affects_labels(&self) -> bool {
        self.items_changed || self.labels_changed
    }

    /// 侧栏项目列表：仅项目集合变化时重建
    #[inline]
    pub fn affects_project_list(&self) -> bool {
        self.projects_changed
    }

    /// Section 管理列表：仅分区集合变化时重建
    #[inline]
    pub fn affects_section_list(&self) -> bool {
        self.sections_changed
    }

    /// 标签管理 / 标签弹出层：仅标签集合变化时重建
    #[inline]
    pub fn affects_label_list(&self) -> bool {
        self.labels_changed
    }

    /// 展开的任务编辑器：任务本身或下拉选项数据变化
    #[inline]
    pub fn affects_item_editor(&self) -> bool {
        self.items_changed || self.projects_changed || self.sections_changed || self.labels_changed
    }

    /// 合并两个掩码
    pub fn merge(&mut self, other: &Self) {
        self.items_changed |= other.items_changed;
        self.projects_changed |= other.projects_changed;
        self.sections_changed |= other.sections_changed;
        self.labels_changed |= other.labels_changed;
        self.active_project_changed |= other.active_project_changed;
    }

    /// 清空所有掩码位
    pub fn clear(&mut self) {
        *self = Self::none();
    }
}

// ==================== 看板成员分类 ====================

#[derive(Clone, Copy)]
struct BoardMembership {
    inbox: bool,
    today: bool,
    scheduled: bool,
}

fn board_membership(item: &ItemModel, today: jiff::civil::Date) -> BoardMembership {
    if item.checked {
        return BoardMembership { inbox: false, today: false, scheduled: false };
    }
    let due = item.due_date_naive();
    let on_today_board = due.is_some_and(|d| d <= today);
    let no_project = item.project_id.as_deref().is_none_or(|p| p.is_empty());
    BoardMembership {
        inbox: no_project && !on_today_board,
        today: on_today_board,
        scheduled: due.is_some(),
    }
}

pub(crate) fn cmp_child_order(a: &ItemModel, b: &ItemModel) -> std::cmp::Ordering {
    a.child_order
        .unwrap_or(i32::MAX)
        .cmp(&b.child_order.unwrap_or(i32::MAX))
        .then_with(|| a.id.cmp(&b.id))
}

fn sort_items_by_child_order(items: &mut Vec<Arc<ItemModel>>) {
    items.sort_by(|a, b| cmp_child_order(a, b));
}

pub(crate) fn sort_sections_by_order(sections: &mut [Arc<SectionModel>]) {
    sections.sort_by(|a, b| {
        a.section_order
            .unwrap_or(i32::MAX)
            .cmp(&b.section_order.unwrap_or(i32::MAX))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn project_parent_id(project: &ProjectModel) -> Option<&str> {
    project.parent_id.as_deref().filter(|id| !id.is_empty())
}

fn cmp_project_child_order(a: &ProjectModel, b: &ProjectModel) -> std::cmp::Ordering {
    a.child_order
        .unwrap_or(i32::MAX)
        .cmp(&b.child_order.unwrap_or(i32::MAX))
        .then_with(|| a.id.cmp(&b.id))
}

fn cmp_project_sidebar(a: &ProjectModel, b: &ProjectModel) -> std::cmp::Ordering {
    b.is_favorite.cmp(&a.is_favorite).then_with(|| cmp_project_child_order(a, b))
}

pub(crate) fn sort_labels_for_ui(labels: &mut [Arc<LabelModel>]) {
    labels.sort_by(|a, b| b.is_favorite.cmp(&a.is_favorite).then_with(|| a.name.cmp(&b.name)));
}

fn flatten_projects_for_sidebar(projects: &[Arc<ProjectModel>]) -> Vec<(Arc<ProjectModel>, bool)> {
    let projects: Vec<Arc<ProjectModel>> = projects
        .iter()
        .filter(|project| !project.is_deleted && !project.is_archived)
        .cloned()
        .collect();
    let ids: HashSet<&str> = projects.iter().map(|p| p.id.as_str()).collect();
    let mut children: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut roots = Vec::new();
    for (i, project) in projects.iter().enumerate() {
        if let Some(pid) = project_parent_id(project)
            && ids.contains(pid)
            && pid != project.id
        {
            children.entry(pid).or_default().push(i);
        } else {
            roots.push(i);
        }
    }
    roots.sort_by(|&ia, &ib| cmp_project_sidebar(&projects[ia], &projects[ib]));
    for indices in children.values_mut() {
        indices.sort_by(|&ia, &ib| cmp_project_sidebar(&projects[ia], &projects[ib]));
    }
    let mut out = Vec::with_capacity(projects.len());
    for i in roots {
        out.push((projects[i].clone(), false));
        if projects[i].collapsed {
            continue;
        }
        if let Some(child_ix) = children.get(projects[i].id.as_str()) {
            for &cix in child_ix {
                out.push((projects[cix].clone(), true));
            }
        }
    }
    out
}

/// 将 `from_id` 项目拖到 `to_id` 处：插入到目标前方，并重写同级 `child_order`。
pub(crate) fn reorder_drop_among_projects(
    projects: &[Arc<ProjectModel>],
    from_id: &str,
    to_id: &str,
) -> Option<Vec<Arc<ProjectModel>>> {
    if from_id == to_id {
        return None;
    }
    let from = projects.iter().find(|project| project.id == from_id)?;
    let to = projects.iter().find(|project| project.id == to_id)?;
    if project_parent_id(from) != project_parent_id(to) {
        return None;
    }
    if from.is_favorite != to.is_favorite {
        return None;
    }
    let parent = project_parent_id(from).map(str::to_string);
    let ids: HashSet<&str> = projects.iter().map(|p| p.id.as_str()).collect();
    let favorite = from.is_favorite;
    let mut siblings: Vec<Arc<ProjectModel>> = projects
        .iter()
        .filter(|project| {
            if project.is_deleted || project.is_archived || project.is_favorite != favorite {
                return false;
            }
            let pid = project_parent_id(project);
            match parent.as_deref() {
                Some(parent_id) => pid == Some(parent_id),
                None => pid.is_none_or(|id| !ids.contains(id) || id == project.id),
            }
        })
        .cloned()
        .collect();
    siblings.sort_by(|a, b| cmp_project_child_order(a, b));
    let from_pos = siblings.iter().position(|project| project.id == from_id)?;
    let to_pos = siblings.iter().position(|project| project.id == to_id)?;
    let moved = siblings.remove(from_pos);
    let insert_at = if from_pos < to_pos { to_pos - 1 } else { to_pos };
    siblings.insert(insert_at, moved);
    Some(
        siblings
            .into_iter()
            .enumerate()
            .map(|(ord, project)| {
                let mut project = (*project).clone();
                project.child_order = Some(ord as i32);
                Arc::new(project)
            })
            .collect(),
    )
}

/// 统一的任务存储
///
/// 这是应用中所有数据的唯一数据源，各视图通过过滤方法获取所需数据。
pub struct TodoStore {
    /// 所有任务（唯一数据源）
    pub all_items: Vec<Arc<ItemModel>>,
    /// 所有项目
    pub projects: Vec<Arc<ProjectModel>>,
    /// 所有标签
    pub labels: Vec<Arc<LabelModel>>,
    /// 所有分区
    pub sections: Vec<Arc<SectionModel>>,
    /// 当前活跃项目
    pub active_project: Option<Arc<ProjectModel>>,

    /// 索引结构（用于优化查询性能）
    /// 项目索引：按 project_id 分组
    project_index: HashMap<String, Vec<Arc<ItemModel>>>,
    /// 分区索引：按 section_id 分组
    section_index: HashMap<String, Vec<Arc<ItemModel>>>,
    /// 检查状态索引：已完成的任务 ID
    checked_set: HashSet<String>,
    /// 置顶状态索引：已置顶的任务 ID
    pinned_set: HashSet<String>,
    /// 🚀 6.8优化：标签索引 - label_id -> item_ids 反查索引
    /// 避免每次查询时解析 JSON/字符串
    label_index: HashMap<String, Vec<String>>,
    /// id → item 映射，供索引反查 O(1) 取 Arc
    id_map: HashMap<String, Arc<ItemModel>>,
    /// 任务 id → 已解析标签（渲染热路径直接取 slice，避免每帧 split/HashMap 查找）
    labels_by_item: HashMap<String, Vec<Arc<LabelModel>>>,
    /// id → all_items 下标。单条更新不再线性查找。
    item_pos: HashMap<String, usize>,
    /// parent_id → 子任务。列表行判断是否有子任务时不再扫全表。
    children_index: HashMap<String, Vec<Arc<ItemModel>>>,
    /// 项目 / 分区 / 标签 O(1) 查找（与对应 Vec 同步维护）
    project_by_id: HashMap<String, Arc<ProjectModel>>,
    /// 侧栏扁平列表，项目变更时重建。
    sidebar_projects: Vec<(Arc<ProjectModel>, bool)>,
    /// 仍有未归档子项目的父项目 ID。
    project_parents: HashSet<String>,
    /// 按 section_order 排好的分区。
    sections_ordered: Vec<Arc<SectionModel>>,
    /// 收藏在前的标签列表。
    labels_ordered: Vec<Arc<LabelModel>>,
    /// 项目内未完成任务数。
    unchecked_by_project: HashMap<String, usize>,
    section_by_id: HashMap<String, Arc<SectionModel>>,
    label_by_id: HashMap<String, Arc<LabelModel>>,
    /// 看板成员索引：避免每次查询全表扫描并反复反序列化 due
    inbox_set: HashSet<String>,
    today_set: HashSet<String>,
    scheduled_set: HashSet<String>,
    /// 看板索引对应的本地日期（跨日时回退全表扫描）
    index_date: jiff::civil::Date,

    /// 临时 ID 到真实 ID 的映射（用于 ID 变化检测）
    id_mappings: HashMap<String, String>,
    /// 真实 ID → 仍记录着的临时 ID，供列表行复用时 O(1) 反查
    temp_by_real_id: HashMap<String, String>,

    /// 版本号：每次数据变化时递增，用于优化观察者更新
    /// 视图可以通过比较版本号来判断是否需要重新渲染
    version: usize,

    /// 🚀 6.4优化：变更掩码，标记本次变更影响了哪些数据域
    /// 视图可通过检查掩码判断是否需要更新，避免惊群效应
    change_mask: ChangeMask,

    /// 任务列表 / 活跃项目变化代数。QueryCache 用它失效看板查询槽。
    query_epoch: u64,

    /// 🚀 索引统计（用于性能监控）
    #[cfg(debug_assertions)]
    index_stats: IndexStats,
}

/// 索引统计信息
#[cfg(debug_assertions)]
#[derive(Debug, Default, Clone)]
struct IndexStats {
    /// 索引重建次数
    rebuild_count: usize,
    /// 增量更新次数
    incremental_update_count: usize,
    /// 最后一次重建耗时（毫秒）
    last_rebuild_duration_ms: u128,
    /// 平均增量更新耗时（微秒）
    avg_incremental_update_us: u128,
}

use self::index::IndexOperation;

impl Global for TodoStore {}

impl TodoStore {
    /// 创建一个空的 TodoStore
    pub fn new() -> Self {
        Self {
            all_items: vec![],
            projects: vec![],
            labels: vec![],
            sections: vec![],
            active_project: None,
            project_index: HashMap::new(),
            section_index: HashMap::new(),
            checked_set: HashSet::new(),
            pinned_set: HashSet::new(),
            label_index: HashMap::new(),
            id_map: HashMap::new(),
            labels_by_item: HashMap::new(),
            item_pos: HashMap::new(),
            children_index: HashMap::new(),
            project_by_id: HashMap::new(),
            sidebar_projects: Vec::new(),
            project_parents: HashSet::new(),
            sections_ordered: Vec::new(),
            labels_ordered: Vec::new(),
            unchecked_by_project: HashMap::new(),
            section_by_id: HashMap::new(),
            label_by_id: HashMap::new(),
            inbox_set: HashSet::new(),
            today_set: HashSet::new(),
            scheduled_set: HashSet::new(),
            index_date: Self::today_date(),
            id_mappings: HashMap::new(),
            temp_by_real_id: HashMap::new(),
            version: 0,
            change_mask: ChangeMask::none(),
            query_epoch: 0,
            #[cfg(debug_assertions)]
            index_stats: IndexStats::default(),
        }
    }

    /// 获取当前版本号
    ///
    /// 视图可以缓存此版本号，在观察者回调中比较版本号来判断是否需要更新
    pub fn version(&self) -> usize {
        self.version
    }

    /// 每次数据变化都递增版本并重置掩码，再由 mark_* 打上本次域标记。
    ///
    /// 不再做 50ms 合并：连续改期/排序时若 version 不变，项目面板等按 version
    /// 短路的观察者会漏刷新。
    #[inline]
    fn bump_version(&mut self) {
        self.version += 1;
        self.change_mask.clear();
    }

    fn mark_items_changed(&mut self) {
        self.bump_version();
        self.change_mask.items_changed = true;
        self.query_epoch = self.query_epoch.wrapping_add(1);
    }

    fn mark_projects_changed(&mut self) {
        self.bump_version();
        self.change_mask.projects_changed = true;
        self.rebuild_project_derived();
    }

    fn mark_sections_changed(&mut self) {
        self.bump_version();
        self.change_mask.sections_changed = true;
        self.sections_ordered = self.sections.clone();
        sort_sections_by_order(&mut self.sections_ordered);
    }

    fn mark_labels_changed(&mut self) {
        self.bump_version();
        self.change_mask.labels_changed = true;
        self.labels_ordered = self.labels.clone();
        sort_labels_for_ui(&mut self.labels_ordered);
        self.rebuild_item_labels_cache();
    }

    fn rebuild_project_derived(&mut self) {
        self.sidebar_projects = flatten_projects_for_sidebar(&self.projects);
        self.project_parents.clear();
        for project in &self.projects {
            if project.is_deleted || project.is_archived {
                continue;
            }
            if let Some(parent_id) = project_parent_id(project) {
                self.project_parents.insert(parent_id.to_string());
            }
        }
    }

    fn adjust_unchecked_project(&mut self, item: &ItemModel, add: bool) {
        if item.checked {
            return;
        }
        let Some(project_id) = item.project_id.as_deref().filter(|id| !id.is_empty()) else {
            return;
        };
        if add {
            *self.unchecked_by_project.entry(project_id.to_string()).or_default() += 1;
            return;
        }
        let next =
            self.unchecked_by_project.get(project_id).copied().unwrap_or(0).saturating_sub(1);
        if next == 0 {
            self.unchecked_by_project.remove(project_id);
        } else {
            self.unchecked_by_project.insert(project_id.to_string(), next);
        }
    }

    fn today_date() -> jiff::civil::Date {
        todos::utils::today_local()
    }

    fn board_indexes_current(&self) -> bool {
        self.index_date == Self::today_date()
    }

    fn ensure_index_date(&mut self) {
        let today = Self::today_date();
        if self.index_date != today {
            self.rebuild_board_indexes();
        }
    }

    fn rebuild_board_indexes(&mut self) {
        self.inbox_set.clear();
        self.today_set.clear();
        self.scheduled_set.clear();
        self.index_date = Self::today_date();
        for i in 0..self.all_items.len() {
            let item = self.all_items[i].clone();
            self.apply_board_membership(&item, true);
        }
    }

    fn apply_board_membership(&mut self, item: &ItemModel, add: bool) {
        if !add {
            self.inbox_set.remove(&item.id);
            self.today_set.remove(&item.id);
            self.scheduled_set.remove(&item.id);
            return;
        }
        let m = board_membership(item, self.index_date);
        if m.inbox {
            self.inbox_set.insert(item.id.clone());
        } else {
            self.inbox_set.remove(&item.id);
        }
        if m.today {
            self.today_set.insert(item.id.clone());
        } else {
            self.today_set.remove(&item.id);
        }
        if m.scheduled {
            self.scheduled_set.insert(item.id.clone());
        } else {
            self.scheduled_set.remove(&item.id);
        }
    }

    fn items_from_set(&self, set: &HashSet<String>) -> Vec<Arc<ItemModel>> {
        if set.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(set.len());
        for id in set {
            if let Some(item) = self.id_map.get(id) {
                out.push(item.clone());
            }
        }
        sort_items_by_child_order(&mut out);
        out
    }

    /// 查看当前变更掩码（不清空）
    pub fn peek_change_mask(&self) -> &ChangeMask {
        &self.change_mask
    }

    /// 获取临时 ID 对应的真实 ID
    pub fn get_real_id(&self, temp_id: &str) -> Option<&String> {
        self.id_mappings.get(temp_id)
    }

    /// 根据真实 ID 反查仍记录着的临时 ID（用于列表行复用）
    pub fn temp_id_for(&self, real_id: &str) -> Option<&String> {
        self.temp_by_real_id.get(real_id)
    }

    /// 重建所有索引
    /// 当批量更新数据时调用
    ///
    /// ⚠️ 性能警告：这是一个 O(n) 操作，应该只在批量更新时使用
    /// 对于单个任务的增删改，请使用增量更新方法
    fn rebuild_indexes(&mut self) {
        #[cfg(debug_assertions)]
        {
            let start = std::time::Instant::now();
            tracing::debug!("Rebuilding all indexes for {} items", self.all_items.len());

            self.rebuild_indexes_impl();

            let duration = start.elapsed();
            self.index_stats.rebuild_count += 1;
            self.index_stats.last_rebuild_duration_ms = duration.as_millis();

            tracing::debug!(
                "Index rebuild #{} completed in {:?}",
                self.index_stats.rebuild_count,
                duration
            );

            if duration.as_millis() > 100 {
                tracing::warn!(
                    "Slow index rebuild detected: {:?} for {} items (rebuild #{})",
                    duration,
                    self.all_items.len(),
                    self.index_stats.rebuild_count
                );
            }
        }

        #[cfg(not(debug_assertions))]
        {
            self.rebuild_indexes_impl();
        }
    }

    /// 实际的索引重建实现（使用统一的 trait 方法）
    #[inline]
    fn rebuild_indexes_impl(&mut self) {
        self.project_index.clear();
        self.section_index.clear();
        self.checked_set.clear();
        self.pinned_set.clear();
        self.label_index.clear();
        self.id_map.clear();
        self.labels_by_item.clear();
        self.item_pos.clear();
        self.children_index.clear();
        self.unchecked_by_project.clear();
        self.inbox_set.clear();
        self.today_set.clear();
        self.scheduled_set.clear();
        self.index_date = Self::today_date();

        // 用下标遍历，避免 clone 整表 Vec<Arc<_>>
        for i in 0..self.all_items.len() {
            let item = self.all_items[i].clone();
            self.item_pos.insert(item.id.clone(), i);
            self.add_to_all_indexes(&item);
            self.adjust_unchecked_project(&item, true);
            self.apply_board_membership(&item, true);
        }
    }

    fn place_item(&mut self, item: Arc<ItemModel>) {
        if let Some(&pos) = self.item_pos.get(&item.id)
            && self.all_items.get(pos).is_some_and(|existing| existing.id == item.id)
        {
            self.all_items[pos] = item;
            return;
        }
        if let Some(pos) = self.all_items.iter().position(|existing| existing.id == item.id) {
            self.item_pos.insert(item.id.clone(), pos);
            self.all_items[pos] = item;
            return;
        }
        let pos = self.all_items.len();
        self.item_pos.insert(item.id.clone(), pos);
        self.all_items.push(item);
    }

    fn sync_item_positions(&mut self) {
        self.item_pos.clear();
        for (i, item) in self.all_items.iter().enumerate() {
            self.item_pos.insert(item.id.clone(), i);
        }
    }

    // ==================== 通用查询方法 ====================

    /// 通用查询方法
    ///
    /// 提供统一的查询接口，减少重复代码
    ///
    /// # 参数
    /// - `predicate`: 过滤条件的闭包
    ///
    /// # 示例
    /// ```ignore
    /// let items = store.query_items(|item| !item.checked && item.pinned);
    /// ```
    fn query_items(&self, predicate: impl Fn(&ItemModel) -> bool) -> Vec<Arc<ItemModel>> {
        let mut items = self.all_items.iter().filter(|item| predicate(item)).cloned().collect();
        sort_items_by_child_order(&mut items);
        items
    }

    /// 获取收件箱任务（未完成且无项目ID、且不在今日看板）
    pub fn inbox_items(&self) -> Vec<Arc<ItemModel>> {
        if self.board_indexes_current() {
            return self.items_from_set(&self.inbox_set);
        }
        let today = Self::today_date();
        self.query_items(|item| {
            !item.checked
                && (item.project_id.is_none() || item.project_id.as_deref() == Some(""))
                && !item.is_due_on_or_before(today)
        })
    }

    fn cached_query(
        &self,
        cache: &crate::core::state::cache::QueryCache,
        kind: crate::core::state::cache::BoardQuery,
        compute: impl FnOnce() -> Vec<Arc<ItemModel>>,
    ) -> Arc<Vec<Arc<ItemModel>>> {
        cache.get_or_compute(self.version, self.query_epoch, kind, compute)
    }

    /// 获取收件箱任务（带缓存）
    pub fn inbox_items_cached(
        &self,
        cache: &crate::core::state::cache::QueryCache,
    ) -> Arc<Vec<Arc<ItemModel>>> {
        self.cached_query(cache, crate::core::state::cache::BoardQuery::Inbox, || {
            self.inbox_items()
        })
    }

    /// 获取今日看板任务（过期未完成 + 今天到期）
    pub fn today_items(&self) -> Vec<Arc<ItemModel>> {
        if self.board_indexes_current() {
            return self.items_from_set(&self.today_set);
        }
        let today = Self::today_date();
        self.query_items(|item| !item.checked && item.is_due_on_or_before(today))
    }

    /// 获取今日到期的任务（带缓存）
    pub fn today_items_cached(
        &self,
        cache: &crate::core::state::cache::QueryCache,
    ) -> Arc<Vec<Arc<ItemModel>>> {
        self.cached_query(cache, crate::core::state::cache::BoardQuery::Today, || {
            self.today_items()
        })
    }

    /// 获取计划任务（有截止日期但未完成）
    pub fn scheduled_items(&self) -> Vec<Arc<ItemModel>> {
        if self.board_indexes_current() {
            return self.items_from_set(&self.scheduled_set);
        }
        self.query_items(|item| !item.checked && item.due_date().is_some())
    }

    /// 获取计划任务（带缓存）
    pub fn scheduled_items_cached(
        &self,
        cache: &crate::core::state::cache::QueryCache,
    ) -> Arc<Vec<Arc<ItemModel>>> {
        self.cached_query(cache, crate::core::state::cache::BoardQuery::Scheduled, || {
            self.scheduled_items()
        })
    }

    /// 获取已完成的任务（走 checked_set，保持 all_items 顺序）
    pub fn completed_items(&self) -> Vec<Arc<ItemModel>> {
        self.items_from_set(&self.checked_set)
    }

    /// 获取已完成的任务（带缓存）
    pub fn completed_items_cached(
        &self,
        cache: &crate::core::state::cache::QueryCache,
    ) -> Arc<Vec<Arc<ItemModel>>> {
        self.cached_query(cache, crate::core::state::cache::BoardQuery::Completed, || {
            self.completed_items()
        })
    }

    /// 获取置顶任务（未完成且已置顶）
    pub fn pinned_items(&self) -> Vec<Arc<ItemModel>> {
        self.pinned_set
            .iter()
            .filter_map(|id| self.id_map.get(id))
            .filter(|item| !item.checked)
            .cloned()
            .collect()
    }

    /// 收件箱数量。索引有效时直接读集合长度，不组装任务列表。
    pub fn inbox_count(&self) -> usize {
        self.membership_count(|m| m.inbox, self.inbox_set.len())
    }

    /// 今日看板数量。
    pub fn today_count(&self) -> usize {
        self.membership_count(|m| m.today, self.today_set.len())
    }

    /// 计划任务数量。
    pub fn scheduled_count(&self) -> usize {
        self.membership_count(|m| m.scheduled, self.scheduled_set.len())
    }

    /// 已完成数量。
    pub fn completed_count(&self) -> usize {
        self.checked_set.len()
    }

    /// 未完成的置顶数量。
    pub fn pinned_count(&self) -> usize {
        self.pinned_set
            .iter()
            .filter(|id| self.id_map.get(*id).is_some_and(|item| !item.checked))
            .count()
    }

    fn membership_count(&self, pred: impl Fn(BoardMembership) -> bool, indexed: usize) -> usize {
        if self.board_indexes_current() {
            return indexed;
        }
        let today = Self::today_date();
        self.all_items.iter().filter(|item| pred(board_membership(item, today))).count()
    }

    /// 获取置顶任务（带缓存）
    pub fn pinned_items_cached(
        &self,
        cache: &crate::core::state::cache::QueryCache,
    ) -> Arc<Vec<Arc<ItemModel>>> {
        self.cached_query(cache, crate::core::state::cache::BoardQuery::Pinned, || {
            self.pinned_items()
        })
    }

    /// 获取指定项目的任务（走 project_index，不复制 Vec）
    pub fn items_by_project(&self, project_id: &str) -> &[Arc<ItemModel>] {
        self.project_index.get(project_id).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn has_child_items(&self, parent_id: &str) -> bool {
        self.children_index.get(parent_id).is_some_and(|items| !items.is_empty())
    }

    /// 指定父任务下的子任务
    pub fn child_items(&self, parent_id: &str) -> Vec<Arc<ItemModel>> {
        let Some(items) = self.children_index.get(parent_id) else {
            return Vec::new();
        };
        let mut items = items.clone();
        sort_items_by_child_order(&mut items);
        items
    }

    /// 获取指定分区的任务（走 section_index，不复制 Vec）
    pub fn items_by_section(&self, section_id: &str) -> &[Arc<ItemModel>] {
        self.section_index.get(section_id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// 获取指定标签的任务（label_index + id_map）
    pub fn items_by_label(&self, label_id: &str) -> Vec<Arc<ItemModel>> {
        if let Some(item_ids) = self.label_index.get(label_id) {
            item_ids.iter().filter_map(|id| self.id_map.get(id).cloned()).collect()
        } else {
            self.query_items(|item| {
                item.labels
                    .as_deref()
                    .map(|raw| raw.split(';').any(|id| id.trim() == label_id))
                    .unwrap_or(false)
            })
        }
    }

    /// 更新所有任务
    pub fn set_items(&mut self, items: Vec<ItemModel>) {
        self.all_items = items.into_iter().map(Arc::new).collect();
        self.rebuild_indexes();
        self.mark_items_changed();
    }

    fn rebuild_id_map<M>(
        items: &[Arc<M>],
        map: &mut HashMap<String, Arc<M>>,
        id_of: impl Fn(&M) -> &str,
    ) {
        map.clear();
        map.extend(items.iter().map(|item| (id_of(item).to_string(), item.clone())));
    }

    fn upsert_id_map<M>(
        items: &mut Vec<Arc<M>>,
        map: &mut HashMap<String, Arc<M>>,
        item: Arc<M>,
        id: &str,
        same_id: impl Fn(&M) -> bool,
    ) {
        if let Some(pos) = items.iter().position(|m| same_id(m)) {
            items[pos] = item.clone();
        } else {
            items.push(item.clone());
        }
        map.insert(id.to_string(), item);
    }

    fn insert_id_map<M>(
        items: &mut Vec<Arc<M>>,
        map: &mut HashMap<String, Arc<M>>,
        item: Arc<M>,
        id: &str,
    ) {
        map.insert(id.to_string(), item.clone());
        items.push(item);
    }

    /// 指定项目下的分区（过滤时不先 clone 整表）
    pub fn sections_for_project(&self, project_id: &str) -> Vec<Arc<SectionModel>> {
        self.sections_ordered
            .iter()
            .filter(|section| section.project_id.as_deref() == Some(project_id))
            .cloned()
            .collect()
    }

    /// 已按 `section_order` 排好的全部分区。
    pub fn sections_in_order(&self) -> Vec<Arc<SectionModel>> {
        self.sections_ordered.clone()
    }

    /// 项目内未完成任务数（与侧栏计数一致）。
    pub fn unchecked_project_count(&self, project_id: &str) -> usize {
        self.unchecked_by_project.get(project_id).copied().unwrap_or(0)
    }

    /// 更新所有项目
    pub fn set_projects(&mut self, projects: Vec<ProjectModel>) {
        self.projects = projects.into_iter().map(Arc::new).collect();
        Self::rebuild_id_map(&self.projects, &mut self.project_by_id, |p| &p.id);
        self.mark_projects_changed();
    }

    /// 更新所有标签
    pub fn set_labels(&mut self, labels: Vec<LabelModel>) {
        self.labels = labels.into_iter().map(Arc::new).collect();
        Self::rebuild_id_map(&self.labels, &mut self.label_by_id, |l| &l.id);
        self.mark_labels_changed();
    }

    /// 更新所有分区
    pub fn set_sections(&mut self, sections: Vec<SectionModel>) {
        self.sections = sections.into_iter().map(Arc::new).collect();
        Self::rebuild_id_map(&self.sections, &mut self.section_by_id, |s| &s.id);
        self.mark_sections_changed();
    }

    /// 设置活跃项目
    pub fn set_active_project(&mut self, project: Option<Arc<ProjectModel>>) {
        self.active_project = project;
        self.bump_version();
        self.change_mask.active_project_changed = true;
        self.query_epoch = self.query_epoch.wrapping_add(1);
    }

    // ==================== 增量更新方法 ====================

    /// 增量更新单个任务
    ///
    /// 如果任务已存在则更新，否则添加到列表末尾
    pub fn update_item(&mut self, item: Arc<ItemModel>) {
        self.upsert_item(item);
        self.mark_items_changed();
    }

    fn upsert_item(&mut self, item: Arc<ItemModel>) {
        self.ensure_index_date();
        tracing::debug!("TodoStore::update_item - id: {}, due: {:?}", item.id, item.due);

        if let Some(old_item) = self.id_map.get(&item.id).cloned() {
            self.place_item(item.clone());
            self.update_item_index(&old_item, &item);
        } else {
            self.place_item(item.clone());
            self.add_item_to_index(&item);
        }
    }

    /// 删除单个任务
    pub fn remove_item(&mut self, id: &str) {
        self.remove_item_internal(id);
        self.mark_items_changed();
    }

    fn remove_item_internal(&mut self, id: &str) {
        self.ensure_index_date();
        if let Some(item) = self.id_map.get(id).cloned() {
            self.remove_item_from_index(&item);
            self.all_items.retain(|i| i.id != id);
            self.sync_item_positions();
        }
    }

    /// 原子地替换任务的 ID（用于临时 ID 变为真实 ID）
    pub fn replace_item_id(&mut self, old_id: &str, new_item: Arc<ItemModel>) {
        let new_id = new_item.id.clone();
        self.ensure_index_date();

        if let Some(old_item) = self.id_map.get(old_id).cloned() {
            self.remove_item_from_index(&old_item);
        }
        self.all_items.retain(|i| i.id != old_id);
        self.all_items.push(new_item.clone());
        self.sync_item_positions();
        self.add_item_to_index(&new_item);
        if let Some(prev_real) = self.id_mappings.insert(old_id.to_string(), new_id.clone())
            && prev_real != new_id
            && self.temp_by_real_id.get(&prev_real).is_some_and(|temp| temp == old_id)
        {
            self.temp_by_real_id.remove(&prev_real);
        }
        self.temp_by_real_id.insert(new_id, old_id.to_string());
        self.mark_items_changed();

        tracing::debug!("TodoStore: replaced temp ID {} with real ID {}", old_id, new_item.id);
    }

    /// 添加单个任务
    pub fn add_item(&mut self, item: Arc<ItemModel>) {
        self.add_item_internal(item);
        self.mark_items_changed();
    }

    fn add_item_internal(&mut self, item: Arc<ItemModel>) {
        self.ensure_index_date();
        self.place_item(item.clone());
        self.add_item_to_index(&item);
    }

    /// 根据ID获取单个任务
    pub fn get_item(&self, id: &str) -> Option<Arc<ItemModel>> {
        self.id_map.get(id).cloned()
    }

    /// 增量更新单个项目
    pub fn update_project(&mut self, project: Arc<ProjectModel>) {
        let id = project.id.clone();
        if self.active_project.as_ref().is_some_and(|p| p.id == id) {
            self.active_project = Some(project.clone());
        }
        Self::upsert_id_map(&mut self.projects, &mut self.project_by_id, project, &id, |p| {
            p.id == id
        });
        self.mark_projects_changed();
    }

    /// 删除单个项目，并返回下一个应该激活的项目
    ///
    /// 删除逻辑：
    /// 1. 找到被删除项目的索引位置
    /// 2. 如果删除的是当前活跃项目，则自动选择下一个项目
    /// 3. 如果删除的是最后一个项目，则选择前一个项目
    /// 4. 如果没有其他项目了，返回 None
    pub fn remove_project(&mut self, id: &str) -> Option<Arc<ProjectModel>> {
        // 找到被删除项目的索引
        let removed_index = self.projects.iter().position(|p| p.id == id);

        // 从列表中移除项目
        self.projects.retain(|p| p.id != id);
        self.project_by_id.remove(id);

        // 检查是否删除的是当前活跃项目
        let is_active_project = self.active_project.as_ref().map(|p| p.id == id).unwrap_or(false);

        // 计算下一个应该激活的项目
        let next_project = if is_active_project {
            if let Some(index) = removed_index {
                // 优先选择同一位置的下一个项目（因为删除后，原来的 index+1 变成了 index）
                // 如果 index 超出范围，则选择最后一个
                if index < self.projects.len() {
                    self.projects.get(index).cloned()
                } else if index > 0 {
                    self.projects.get(index - 1).cloned()
                } else {
                    // 如果只有一个项目且被删除了，返回 None
                    None
                }
            } else {
                None
            }
        } else {
            // 如果删除的不是当前活跃项目，保持当前活跃项目不变
            self.active_project.clone()
        };

        // 更新活跃项目
        if is_active_project {
            self.active_project = next_project.clone();
        }

        self.mark_projects_changed();

        next_project
    }

    /// 添加单个项目
    pub fn add_project(&mut self, project: Arc<ProjectModel>) {
        let id = project.id.clone();
        Self::insert_id_map(&mut self.projects, &mut self.project_by_id, project, &id);
        self.mark_projects_changed();
    }

    /// 将临时项目 ID 替换为落盘后的真实 ID
    pub fn replace_project_id(&mut self, old_id: &str, project: Arc<ProjectModel>) {
        if old_id == project.id {
            self.update_project(project);
            return;
        }
        let was_active = self.active_project.as_ref().is_some_and(|p| p.id == old_id);
        self.projects.retain(|p| p.id != old_id);
        self.project_by_id.remove(old_id);
        if was_active {
            self.active_project = Some(project.clone());
        }
        let id = project.id.clone();
        Self::insert_id_map(&mut self.projects, &mut self.project_by_id, project, &id);
        self.mark_projects_changed();
        if was_active {
            self.change_mask.active_project_changed = true;
        }
    }

    /// 根据ID获取单个项目
    pub fn get_project(&self, id: &str) -> Option<Arc<ProjectModel>> {
        self.project_by_id.get(id).cloned()
    }

    /// 侧栏用：根项目在前，子项目紧随其后（一层缩进）。
    pub fn projects_for_sidebar(&self) -> Vec<(Arc<ProjectModel>, bool)> {
        self.sidebar_projects.clone()
    }

    pub fn has_child_projects(&self, parent_id: &str) -> bool {
        self.project_parents.contains(parent_id)
    }

    /// 增量更新单个分区
    pub fn update_section(&mut self, section: Arc<SectionModel>) {
        let id = section.id.clone();
        Self::upsert_id_map(&mut self.sections, &mut self.section_by_id, section, &id, |s| {
            s.id == id
        });
        self.mark_sections_changed();
    }

    /// 删除单个分区
    pub fn remove_section(&mut self, id: &str) {
        self.sections.retain(|s| s.id != id);
        self.section_by_id.remove(id);
        self.mark_sections_changed();
    }

    /// 添加单个分区
    pub fn add_section(&mut self, section: Arc<SectionModel>) {
        let id = section.id.clone();
        Self::upsert_id_map(&mut self.sections, &mut self.section_by_id, section, &id, |s| {
            s.id == id
        });
        self.mark_sections_changed();
    }

    /// 根据ID获取单个分区
    pub fn get_section(&self, id: &str) -> Option<Arc<SectionModel>> {
        self.section_by_id.get(id).cloned()
    }

    // ==================== Label 增量更新方法 ====================

    /// 增量更新单个标签
    pub fn update_label(&mut self, label: Arc<LabelModel>) {
        let id = label.id.clone();
        Self::upsert_id_map(&mut self.labels, &mut self.label_by_id, label, &id, |l| l.id == id);
        self.mark_labels_changed();
    }

    /// 删除单个标签
    pub fn remove_label(&mut self, id: &str) {
        self.labels.retain(|l| l.id != id);
        self.label_by_id.remove(id);
        self.mark_labels_changed();

        let item_ids: Vec<String> = self
            .all_items
            .iter()
            .filter(|item| {
                item.labels.as_deref().is_some_and(|raw| raw.split(';').any(|part| part == id))
            })
            .map(|item| item.id.clone())
            .collect();
        if item_ids.is_empty() {
            return;
        }
        for item_id in item_ids {
            let Some(item) = self.get_item(&item_id) else {
                continue;
            };
            let mut next = (*item).clone();
            if let Some(raw) = next.labels.as_deref() {
                let kept: Vec<&str> =
                    raw.split(';').filter(|part| !part.is_empty() && *part != id).collect();
                next.labels = if kept.is_empty() { None } else { Some(kept.join(";")) };
            }
            self.upsert_item(Arc::new(next));
        }
        self.mark_items_changed();
    }

    /// 添加单个标签（已存在则覆盖，避免乐观插入重复）
    pub fn add_label(&mut self, label: Arc<LabelModel>) {
        let id = label.id.clone();
        Self::upsert_id_map(&mut self.labels, &mut self.label_by_id, label, &id, |l| l.id == id);
        self.mark_labels_changed();
    }

    /// 根据ID获取单个标签
    pub fn get_label(&self, id: &str) -> Option<Arc<LabelModel>> {
        self.label_by_id.get(id).cloned()
    }

    /// 标签选择器/看板用：收藏在前，再按名称。
    pub fn labels_for_picker(&self) -> Vec<Arc<LabelModel>> {
        self.labels_ordered.clone()
    }

    /// 任务上挂的标签（按 labels 字段顺序，跳过已删标签）。
    /// 走增量维护的缓存，渲染热路径零分配。
    pub fn labels_for_item(&self, item: &ItemModel) -> std::borrow::Cow<'_, [Arc<LabelModel>]> {
        if let Some(labels) = self.labels_by_item.get(&item.id) {
            return std::borrow::Cow::Borrowed(labels.as_slice());
        }
        let labels = item
            .labels
            .as_deref()
            .unwrap_or("")
            .split(';')
            .filter(|id| !id.is_empty())
            .filter_map(|id| self.label_by_id.get(id).cloned())
            .collect::<Vec<_>>();
        std::borrow::Cow::Owned(labels)
    }

    pub(super) fn update_item_labels_cache(&mut self, item: &Arc<ItemModel>) {
        let labels: Vec<Arc<LabelModel>> = item
            .labels
            .as_deref()
            .unwrap_or("")
            .split(';')
            .filter(|id| !id.is_empty())
            .filter_map(|id| self.label_by_id.get(id).cloned())
            .collect();
        if labels.is_empty() {
            self.labels_by_item.remove(&item.id);
        } else {
            self.labels_by_item.insert(item.id.clone(), labels);
        }
    }

    pub(super) fn rebuild_item_labels_cache(&mut self) {
        self.labels_by_item.clear();
        for i in 0..self.all_items.len() {
            let item = self.all_items[i].clone();
            self.update_item_labels_cache(&item);
        }
    }
}

impl Default for TodoStore {
    fn default() -> Self {
        Self::new()
    }
}

mod index;
mod search;

#[cfg(test)]
mod tests;
