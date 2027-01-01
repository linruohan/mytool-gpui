use std::sync::Arc;

use todos::entity::ItemModel;

use super::*;

// ==================== 索引操作 Trait ====================

/// 索引操作统一接口
///
/// 提供统一的索引更新方法，消除重复代码
pub(super) trait IndexOperation {
    /// 更新项目索引
    ///
    /// # 参数
    /// - `item`: 要操作的任务
    /// - `add`: true 表示添加，false 表示移除
    fn update_project_index(&mut self, item: &Arc<ItemModel>, add: bool);

    /// 更新分区索引
    fn update_section_index(&mut self, item: &Arc<ItemModel>, add: bool);

    /// 更新完成状态索引
    fn update_checked_set(&mut self, item: &Arc<ItemModel>, add: bool);

    /// 更新置顶状态索引
    fn update_pinned_set(&mut self, item: &Arc<ItemModel>, add: bool);

    /// 🚀 6.8优化：更新标签索引
    fn update_label_index(&mut self, item: &Arc<ItemModel>, add: bool);

    /// 更新 id → item 映射
    fn update_id_map(&mut self, item: &Arc<ItemModel>, add: bool);

    /// 更新 parent_id → 子任务
    fn update_children_index(&mut self, item: &Arc<ItemModel>, add: bool);

    /// 刷新任务的标签展示缓存
    fn update_item_labels_cache(&mut self, item: &Arc<ItemModel>);

    /// 移除任务的标签展示缓存
    fn remove_item_labels_cache(&mut self, id: &str);

    /// 添加任务到所有索引
    fn add_to_all_indexes(&mut self, item: &Arc<ItemModel>) {
        self.update_id_map(item, true);
        self.update_project_index(item, true);
        self.update_section_index(item, true);
        self.update_checked_set(item, true);
        self.update_pinned_set(item, true);
        self.update_label_index(item, true);
        self.update_item_labels_cache(item);
        self.update_children_index(item, true);
    }

    /// 从所有索引移除任务
    fn remove_from_all_indexes(&mut self, item: &Arc<ItemModel>) {
        self.update_project_index(item, false);
        self.update_section_index(item, false);
        self.update_checked_set(item, false);
        self.update_pinned_set(item, false);
        self.update_label_index(item, false);
        self.remove_item_labels_cache(&item.id);
        self.update_children_index(item, false);
        self.update_id_map(item, false);
    }
}

impl TodoStore {
    /// 将任务添加到索引（使用统一的 trait 方法）
    pub(super) fn add_item_to_index(&mut self, item: &Arc<ItemModel>) {
        self.add_to_all_indexes(item);
        self.adjust_unchecked_project(item, true);
        self.apply_board_membership(item, true);
    }

    pub(super) fn remove_item_from_index(&mut self, item: &Arc<ItemModel>) {
        self.apply_board_membership(item, false);
        self.adjust_unchecked_project(item, false);
        self.remove_from_all_indexes(item);
    }

    /// 更新任务索引（处理状态变化）
    ///
    /// 🚀 性能优化：只更新变化的索引，而不是全部移除再添加
    pub(super) fn update_item_index(
        &mut self,
        old_item: &Arc<ItemModel>,
        new_item: &Arc<ItemModel>,
    ) {
        #[cfg(debug_assertions)]
        let start = std::time::Instant::now();

        // 🚀 优化 1: 检查项目 ID 是否变化
        if old_item.project_id != new_item.project_id {
            self.update_project_index(old_item, false);
            self.update_project_index(new_item, true);
        } else if let Some(project_id) = &new_item.project_id
            && !project_id.is_empty()
            && let Some(items) = self.project_index.get_mut(project_id)
            && let Some(pos) = items.iter().position(|i| i.id == new_item.id)
        {
            items[pos] = new_item.clone();
        }

        // 🚀 优化 2: 检查分区 ID 是否变化
        if old_item.section_id != new_item.section_id {
            self.update_section_index(old_item, false);
            self.update_section_index(new_item, true);
        } else if let Some(section_id) = &new_item.section_id
            && !section_id.is_empty()
            && let Some(items) = self.section_index.get_mut(section_id)
            && let Some(pos) = items.iter().position(|i| i.id == new_item.id)
        {
            items[pos] = new_item.clone();
        }

        // 始终刷新 id_map 中的 Arc
        self.update_id_map(new_item, true);

        // 🚀 优化 3: 检查完成状态是否变化
        if old_item.checked != new_item.checked {
            self.update_checked_set(new_item, true);
        }

        // 🚀 优化 4: 检查置顶状态是否变化
        if old_item.pinned != new_item.pinned {
            self.update_pinned_set(new_item, true);
        }

        // 🚀 6.8优化 5: 检查标签是否变化
        if old_item.labels != new_item.labels {
            self.update_label_index(old_item, false);
            self.update_label_index(new_item, true);
            self.update_item_labels_cache(new_item);
        }

        if old_item.project_id != new_item.project_id || old_item.checked != new_item.checked {
            self.adjust_unchecked_project(old_item, false);
            self.adjust_unchecked_project(new_item, true);
        }

        if old_item.parent_id != new_item.parent_id {
            self.update_children_index(old_item, false);
            self.update_children_index(new_item, true);
        } else if let Some(parent_id) = item_parent_key(new_item)
            && let Some(items) = self.children_index.get_mut(parent_id)
            && let Some(pos) = items.iter().position(|i| i.id == new_item.id)
        {
            items[pos] = new_item.clone();
        }

        self.apply_board_membership(old_item, false);
        self.apply_board_membership(new_item, true);

        #[cfg(debug_assertions)]
        {
            let duration = start.elapsed();
            self.index_stats.incremental_update_count += 1;

            let count = self.index_stats.incremental_update_count as u128;
            let old_avg = self.index_stats.avg_incremental_update_us;
            let new_duration_us = duration.as_micros();
            self.index_stats.avg_incremental_update_us =
                (old_avg * (count - 1) + new_duration_us) / count;

            if duration.as_micros() > 1000 {
                tracing::warn!(
                    "Slow incremental index update: {:?} (update #{})",
                    duration,
                    self.index_stats.incremental_update_count
                );
            }
        }
    }
}

