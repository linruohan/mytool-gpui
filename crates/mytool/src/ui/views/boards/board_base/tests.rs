use todos::entity::ItemModel;

use super::*;

fn item(id: &str, pinned: bool, checked: bool, section: Option<&str>) -> Arc<ItemModel> {
    let mut model = ItemModel::default();
    model.id = id.to_string();
    model.pinned = pinned;
    model.checked = checked;
    model.section_id = section.map(str::to_string);
    Arc::new(model)
}

#[test]
fn exclusive_pinned_stays_out_of_sections() {
    let items = vec![
        item("p", true, false, Some("s1")),
        item("s", false, false, Some("s1")),
        item("n", false, false, None),
    ];
    let grouped = group_items(&items, PinnedLayout::Exclusive, false);
    assert_eq!(grouped.pinned.len(), 1);
    assert_eq!(grouped.pinned[0].1.id, "p");
    assert_eq!(grouped.no_section.len(), 1);
    assert_eq!(grouped.sections.get("s1").map(|v| v.len()), Some(1));
    assert_eq!(grouped.sections.get("s1").unwrap()[0].1.id, "s");
}

#[test]
fn inclusive_pinned_also_appears_in_section() {
    let items = vec![item("p", true, false, Some("s1")), item("done", true, true, Some("s1"))];
    let grouped = group_items(&items, PinnedLayout::Inclusive, false);
    assert_eq!(grouped.pinned.len(), 1);
    assert_eq!(grouped.pinned[0].1.id, "p");
    let section = grouped.sections.get("s1").expect("section s1");
    assert_eq!(section.len(), 2);
}

#[test]
fn clamp_active_index_handles_empty_and_overflow() {
    let mut idx = Some(3);
    clamp_active_index(&mut idx, 0);
    assert_eq!(idx, None);

    idx = Some(5);
    clamp_active_index(&mut idx, 2);
    assert_eq!(idx, None);

    idx = None;
    clamp_active_index(&mut idx, 2);
    assert_eq!(idx, None);
}

#[test]
fn reorder_swaps_child_order_among_siblings() {
    let mut a = item("a", false, false, None);
    let mut b = item("b", false, false, None);
    Arc::make_mut(&mut a).child_order = Some(0);
    Arc::make_mut(&mut b).child_order = Some(1);
    let group = vec![(0, a), (1, b)];
    let updated = reorder_sibling_pairs(&group, 0, 1).expect("swap");
    assert_eq!(updated[0].id, "b");
    assert_eq!(updated[0].child_order, Some(0));
    assert_eq!(updated[1].id, "a");
    assert_eq!(updated[1].child_order, Some(1));
}

fn ordered(id: &str, order: i32) -> Arc<ItemModel> {
    let mut model = item(id, false, false, None);
    Arc::make_mut(&mut model).child_order = Some(order);
    model
}

#[test]
fn drop_inserts_before_target_when_dragging_down() {
    let items = vec![ordered("a", 0), ordered("b", 1), ordered("c", 2)];
    let updated = reorder_drop_among_siblings(&items, "a", "c").expect("drop");
    assert_eq!(updated.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), vec![
        "b", "a", "c"
    ]);
    assert_eq!(updated.iter().map(|item| item.child_order).collect::<Vec<_>>(), vec![
        Some(0),
        Some(1),
        Some(2)
    ]);
}

#[test]
fn drop_inserts_before_target_when_dragging_up() {
    let items = vec![ordered("a", 0), ordered("b", 1), ordered("c", 2)];
    let updated = reorder_drop_among_siblings(&items, "c", "a").expect("drop");
    assert_eq!(updated.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), vec![
        "c", "a", "b"
    ]);
}

#[test]
fn drop_rejects_different_parent() {
    let mut child = ordered("child", 0);
    Arc::make_mut(&mut child).parent_id = Some("p".into());
    let items = vec![ordered("root", 0), child];
    assert!(reorder_drop_among_siblings(&items, "child", "root").is_none());
}

