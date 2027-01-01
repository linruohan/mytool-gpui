use std::{collections::HashMap, sync::Arc};

use gpui::App;
use todos::entity::SectionModel;

use crate::todo_state::TodoStore;

/// 置顶项与分区的关系。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinnedLayout {
    /// 看板：置顶项只出现在置顶区，不再进入分区。
    Exclusive,
    /// 项目面板：置顶项同时出现在所属分区里。
    Inclusive,
}

/// 按置顶 / 过期 / 今日 / 分区拆好的任务分组。
#[derive(Default)]
pub struct GroupedItems {
    pub pinned: Vec<(usize, Arc<todos::entity::ItemModel>)>,
    pub past_due: Vec<(usize, Arc<todos::entity::ItemModel>)>,
    pub due_today: Vec<(usize, Arc<todos::entity::ItemModel>)>,
    pub no_section: Vec<(usize, Arc<todos::entity::ItemModel>)>,
    pub sections: HashMap<String, Vec<(usize, Arc<todos::entity::ItemModel>)>>,
}

/// 将任务列表按置顶策略与今日看板规则分组。
pub fn group_items(
    items: &[Arc<todos::entity::ItemModel>],
    pinned: PinnedLayout,
    today_board: bool,
) -> GroupedItems {
    let mut grouped = GroupedItems::default();
    let today = todos::utils::today_local();

    let push_sectioned =
        |grouped: &mut GroupedItems, i: usize, item_model: Arc<todos::entity::ItemModel>| {
            match item_model.section_id.as_deref() {
                None | Some("") => grouped.no_section.push((i, item_model)),
                Some(sid) => {
                    grouped.sections.entry(sid.to_string()).or_default().push((i, item_model));
                },
            }
        };

    for (i, item) in items.iter().enumerate() {
        let item_model = item.clone();
        match pinned {
            PinnedLayout::Exclusive => {
                if item_model.pinned {
                    grouped.pinned.push((i, item_model));
                    continue;
                }
                if today_board {
                    match item_model.due_date_naive() {
                        Some(due) if due < today => grouped.past_due.push((i, item_model)),
                        Some(due) if due == today => grouped.due_today.push((i, item_model)),
                        None => push_sectioned(&mut grouped, i, item_model),
                        Some(_) => {},
                    }
                } else {
                    push_sectioned(&mut grouped, i, item_model);
                }
            },
            PinnedLayout::Inclusive => {
                if !item_model.checked && item_model.pinned {
                    grouped.pinned.push((i, item_model.clone()));
                }
                push_sectioned(&mut grouped, i, item_model);
            },
        }
    }

    sort_item_pairs(&mut grouped.pinned);
    sort_item_pairs(&mut grouped.past_due);
    sort_item_pairs(&mut grouped.due_today);
    sort_item_pairs(&mut grouped.no_section);
    for items in grouped.sections.values_mut() {
        sort_item_pairs(items);
    }

    grouped
}

fn sort_item_pairs(items: &mut Vec<(usize, Arc<todos::entity::ItemModel>)>) {
    items.sort_by(|a, b| {
        a.1.child_order
            .unwrap_or(i32::MAX)
            .cmp(&b.1.child_order.unwrap_or(i32::MAX))
            .then_with(|| a.1.id.cmp(&b.1.id))
    });
}

/// 在同一分组、同一父任务下按 `child_order` 交换相邻项。
pub fn reorder_sibling_pairs(
    group: &[(usize, Arc<todos::entity::ItemModel>)],
    active_index: usize,
    delta: i32,
) -> Option<Vec<Arc<todos::entity::ItemModel>>> {
    let active = group.iter().find(|(i, _)| *i == active_index)?.1.clone();
    let parent = active.parent_id.clone();
    let mut siblings: Vec<(usize, Arc<todos::entity::ItemModel>)> =
        group.iter().filter(|(_, item)| item.parent_id == parent).cloned().collect();
    sort_item_pairs(&mut siblings);
    let pos = siblings.iter().position(|(i, _)| *i == active_index)?;
    let new_pos = i32::try_from(pos).ok()?.saturating_add(delta);
    if new_pos < 0 || new_pos >= siblings.len() as i32 {
        return None;
    }
    siblings.swap(pos, new_pos as usize);
    Some(
        siblings
            .into_iter()
            .enumerate()
            .map(|(ord, (_, item))| {
                let mut item = (*item).clone();
                item.child_order = Some(ord as i32);
                Arc::new(item)
            })
            .collect(),
    )
}

