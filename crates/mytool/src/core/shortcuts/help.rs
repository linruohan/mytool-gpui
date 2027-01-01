use rust_i18n::t;

use super::*;

/// 按分类获取快捷键

pub fn get_shortcuts_by_category(category: ShortcutCategory) -> Vec<ShortcutConfig> {
    get_all_shortcuts().into_iter().filter(|s| s.category == category).collect()
}

/// 生成快捷键帮助文档
pub fn generate_shortcuts_help() -> String {
    let mut help = format!("# {}\n\n", t!("todo.shortcut.help_title"));

    for category in [
        ShortcutCategory::Task,
        ShortcutCategory::Navigation,
        ShortcutCategory::Search,
        ShortcutCategory::Selection,
        ShortcutCategory::Project,
        ShortcutCategory::View,
    ] {
        help.push_str(&format!("## {}\n\n", category.name()));

        for shortcut in get_shortcuts_by_category(category) {
            help.push_str(&format!(
                "- **{}**: {} ({})\n",
                shortcut.localized_description(),
                shortcut.key.replace("cmd", "Cmd/Ctrl"),
                shortcut.action
            ));
        }

        help.push('\n');
    }

    help
}
