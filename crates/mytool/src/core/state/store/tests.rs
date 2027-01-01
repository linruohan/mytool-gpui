use todos::DueDate;

use super::*;

fn create_test_item(id: &str, checked: bool, pinned: bool, due: Option<&str>) -> ItemModel {
    let due_json = due.map(|d| {
        // 创建完整的 DueDate 结构
        let due_date = DueDate {
            date: d.to_string(),
            timezone: "UTC".to_string(),
            recurrency_weeks: "".to_string(),
            is_recurring: false,
            recurrency_type: todos::enums::RecurrencyType::NONE,
            recurrency_interval: 0,
            recurrency_count: 0,
            recurrency_end: "".to_string(),
            recurrency_supported: false,
        };
        serde_json::to_value(due_date).unwrap()
    });

    ItemModel { id: id.to_string(), checked, pinned, due: due_json, ..Default::default() }
}

fn create_test_item_with_project(
    id: &str,
    checked: bool,
    pinned: bool,
    due: Option<&str>,
    project_id: &str,
) -> ItemModel {
    let mut item = create_test_item(id, checked, pinned, due);
    item.project_id = Some(project_id.to_string());
    item
}

#[test]
fn test_inbox_items() {
    let mut store = TodoStore::new();

    let today = todos::utils::now_local_string();
    let yesterday = todos::utils::format_datetime(
        todos::utils::now_local()
            .checked_sub(jiff::Span::new().days(1))
            .unwrap_or_else(|_| todos::utils::now_local()),
    );
    let tomorrow = todos::utils::format_datetime(
        todos::utils::now_local()
            .checked_add(jiff::Span::new().days(1))
            .unwrap_or_else(|_| todos::utils::now_local()),
    );

    store.set_items(vec![
        create_test_item("1", false, false, None),
        create_test_item("2", true, false, None),
        create_test_item("3", false, false, None),
        create_test_item("4", false, false, Some(&yesterday)),
        create_test_item("5", false, false, Some(&today)),
        create_test_item("6", false, false, Some(&tomorrow)),
        create_test_item_with_project("7", false, false, None, "proj1"),
    ]);

    let inbox = store.inbox_items();
    assert_eq!(inbox.len(), 3);

    let ids: Vec<&str> = inbox.iter().map(|i| i.id.as_str()).collect();
    assert!(ids.contains(&"1"));
    assert!(ids.contains(&"3"));
    assert!(!ids.contains(&"4"));
    assert!(ids.contains(&"6"));
    assert!(!ids.contains(&"2"));
    assert!(!ids.contains(&"5"));
    assert!(!ids.contains(&"7"));
}

#[test]
fn test_pinned_items() {
    let mut store = TodoStore::new();
    store.set_items(vec![
        create_test_item("1", false, true, None),
        create_test_item("2", false, false, None),
        create_test_item("3", true, true, None),
    ]);

    let pinned = store.pinned_items();
    assert_eq!(pinned.len(), 1);
    assert_eq!(pinned[0].id, "1");
}

#[test]
fn test_items_by_project_uses_index() {
    let mut store = TodoStore::new();
    store.set_items(vec![
        create_test_item_with_project("1", false, false, None, "p1"),
        create_test_item_with_project("2", false, false, None, "p1"),
        create_test_item_with_project("3", false, false, None, "p2"),
        create_test_item("4", false, false, None),
    ]);

    let p1 = store.items_by_project("p1");
    assert_eq!(p1.len(), 2);
    let p2 = store.items_by_project("p2");
    assert_eq!(p2.len(), 1);
}

#[test]
fn test_label_index_rebuild_clears() {
    let mut store = TodoStore::new();
    let mut a = create_test_item("1", false, false, None);
    a.labels = Some("l1".to_string());
    store.set_items(vec![a.clone(), create_test_item("2", false, false, None)]);
    assert_eq!(store.items_by_label("l1").len(), 1);

    // 再次 set_items 应清空后重建，不应重复
    store.set_items(vec![a]);
    assert_eq!(store.items_by_label("l1").len(), 1);
}

