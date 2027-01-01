use super::*;

#[test]
fn test_get_all_shortcuts() {
    let shortcuts = get_all_shortcuts();
    assert!(!shortcuts.is_empty());
    assert!(shortcuts.len() > 30); // 至少有 30 个快捷键
}

#[test]
fn test_get_shortcuts_by_category() {
    let task_shortcuts = get_shortcuts_by_category(ShortcutCategory::Task);
    assert!(!task_shortcuts.is_empty());

    for shortcut in task_shortcuts {
        assert_eq!(shortcut.category, ShortcutCategory::Task);
    }
}

#[test]
fn test_generate_shortcuts_help() {
    let help = generate_shortcuts_help();
    assert!(help.starts_with('#') && help.contains("NewTask"));
    assert!(help.contains("## "));
}

#[test]
fn test_shortcuts_have_valid_fields_and_categories() {
    let shortcuts = get_all_shortcuts();
    for shortcut in &shortcuts {
        assert!(!shortcut.action.trim().is_empty());
        assert!(!shortcut.key.trim().is_empty());
        assert!(!shortcut.description.trim().is_empty());
    }
    for category in [
        ShortcutCategory::Task,
        ShortcutCategory::Navigation,
        ShortcutCategory::Search,
        ShortcutCategory::Selection,
        ShortcutCategory::Project,
        ShortcutCategory::View,
    ] {
        assert!(!get_shortcuts_by_category(category).is_empty(), "category {:?}", category);
    }
}

#[test]
fn test_shortcut_category_names_are_non_empty() {
    for category in [
        ShortcutCategory::Task,
        ShortcutCategory::Navigation,
        ShortcutCategory::Search,
        ShortcutCategory::Selection,
        ShortcutCategory::Project,
        ShortcutCategory::View,
    ] {
        assert!(!category.name().trim().is_empty(), "empty name for {:?}", category);
    }
}