#[test]
fn indent_nests_under_previous_sibling() {
    let items = vec![ordered("a", 0), ordered("b", 1), ordered("c", 2)];
    let updated = indent_item_among(&items, "b").expect("indent");
    let b = updated.iter().find(|item| item.id == "b").expect("b");
    assert_eq!(b.parent_id.as_deref(), Some("a"));
    assert_eq!(b.child_order, Some(0));
    let roots: Vec<_> = updated
        .iter()
        .filter(|item| item.parent_id.as_deref().is_none_or(|id| id.is_empty()))
        .map(|item| (item.id.as_str(), item.child_order))
        .collect();
    assert_eq!(roots, vec![("a", Some(0)), ("c", Some(1))]);
}

#[test]
fn indent_rejects_first_root_and_existing_subtask() {
    let items = vec![ordered("a", 0), ordered("b", 1)];
    assert!(indent_item_among(&items, "a").is_none());
    let nested = indent_item_among(&items, "b").expect("indent");
    assert!(indent_item_among(&nested, "b").is_none());
}

#[test]
fn indent_rejects_item_with_children() {
    let mut child = ordered("child", 0);
    Arc::make_mut(&mut child).parent_id = Some("a".into());
    let items = vec![ordered("a", 0), ordered("b", 1), child];
    assert!(indent_item_among(&items, "a").is_none());
}

#[test]
fn outdent_places_after_parent() {
    let mut child = ordered("b", 0);
    Arc::make_mut(&mut child).parent_id = Some("a".into());
    let items = vec![ordered("a", 0), child, ordered("c", 1)];
    let updated = outdent_item_among(&items, "b").expect("outdent");
    let b = updated.iter().find(|item| item.id == "b").expect("b");
    assert!(b.parent_id.as_deref().is_none_or(|id| id.is_empty()));
    let roots: Vec<_> = updated
        .iter()
        .filter(|item| item.parent_id.as_deref().is_none_or(|id| id.is_empty()))
        .map(|item| item.id.as_str())
        .collect();
    assert_eq!(roots, vec!["a", "b", "c"]);
    assert!(outdent_item_among(&items, "a").is_none());
}

fn section(id: &str, project: Option<&str>, order: i32) -> Arc<SectionModel> {
    let mut model = SectionModel::default();
    model.id = id.to_string();
    model.project_id = project.map(str::to_string);
    model.section_order = Some(order);
    Arc::new(model)
}

#[test]
fn drop_sections_inserts_before_target() {
    let sections =
        vec![section("a", Some("p"), 0), section("b", Some("p"), 1), section("c", Some("p"), 2)];
    let updated = reorder_drop_among_sections(&sections, "a", "c").expect("drop");
    assert_eq!(updated.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["b", "a", "c"]);
    assert_eq!(updated.iter().map(|s| s.section_order).collect::<Vec<_>>(), vec![
        Some(0),
        Some(1),
        Some(2)
    ]);
}

#[test]
fn drop_sections_rejects_different_project() {
    let sections = vec![section("a", Some("p1"), 0), section("b", Some("p2"), 0)];
    assert!(reorder_drop_among_sections(&sections, "a", "b").is_none());
}

#[test]
fn today_board_splits_overdue_and_due_today() {
    let mut overdue = item("overdue", false, false, None);
    let mut due_today = item("today", false, false, None);
    let today = todos::utils::today_local();
    let yesterday = today.checked_sub(jiff::Span::new().days(1)).unwrap_or(today);
    let mut overdue_due = todos::DueDate::default();
    overdue_due.date = todos::utils::format_date(yesterday);
    let mut today_due = todos::DueDate::default();
    today_due.date = todos::utils::format_date(today);
    Arc::make_mut(&mut overdue).set_due_date(Some(overdue_due));
    Arc::make_mut(&mut due_today).set_due_date(Some(today_due));

    let grouped = group_items(&[overdue, due_today], PinnedLayout::Exclusive, true);
    assert_eq!(grouped.past_due.len(), 1);
    assert_eq!(grouped.past_due[0].1.id, "overdue");
    assert_eq!(grouped.due_today.len(), 1);
    assert_eq!(grouped.due_today[0].1.id, "today");
}

#[test]
fn group_items_sorts_by_child_order() {
    let mut first = item("z", false, false, None);
    let mut second = item("a", false, false, None);
    Arc::make_mut(&mut first).child_order = Some(0);
    Arc::make_mut(&mut second).child_order = Some(1);
    let grouped = group_items(&[second, first], PinnedLayout::Exclusive, false);
    assert_eq!(grouped.no_section[0].1.id, "z");
    assert_eq!(grouped.no_section[1].1.id, "a");
}