// ==================== IndexOperation Trait 实现 ====================

impl IndexOperation for TodoStore {
    fn update_item_labels_cache(&mut self, item: &Arc<ItemModel>) {
        TodoStore::update_item_labels_cache(self, item);
    }

    fn remove_item_labels_cache(&mut self, id: &str) {
        self.labels_by_item.remove(id);
    }

    /// 更新项目索引
    fn update_project_index(&mut self, item: &Arc<ItemModel>, add: bool) {
        if let Some(project_id) = &item.project_id
            && !project_id.is_empty()
        {
            if add {
                self.project_index.entry(project_id.clone()).or_default().push(item.clone());
            } else if let Some(items) = self.project_index.get_mut(project_id) {
                items.retain(|i| i.id != item.id);
                if items.is_empty() {
                    self.project_index.remove(project_id);
                }
            }
        }
    }

    /// 更新分区索引
    fn update_section_index(&mut self, item: &Arc<ItemModel>, add: bool) {
        if let Some(section_id) = &item.section_id
            && !section_id.is_empty()
        {
            if add {
                self.section_index.entry(section_id.clone()).or_default().push(item.clone());
            } else if let Some(items) = self.section_index.get_mut(section_id) {
                items.retain(|i| i.id != item.id);
                if items.is_empty() {
                    self.section_index.remove(section_id);
                }
            }
        }
    }

    /// 更新完成状态索引
    fn update_checked_set(&mut self, item: &Arc<ItemModel>, add: bool) {
        if add && item.checked {
            self.checked_set.insert(item.id.clone());
        } else {
            self.checked_set.remove(&item.id);
        }
    }

    /// 更新置顶状态索引
    fn update_pinned_set(&mut self, item: &Arc<ItemModel>, add: bool) {
        if add && item.pinned {
            self.pinned_set.insert(item.id.clone());
        } else {
            self.pinned_set.remove(&item.id);
        }
    }

    /// 🚀 6.8优化：更新标签索引
    ///
    /// 解析 item.labels（分号分隔的标签 ID 列表），
    /// 维护 label_id -> item_ids 的反查索引。
    fn update_label_index(&mut self, item: &Arc<ItemModel>, add: bool) {
        let Some(raw) = item.labels.as_deref() else {
            return;
        };
        if raw.is_empty() {
            return;
        }

        if add {
            // 添加：将 item.id 加入各标签对应的列表
            for label_id in raw.split(';') {
                let label_id = label_id.trim();
                if label_id.is_empty() {
                    continue;
                }
                let entry = self.label_index.entry(label_id.to_string()).or_default();
                if !entry.iter().any(|id| id == &item.id) {
                    entry.push(item.id.clone());
                }
            }
        } else {
            // 移除：从各标签对应的列表中移除 item.id
            for label_id in raw.split(';') {
                let label_id = label_id.trim();
                if label_id.is_empty() {
                    continue;
                }
                if let Some(items) = self.label_index.get_mut(label_id) {
                    items.retain(|id| id != &item.id);
                    if items.is_empty() {
                        self.label_index.remove(label_id);
                    }
                }
            }
        }
    }

    fn update_id_map(&mut self, item: &Arc<ItemModel>, add: bool) {
        if add {
            self.id_map.insert(item.id.clone(), item.clone());
        } else {
            self.id_map.remove(&item.id);
        }
    }

    fn update_children_index(&mut self, item: &Arc<ItemModel>, add: bool) {
        let Some(parent_id) = item_parent_key(item) else {
            return;
        };
        if add {
            let entry = self.children_index.entry(parent_id.to_string()).or_default();
            if let Some(pos) = entry.iter().position(|child| child.id == item.id) {
                entry[pos] = item.clone();
            } else {
                entry.push(item.clone());
            }
        } else if let Some(items) = self.children_index.get_mut(parent_id) {
            items.retain(|child| child.id != item.id);
            if items.is_empty() {
                self.children_index.remove(parent_id);
            }
        }
    }
}

fn item_parent_key(item: &ItemModel) -> Option<&str> {
    item.parent_id.as_deref().filter(|id| !id.is_empty())
}