/// 将 `from_id` 拖到 `to_id` 处：插入到目标前方，并重写同级 `child_order`。
/// 仅处理同一父任务、分区、项目、置顶与完成状态的兄弟项。
pub fn reorder_drop_among_siblings(
    items: &[Arc<todos::entity::ItemModel>],
    from_id: &str,
    to_id: &str,
) -> Option<Vec<Arc<todos::entity::ItemModel>>> {
    if from_id == to_id {
        return None;
    }
    let from = items.iter().find(|item| item.id == from_id)?;
    let to = items.iter().find(|item| item.id == to_id)?;
    if from.parent_id != to.parent_id
        || from.section_id != to.section_id
        || from.project_id != to.project_id
        || from.pinned != to.pinned
        || from.checked != to.checked
    {
        return None;
    }
    let parent = from.parent_id.clone();
    let section = from.section_id.clone();
    let project = from.project_id.clone();
    let pinned = from.pinned;
    let checked = from.checked;
    let mut siblings: Vec<Arc<todos::entity::ItemModel>> = items
        .iter()
        .filter(|item| {
            !item.is_deleted
                && item.parent_id == parent
                && item.section_id == section
                && item.project_id == project
                && item.pinned == pinned
                && item.checked == checked
        })
        .cloned()
        .collect();
    siblings.sort_by(|a, b| {
        a.child_order
            .unwrap_or(i32::MAX)
            .cmp(&b.child_order.unwrap_or(i32::MAX))
            .then_with(|| a.id.cmp(&b.id))
    });
    let from_pos = siblings.iter().position(|item| item.id == from_id)?;
    let to_pos = siblings.iter().position(|item| item.id == to_id)?;
    let moved = siblings.remove(from_pos);
    let insert_at = if from_pos < to_pos { to_pos - 1 } else { to_pos };
    siblings.insert(insert_at, moved);
    Some(
        siblings
            .into_iter()
            .enumerate()
            .map(|(ord, item)| {
                let mut item = (*item).clone();
                item.child_order = Some(ord as i32);
                Arc::new(item)
            })
            .collect(),
    )
}

/// 拖放到目标行后，按兄弟关系重写 `child_order` 并批量保存。
pub fn drop_reorder_items(from_id: &str, to_id: &str, cx: &mut App) {
    let updated = {
        let store = cx.global::<TodoStore>();
        reorder_drop_among_siblings(&store.all_items, from_id, to_id)
    };
    let Some(updated) = updated else {
        return;
    };
    crate::core::actions::batch::batch_update_items(updated, cx);
}

fn item_parent_id(item: &todos::entity::ItemModel) -> Option<&str> {
    item.parent_id.as_deref().filter(|id| !id.is_empty())
}

