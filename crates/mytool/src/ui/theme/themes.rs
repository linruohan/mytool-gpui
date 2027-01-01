use gpui::{Action, App, SharedString};
#[cfg(not(target_family = "wasm"))]
use gpui_component::ActiveTheme;
use gpui_component::{Theme, ThemeConfig, ThemeMode, ThemeRegistry, scroll::ScrollbarMode};
use serde::{Deserialize, Serialize};

use crate::AppState;
#[cfg(target_family = "wasm")]
use crate::embedded_themes;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct State {
    theme: SharedString,
    #[serde(alias = "scrollbar_show")]
    scrollbar_mode: Option<ScrollbarMode>,
    #[serde(default)]
    show_fps_monitor: Option<bool>,
    #[serde(default)]
    font_size: Option<f32>,
    #[serde(default)]
    radius: Option<f32>,
    #[serde(default)]
    list_active_highlight: Option<bool>,
}

fn state_file_path() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("MYTOOL_STATE_DIR") {
        return std::path::PathBuf::from(dir).join("state.json");
    }
    #[cfg(target_os = "windows")]
    if let Ok(appdata) = std::env::var("APPDATA") {
        return std::path::PathBuf::from(appdata).join("mytool").join("state.json");
    }
    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        return std::path::PathBuf::from(home).join(".config").join("mytool").join("state.json");
    }
    std::path::PathBuf::from("mytool-state.json")
}

fn apply_theme_config(theme_config: std::rc::Rc<ThemeConfig>, cx: &mut App) {
    let mode = theme_config.mode;
    Theme::global_mut(cx).apply_config(&theme_config);
    Theme::change(mode, None, cx);
}

impl Default for State {
    fn default() -> Self {
        Self {
            theme: "Default Light".into(),
            scrollbar_mode: None,
            show_fps_monitor: None,
            font_size: None,
            radius: None,
            list_active_highlight: None,
        }
    }
}

#[cfg(not(target_family = "wasm"))]
fn save_state(cx: &mut App) {
    let state = State {
        theme: cx.theme().theme_name().clone(),
        scrollbar_mode: Some(cx.theme().scrollbar_mode),
        show_fps_monitor: Some(AppState::global(cx).show_fps_monitor),
        font_size: Some(cx.theme().font_size.as_f32()),
        radius: Some(cx.theme().radius.as_f32()),
        list_active_highlight: Some(cx.theme().list.active_highlight),
    };

    if let Ok(json) = serde_json::to_string_pretty(&state) {
        let path = state_file_path();
        if let Some(parent) = path.parent()
            && let Err(err) = std::fs::create_dir_all(parent)
        {
            tracing::warn!("Failed to create state directory {:?}: {}", parent, err);
            return;
        }
        if let Err(err) = std::fs::write(&path, json) {
            tracing::warn!("Failed to write state file {:?}: {}", path, err);
        }
    }
}

pub fn persist_state(cx: &mut App) {
    #[cfg(not(target_family = "wasm"))]
    save_state(cx);
}

pub fn init(cx: &mut App) {
    #[cfg(target_family = "wasm")]
    {
        tracing::info!("Loading embedded themes for WASM...");
        let embedded = embedded_themes::embedded_themes();
        let registry = ThemeRegistry::global_mut(cx);

        for (name, content) in embedded {
            if let Err(e) = registry.load_themes_from_str(content) {
                tracing::error!("Failed to load embedded theme {}: {}", name, e);
            } else {
                tracing::info!("Loaded embedded theme: {}", name);
            }
        }
    }

    let state = if cfg!(not(target_family = "wasm")) {
        let json = std::fs::read_to_string(state_file_path()).unwrap_or_default();
        serde_json::from_str::<State>(&json).unwrap_or_default()
    } else {
        State::default()
    };

    #[cfg(not(target_family = "wasm"))]
    if let Err(err) =
        ThemeRegistry::watch_dir(std::path::PathBuf::from("./themes"), cx, move |cx| {
            if let Some(theme) = ThemeRegistry::global(cx).themes().get(&state.theme).cloned() {
                apply_theme_config(theme, cx);
            }
        })
    {
        tracing::error!("Failed to watch themes directory: {}", err);
    }

    if let Some(scrollbar_mode) = state.scrollbar_mode {
        Theme::set_scrollbar_mode(scrollbar_mode, cx);
    }
    if let Some(show_fps_monitor) = state.show_fps_monitor {
        AppState::global_mut(cx).show_fps_monitor = show_fps_monitor;
    }
    if let Some(font_size) = state.font_size {
        Theme::global_mut(cx).font_size = gpui::px(font_size);
    }
    if let Some(radius) = state.radius {
        let theme = Theme::global_mut(cx);
        theme.radius = gpui::px(radius);
        theme.radius_lg = if radius > 0.0 { gpui::px(radius + 2.0) } else { gpui::px(0.0) };
    }
    if let Some(list_active_highlight) = state.list_active_highlight {
        Theme::global_mut(cx).list.active_highlight = list_active_highlight;
    }
    cx.refresh_windows();

    // Both globals carry persisted settings, so either changing writes the file.
    #[cfg(not(target_family = "wasm"))]
    {
        cx.observe_global::<Theme>(save_state).detach();
        cx.observe_global::<AppState>(save_state).detach();
    }

    cx.on_action(|switch: &SwitchTheme, cx| {
        let theme_name = switch.0.clone();
        if let Some(theme_config) = ThemeRegistry::global(cx).themes().get(&theme_name).cloned() {
            apply_theme_config(theme_config, cx);
        }
        cx.refresh_windows();
    });
    cx.on_action(|switch: &SwitchThemeMode, cx| {
        let mode = switch.0;
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
}

#[derive(Action, Clone, PartialEq)]
#[action(namespace = themes, no_json)]
pub(crate) struct SwitchTheme(pub(crate) SharedString);

#[derive(Action, Clone, PartialEq)]
#[action(namespace = themes, no_json)]
pub(crate) struct SwitchThemeMode(pub(crate) ThemeMode);

// FIXME: 该测试需要直接依赖 gpui-base crate 才能访问 gpui_base::Theme
// 待项目添加 gpui-base 为直接依赖后，可取消此注释
// #[cfg(test)]
// mod tests {
//     use std::rc::Rc;
//
//     use gpui::TestAppContext;
//     use gpui_component::ThemeConfig;
//
//     use super::*;
//
//     #[gpui::test]
//     fn applying_custom_theme_updates_base_component_colors(cx: &mut TestAppContext) {
//         cx.update(gpui_component::init);
//         let config = Rc::new(
//             serde_json::from_value::<ThemeConfig>(serde_json::json!({
//                 "name": "Custom Dark",
//                 "mode": "dark",
//                 "colors": {
//                     "popover.background": "#102030",
//                     "popover.foreground": "#f0e0d0",
//                     "border": "#405060",
//                     "drag_border": "#708090",
//                     "ring": "#a0b0c0"
//                 }
//             }))
//             .unwrap(),
//         );
//
//         cx.update(|cx| apply_theme_config(config, cx));
//
//         cx.read(|cx| {
//             let theme = cx.theme();
//             let base = gpui_base::Theme::global(cx);
//             assert_eq!(base.tokens.colors.surface, theme.popover);
//             assert_eq!(base.tokens.colors.surface_foreground, theme.popover_foreground);
//             assert_eq!(base.resizable.handle, theme.border);
//             assert_eq!(base.resizable.active_handle, theme.drag_border);
//             assert_eq!(base.tokens.colors.ring, theme.ring);
//         });
//     }
// }