#[test]
fn test_today_items_include_overdue_and_leave_after_reschedule() {
    let mut store = TodoStore::new();
    let yesterday = todos::utils::format_datetime(
        todos::utils::now_local()
            .checked_sub(jiff::Span::new().days(1))
            .unwrap_or_else(|_| todos::utils::now_local()),
    );
    let tomorrow = todos::utils::format_datetime(
        todos::utils::now_local()
            .checked_add(jiff::Span::new().days(1))
            .unwrap_or_else(|_| todos::utils::now_local()),
    );

    store.set_items(vec![create_test_item("overdue", false, false, Some(&yesterday))]);
    assert_eq!(store.today_items().len(), 1);
    assert_eq!(store.today_count(), 1);
    assert!(store.inbox_items().is_empty());
    assert_eq!(store.inbox_count(), 0);

    store.update_item(Arc::new(create_test_item("overdue", false, false, Some(&tomorrow))));
    assert!(store.today_items().is_empty());
    assert_eq!(store.today_count(), 0);
    assert_eq!(store.scheduled_items().len(), 1);
    assert_eq!(store.scheduled_count(), 1);
}

#[test]
fn test_incremental_board_indexes_follow_updates() {
    let mut store = TodoStore::new();
    let today = todos::utils::now_local_string();

    store.set_items(vec![
        create_test_item("inbox", false, false, None),
        create_test_item("today", false, false, Some(&today)),
    ]);
    assert_eq!(store.inbox_items().len(), 1);
    assert_eq!(store.today_items().len(), 1);
    assert_eq!(store.scheduled_items().len(), 1);

    let mut moved = create_test_item("inbox", false, false, Some(&today));
    moved.id = "inbox".to_string();
    store.update_item(Arc::new(moved));
    assert!(store.inbox_items().is_empty());
    assert_eq!(store.today_items().len(), 2);

    store.remove_item("today");
    assert_eq!(store.today_items().len(), 1);
    assert_eq!(store.completed_items().len(), 0);
}

#[test]
fn consecutive_item_updates_bump_version_each_time() {
    let mut store = TodoStore::new();
    store.set_items(vec![create_test_item("a", false, false, None)]);
    let v1 = store.version();
    store.update_item(Arc::new(create_test_item("a", false, true, None)));
    let v2 = store.version();
    store.update_item(Arc::new(create_test_item("a", true, true, None)));
    let v3 = store.version();
    assert!(v2 > v1);
    assert!(v3 > v2);
    assert!(store.peek_change_mask().items_changed);
}

#[test]
fn test_cached_query_shares_arc() {
    let mut store = TodoStore::new();
    store.set_items(vec![create_test_item("1", false, false, None)]);
    let cache = crate::core::state::QueryCache::new();
    let a = store.inbox_items_cached(&cache);
    let b = store.inbox_items_cached(&cache);
    assert!(Arc::ptr_eq(&a, &b));
    assert_eq!(a.len(), 1);

    store.update_item(Arc::new(create_test_item("1", true, false, None)));
    let c = store.inbox_items_cached(&cache);
    assert!(!Arc::ptr_eq(&a, &c));
    assert!(c.is_empty());
}

#[test]
fn test_entity_lookups_stay_indexed() {
    let mut store = TodoStore::new();

    let mut project = ProjectModel::default();
    project.id = "p1".to_string();
    project.name = "Alpha".to_string();
    store.set_projects(vec![project.clone()]);
    assert_eq!(store.get_project("p1").unwrap().name, "Alpha");

    project.name = "Beta".to_string();
    store.update_project(Arc::new(project));
    assert_eq!(store.get_project("p1").unwrap().name, "Beta");
    assert_eq!(store.projects.len(), 1);

    store.remove_project("p1");
    assert!(store.get_project("p1").is_none());
    assert!(store.projects.is_empty());

    let mut temp = ProjectModel::default();
    temp.id = "temp_p".to_string();
    temp.name = "Temp".to_string();
    store.add_project(Arc::new(temp));
    let mut real = ProjectModel::default();
    real.id = "real_p".to_string();
    real.name = "Temp".to_string();
    store.replace_project_id("temp_p", Arc::new(real));
    assert!(store.get_project("temp_p").is_none());
    assert_eq!(store.get_project("real_p").unwrap().name, "Temp");

    let mut section = SectionModel::default();
    section.id = "s1".to_string();
    section.project_id = Some("p2".to_string());
    store.add_section(Arc::new(section));
    assert!(store.get_section("s1").is_some());
    assert_eq!(store.sections_for_project("p2").len(), 1);
    store.remove_section("s1");
    assert!(store.get_section("s1").is_none());

    let mut label = LabelModel::default();
    label.id = "l1".to_string();
    store.add_label(Arc::new(label));
    assert!(store.get_label("l1").is_some());
    store.remove_label("l1");
    assert!(store.get_label("l1").is_none());
}