fn sort_by_child_order(items: &mut [Arc<todos::entity::ItemModel>]) {
    items.sort_by(|a, b| {
        a.child_order
            .unwrap_or(i32::MAX)
            .cmp(&b.child_order.unwrap_or(i32::MAX))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn collect_siblings(
    items: &[Arc<todos::entity::ItemModel>],
    parent: Option<&str>,
    prototype: &todos::entity::ItemModel,
) -> Vec<Arc<todos::entity::ItemModel>> {
    let mut siblings: Vec<Arc<todos::entity::ItemModel>> = items
        .iter()
        .filter(|item| {
            !item.is_deleted
                && item_parent_id(item) == parent
                && item.section_id == prototype.section_id
                && item.project_id == prototype.project_id
                && item.pinned == prototype.pinned
                && item.checked == prototype.checked
        })
        .cloned()
        .collect();
    sort_by_child_order(&mut siblings);
    siblings
}

fn rewrite_child_orders(
    siblings: Vec<Arc<todos::entity::ItemModel>>,
) -> Vec<Arc<todos::entity::ItemModel>> {
    siblings
        .into_iter()
        .enumerate()
        .map(|(ord, item)| {
            let mut item = (*item).clone();
            item.child_order = Some(ord as i32);
            Arc::new(item)
        })
        .collect()
}

/// 将 `item_id` 降为上一条同级任务的子任务（仅一层）。
pub fn indent_item_among(
    items: &[Arc<todos::entity::ItemModel>],
    item_id: &str,
) -> Option<Vec<Arc<todos::entity::ItemModel>>> {
    let item = items.iter().find(|item| item.id == item_id)?;
    if item_parent_id(item).is_some() {
        return None;
    }
    if items
        .iter()
        .any(|other| !other.is_deleted && item_parent_id(other) == Some(item.id.as_str()))
    {
        return None;
    }
    let roots = collect_siblings(items, None, item);
    let pos = roots.iter().position(|root| root.id == item_id)?;
    if pos == 0 {
        return None;
    }
    let new_parent = roots[pos - 1].clone();
    if item_parent_id(&new_parent).is_some() {
        return None;
    }
    let remaining_roots: Vec<_> = roots.into_iter().filter(|root| root.id != item_id).collect();
    let mut children = collect_siblings(items, Some(new_parent.id.as_str()), item);
    let mut moved = item.as_ref().clone();
    moved.parent_id = Some(new_parent.id.clone());
    children.push(Arc::new(moved));
    let mut updated = rewrite_child_orders(remaining_roots);
    updated.extend(rewrite_child_orders(children));
    Some(updated)
}

/// 将子任务升为原父任务的同级，插在父任务后面。
pub fn outdent_item_among(
    items: &[Arc<todos::entity::ItemModel>],
    item_id: &str,
) -> Option<Vec<Arc<todos::entity::ItemModel>>> {
    let item = items.iter().find(|item| item.id == item_id)?;
    let parent_id = item_parent_id(item)?;
    let parent = items.iter().find(|item| item.id == parent_id)?;
    let mut old_siblings = collect_siblings(items, Some(parent_id), item);
    old_siblings.retain(|sibling| sibling.id != item_id);
    let new_parent = item_parent_id(parent);
    let mut new_siblings = collect_siblings(items, new_parent, parent);
    let parent_pos = new_siblings.iter().position(|sibling| sibling.id == parent_id)?;
    let mut moved = item.as_ref().clone();
    moved.parent_id = new_parent.map(str::to_string);
    new_siblings.insert(parent_pos + 1, Arc::new(moved));
    let mut updated = rewrite_child_orders(old_siblings);
    updated.extend(rewrite_child_orders(new_siblings));
    Some(updated)
}

pub fn indent_item(item_id: &str, cx: &mut App) -> bool {
    let updated = {
        let store = cx.global::<TodoStore>();
        indent_item_among(&store.all_items, item_id)
    };
    let Some(updated) = updated else {
        return false;
    };
    crate::core::actions::batch::batch_update_items(updated, cx);
    true
}

pub fn outdent_item(item_id: &str, cx: &mut App) -> bool {
    let updated = {
        let store = cx.global::<TodoStore>();
        outdent_item_among(&store.all_items, item_id)
    };
    let Some(updated) = updated else {
        return false;
    };
    crate::core::actions::batch::batch_update_items(updated, cx);
    true
}

fn section_project_key(section: &SectionModel) -> Option<&str> {
    section.project_id.as_deref().filter(|id| !id.is_empty())
}

/// 将 `from_id` 分区拖到 `to_id` 处：插入到目标前方，并重写同项目 `section_order`。
pub fn reorder_drop_among_sections(
    sections: &[Arc<SectionModel>],
    from_id: &str,
    to_id: &str,
) -> Option<Vec<Arc<SectionModel>>> {
    if from_id == to_id {
        return None;
    }
    let from = sections.iter().find(|section| section.id == from_id)?;
    let to = sections.iter().find(|section| section.id == to_id)?;
    if section_project_key(from) != section_project_key(to) {
        return None;
    }
    let project = section_project_key(from).map(str::to_string);
    let mut siblings: Vec<Arc<SectionModel>> = sections
        .iter()
        .filter(|section| {
            !section.is_deleted
                && !section.is_archived
                && !section.hidded
                && section_project_key(section).map(str::to_string) == project
        })
        .cloned()
        .collect();
    crate::todo_state::sort_sections_by_order(&mut siblings);
    let from_pos = siblings.iter().position(|section| section.id == from_id)?;
    let to_pos = siblings.iter().position(|section| section.id == to_id)?;
    let moved = siblings.remove(from_pos);
    let insert_at = if from_pos < to_pos { to_pos - 1 } else { to_pos };
    siblings.insert(insert_at, moved);
    Some(
        siblings
            .into_iter()
            .enumerate()
            .map(|(ord, section)| {
                let mut section = (*section).clone();
                section.section_order = Some(ord as i32);
                Arc::new(section)
            })
            .collect(),
    )
}

/// 拖放到目标分区后，按同项目关系重写 `section_order` 并保存。
pub fn drop_reorder_sections(from_id: &str, to_id: &str, cx: &mut App) {
    let updated = {
        let store = cx.global::<TodoStore>();
        reorder_drop_among_sections(&store.sections, from_id, to_id)
    };
    let Some(updated) = updated else {
        return;
    };
    crate::todo_actions::batch_update_sections(updated, cx);
}

/// 在多个分组中找到包含 `active_index` 的那一组再排序。
pub fn reorder_in_groups(
    groups: &[&[(usize, Arc<todos::entity::ItemModel>)]],
    active_index: usize,
    delta: i32,
) -> Option<Vec<Arc<todos::entity::ItemModel>>> {
    for group in groups {
        if group.iter().any(|(i, _)| *i == active_index) {
            return reorder_sibling_pairs(group, active_index, delta);
        }
    }
    None
}

/// 修正选中下标，避免越界；未选中时保持未选中。
pub fn clamp_active_index(active_index: &mut Option<usize>, len: usize) {
    if let Some(ix) = *active_index {
        if len == 0 || ix >= len {
            *active_index = None;
        }
    }
}
