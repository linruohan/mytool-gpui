use todos::entity::ItemModel;

use super::*;

impl TodoStore {
    /// 按标题 / 描述 / 标签名 / 项目名搜索；`p1`–`p4` 按优先级过滤。
    pub fn search_items(&self, query: &str) -> Vec<Arc<ItemModel>> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let priority_filter = match q.as_str() {
            "p1" | "高" | "高优先级" => Some(1),
            "p2" | "中" | "中优先级" => Some(2),
            "p3" | "低" | "低优先级" => Some(3),
            "p4" | "无" | "无优先级" => Some(4),
            _ => None,
        };
        self.all_items
            .iter()
            .filter(|item| !item.is_deleted)
            .filter(|item| {
                if let Some(priority) = priority_filter {
                    return item.priority.unwrap_or(4) == priority;
                }
                if contains_ignore_case(&item.content, &q) {
                    return true;
                }
                if item
                    .description
                    .as_deref()
                    .is_some_and(|description| contains_ignore_case(description, &q))
                {
                    return true;
                }
                if item.labels.as_deref().unwrap_or("").split(';').any(|id| {
                    let id = id.trim();
                    !id.is_empty()
                        && self
                            .label_by_id
                            .get(id)
                            .is_some_and(|label| contains_ignore_case(&label.name, &q))
                }) {
                    return true;
                }
                item.project_id
                    .as_deref()
                    .and_then(|id| self.project_by_id.get(id))
                    .is_some_and(|project| contains_ignore_case(&project.name, &q))
            })
            .take(40)
            .cloned()
            .collect()
    }
}

/// ASCII 查询按字节比较，避免每个任务都分配一份小写字符串。
fn contains_ignore_case(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    if needle_lower.is_ascii() && haystack.is_ascii() {
        let needle = needle_lower.as_bytes();
        let haystack = haystack.as_bytes();
        return haystack.len() >= needle.len()
            && haystack.windows(needle.len()).any(|window| window.eq_ignore_ascii_case(needle));
    }
    haystack.to_lowercase().contains(needle_lower)
}