#[test]
fn remove_label_strips_item_label_ids() {
    let mut store = TodoStore::new();
    let mut keep = LabelModel::default();
    keep.id = "keep".into();
    let mut gone = LabelModel::default();
    gone.id = "gone".into();
    store.set_labels(vec![keep, gone]);

    let mut item = create_test_item("1", false, false, None);
    item.labels = Some("keep;gone".into());
    store.add_item(Arc::new(item));

    store.remove_label("gone");
    assert!(store.get_label("gone").is_none());
    assert_eq!(store.get_item("1").unwrap().labels.as_deref(), Some("keep"));
}

#[test]
fn test_change_mask_list_vs_editor() {
    let mut items_only = ChangeMask::none();
    items_only.items_changed = true;
    assert!(items_only.affects_item_editor());
    assert!(!items_only.affects_project_list());
    assert!(!items_only.affects_label_list());
    assert!(!items_only.affects_section_list());

    let mut labels_only = ChangeMask::none();
    labels_only.labels_changed = true;
    assert!(labels_only.affects_label_list());
    assert!(labels_only.affects_item_editor());
    assert!(!labels_only.affects_project_list());

    let mut sections_only = ChangeMask::none();
    sections_only.sections_changed = true;
    assert!(sections_only.affects_item_filter_boards());
    assert!(sections_only.affects_project());
    assert!(!sections_only.affects_project_list());
}

#[test]
fn sidebar_nests_child_projects() {
    let mut store = TodoStore::new();
    let mut root = ProjectModel::default();
    root.id = "root".into();
    root.name = "根".into();
    let mut child = ProjectModel::default();
    child.id = "child".into();
    child.name = "子".into();
    child.parent_id = Some("root".into());
    let mut other = ProjectModel::default();
    other.id = "other".into();
    other.name = "其他".into();
    store.set_projects(vec![child, other, root]);
    let rows = store.projects_for_sidebar();
    let ids: Vec<(&str, bool)> = rows.iter().map(|(p, nested)| (p.id.as_str(), *nested)).collect();
    assert_eq!(ids, vec![("other", false), ("root", false), ("child", true)]);
}

fn project(id: &str, parent: Option<&str>, order: i32) -> ProjectModel {
    let mut model = ProjectModel::default();
    model.id = id.into();
    model.parent_id = parent.map(str::to_string);
    model.child_order = Some(order);
    model
}

#[test]
fn sidebar_sorts_by_child_order() {
    let mut store = TodoStore::new();
    store.set_projects(vec![
        project("root", None, 1),
        project("other", None, 0),
        project("c2", Some("root"), 1),
        project("c1", Some("root"), 0),
    ]);
    let rows = store.projects_for_sidebar();
    let ids: Vec<(&str, bool)> = rows.iter().map(|(p, nested)| (p.id.as_str(), *nested)).collect();
    assert_eq!(ids, vec![("other", false), ("root", false), ("c1", true), ("c2", true)]);
}

#[test]
fn sidebar_hides_archived_and_promotes_orphans() {
    let mut store = TodoStore::new();
    let mut root = project("root", None, 0);
    root.is_archived = true;
    store.set_projects(vec![root, project("child", Some("root"), 0), project("other", None, 1)]);
    let rows = store.projects_for_sidebar();
    let ids: Vec<(&str, bool)> = rows.iter().map(|(p, nested)| (p.id.as_str(), *nested)).collect();
    assert_eq!(ids, vec![("child", false), ("other", false)]);
}

#[test]
fn sidebar_hides_children_when_parent_is_collapsed() {
    let mut store = TodoStore::new();
    let mut root = project("root", None, 0);
    root.collapsed = true;
    store.set_projects(vec![root, project("c1", Some("root"), 0), project("other", None, 1)]);
    let rows = store.projects_for_sidebar();
    let ids: Vec<(&str, bool)> = rows.iter().map(|(p, nested)| (p.id.as_str(), *nested)).collect();
    assert_eq!(ids, vec![("root", false), ("other", false)]);
}

#[test]
fn drop_projects_inserts_before_target() {
    let projects = vec![
        Arc::new(project("a", None, 0)),
        Arc::new(project("b", None, 1)),
        Arc::new(project("c", None, 2)),
    ];
    let updated = reorder_drop_among_projects(&projects, "a", "c").expect("drop");
    assert_eq!(updated.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["b", "a", "c"]);
    assert_eq!(updated.iter().map(|p| p.child_order).collect::<Vec<_>>(), vec![
        Some(0),
        Some(1),
        Some(2)
    ]);
}

#[test]
fn drop_projects_rejects_different_parent() {
    let projects =
        vec![Arc::new(project("a", Some("p1"), 0)), Arc::new(project("b", Some("p2"), 0))];
    assert!(reorder_drop_among_projects(&projects, "a", "b").is_none());
}

#[test]
fn sidebar_favorites_sort_before_others() {
    let mut store = TodoStore::new();
    let mut fav = project("fav", None, 2);
    fav.is_favorite = true;
    store.set_projects(vec![project("late", None, 0), fav, project("mid", None, 1)]);
    let rows = store.projects_for_sidebar();
    let ids: Vec<&str> = rows.iter().map(|(p, _)| p.id.as_str()).collect();
    assert_eq!(ids, vec!["fav", "late", "mid"]);
}

#[test]
fn drop_projects_rejects_different_favorite() {
    let mut fav = project("fav", None, 0);
    fav.is_favorite = true;
    let projects = vec![Arc::new(fav), Arc::new(project("plain", None, 1))];
    assert!(reorder_drop_among_projects(&projects, "fav", "plain").is_none());
}

#[test]
fn labels_for_item_keeps_order_and_skips_missing() {
    let mut store = TodoStore::new();
    let mut red = LabelModel::default();
    red.id = "r".into();
    red.name = "红".into();
    let mut blue = LabelModel::default();
    blue.id = "b".into();
    blue.name = "蓝".into();
    store.set_labels(vec![red, blue]);
    let mut item = create_test_item("1", false, false, None);
    item.labels = Some("b;gone;r".into());
    let names: Vec<String> = store.labels_for_item(&item).iter().map(|l| l.name.clone()).collect();
    assert_eq!(names, vec!["蓝".to_string(), "红".to_string()]);
}

#[test]
fn labels_for_picker_favorites_sort_first() {
    let mut store = TodoStore::new();
    let mut zebra = LabelModel::default();
    zebra.id = "z".into();
    zebra.name = "斑马".into();
    let mut apple = LabelModel::default();
    apple.id = "a".into();
    apple.name = "苹果".into();
    apple.is_favorite = true;
    store.set_labels(vec![zebra, apple]);
    let names: Vec<String> = store.labels_for_picker().iter().map(|l| l.name.clone()).collect();
    assert_eq!(names, vec!["苹果".to_string(), "斑马".to_string()]);
}

#[test]
fn search_items_matches_label_project_and_priority() {
    let mut store = TodoStore::new();
    let mut label = LabelModel::default();
    label.id = "l1".into();
    label.name = "紧急".into();
    store.set_labels(vec![label]);
    let mut project = ProjectModel::default();
    project.id = "p1".into();
    project.name = "工作".into();
    store.set_projects(vec![project]);

    let mut by_title = create_test_item("1", false, false, None);
    by_title.content = "买菜".into();
    let mut by_label = create_test_item("2", false, false, None);
    by_label.content = "别的".into();
    by_label.labels = Some("l1".into());
    let mut by_project = create_test_item_with_project("3", false, false, None, "p1");
    by_project.content = "周报".into();
    let mut high = create_test_item("4", false, false, None);
    high.content = "高优".into();
    high.priority = Some(1);
    store.set_items(vec![by_title, by_label, by_project, high]);

    let titles =
        |q: &str| store.search_items(q).into_iter().map(|i| i.id.clone()).collect::<Vec<_>>();
    assert_eq!(titles("买"), vec!["1"]);
    assert_eq!(titles("紧急"), vec!["2"]);
    assert_eq!(titles("工作"), vec!["3"]);
    assert_eq!(titles("p1"), vec!["4"]);
}

#[test]
fn test_temp_id_mapping_roundtrip() {
    let mut store = TodoStore::new();
    let mut temp = create_test_item("temp_abc", false, false, None);
    temp.id = "temp_abc".to_string();
    store.add_item(Arc::new(temp));

    let mut real = create_test_item("real_abc", false, false, None);
    real.id = "real_abc".to_string();
    store.replace_item_id("temp_abc", Arc::new(real));

    assert_eq!(store.get_real_id("temp_abc").map(String::as_str), Some("real_abc"));
    assert_eq!(store.temp_id_for("real_abc").map(String::as_str), Some("temp_abc"));
    assert!(store.get_item("temp_abc").is_none());
    assert!(store.get_item("real_abc").is_some());
}

#[test]
fn children_index_tracks_parent_moves_and_removal() {
    let mut store = TodoStore::new();
    let mut child = create_test_item("child", false, false, None);
    child.parent_id = Some("parent".into());
    child.child_order = Some(1);
    let mut later = create_test_item("later", false, false, None);
    later.parent_id = Some("parent".into());
    later.child_order = Some(0);
    store.set_items(vec![child, later, create_test_item("parent", false, false, None)]);

    assert!(store.has_child_items("parent"));
    assert!(!store.has_child_items("child"));
    assert_eq!(
        store.child_items("parent").iter().map(|item| item.id.as_str()).collect::<Vec<_>>(),
        vec!["later", "child"]
    );

    let mut moved = (*store.get_item("child").unwrap()).clone();
    moved.parent_id = None;
    store.update_item(Arc::new(moved));
    assert!(store.has_child_items("parent"));
    assert_eq!(store.child_items("parent").len(), 1);

    store.remove_item("later");
    assert!(!store.has_child_items("parent"));
}

#[test]
fn item_position_survives_update_and_removal() {
    let mut store = TodoStore::new();
    store.set_items(vec![
        create_test_item("a", false, false, None),
        create_test_item("b", false, false, None),
        create_test_item("c", false, false, None),
    ]);
    let mut updated = (*store.get_item("b").unwrap()).clone();
    updated.content = "updated".into();
    store.update_item(Arc::new(updated));
    assert_eq!(store.get_item("b").unwrap().content, "updated");
    assert_eq!(store.all_items.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), vec![
        "a", "b", "c"
    ]);

    store.remove_item("a");
    let mut moved = (*store.get_item("c").unwrap()).clone();
    moved.content = "moved".into();
    store.update_item(Arc::new(moved));
    assert_eq!(store.all_items.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), vec![
        "b", "c"
    ]);
    assert_eq!(store.get_item("c").unwrap().content, "moved");
}

#[test]
fn derived_project_caches_follow_updates() {
    let mut store = TodoStore::new();
    let mut parent = ProjectModel::default();
    parent.id = "parent".into();
    parent.name = "父".into();
    let mut child = ProjectModel::default();
    child.id = "child".into();
    child.name = "子".into();
    child.parent_id = Some("parent".into());
    store.set_projects(vec![parent, child]);
    assert!(store.has_child_projects("parent"));
    assert!(!store.has_child_projects("child"));

    let open = create_test_item_with_project("open", false, false, None, "parent");
    let done = create_test_item_with_project("done", true, false, None, "parent");
    store.set_items(vec![open, done]);
    assert_eq!(store.unchecked_project_count("parent"), 1);

    let mut finished = (*store.get_item("open").unwrap()).clone();
    finished.checked = true;
    store.update_item(Arc::new(finished));
    assert_eq!(store.unchecked_project_count("parent"), 0);
}

#[test]
fn board_counts_match_filtered_lists() {
    let mut store = TodoStore::new();
    let mut pinned = create_test_item("pin", false, true, None);
    pinned.checked = false;
    let done = create_test_item("done", true, true, None);
    store.set_items(vec![pinned, done, create_test_item("open", false, false, None)]);
    assert_eq!(store.pinned_count(), store.pinned_items().len());
    assert_eq!(store.completed_count(), store.completed_items().len());
    assert_eq!(store.inbox_count(), store.inbox_items().len());
}

#[test]
fn labels_cache_refreshes_on_item_update_and_label_rename() {
    let mut store = TodoStore::new();
    let mut red = LabelModel::default();
    red.id = "r".into();
    red.name = "红".into();
    let mut blue = LabelModel::default();
    blue.id = "b".into();
    blue.name = "蓝".into();
    store.set_labels(vec![red, blue]);

    let mut item = create_test_item("cache-1", false, false, None);
    item.labels = Some("b".into());
    store.add_item(Arc::new(item));
    let names = |store: &TodoStore| -> Vec<String> {
        let item = store.get_item("cache-1").expect("item");
        store.labels_for_item(&item).iter().map(|l| l.name.clone()).collect()
    };
    assert_eq!(names(&store), vec!["蓝".to_string()]);

    let mut updated = (*store.get_item("cache-1").expect("item")).clone();
    updated.labels = Some("r".into());
    store.update_item(Arc::new(updated));
    assert_eq!(names(&store), vec!["红".to_string()]);

    let mut renamed = (*store.get_label("r").expect("label")).clone();
    renamed.name = "深红".into();
    store.update_label(Arc::new(renamed));
    assert_eq!(names(&store), vec!["深红".to_string()]);
}
