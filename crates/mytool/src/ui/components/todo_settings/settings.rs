use super::*;

pub(super) fn startup_boards() -> [(String, u8); 6] {
    [
        (t!("todo.board.inbox").to_string(), 0),
        (t!("todo.board.today").to_string(), 1),
        (t!("todo.board.scheduled").to_string(), 2),
        (t!("todo.board.labels").to_string(), 3),
        (t!("todo.board.pin").to_string(), 4),
        (t!("todo.board.completed").to_string(), 5),
    ]
}

pub fn show_todo_settings_dialog<T: Render>(window: &mut Window, cx: &mut Context<T>) {
    let reminders = cx.global::<TodoPrefs>().reminders_enabled;
    let confirm = cx.global::<TodoPrefs>().confirm_on_delete;
    let sound = cx.global::<TodoPrefs>().complete_sound;
    let startup = cx.global::<TodoPrefs>().startup_board;
    let boards = startup_boards();
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .title(t!("todo.settings.title").to_string())
            .overlay(true)
            .overlay_closable(true)
            .child(
                v_flex()
                    .gap_3()
                    .p_2()
                    .w(px(400.))
                    .child(
                        Switch::new("pref-reminders")
                            .label(t!("todo.settings.reminders").to_string())
                            .checked(reminders)
                            .on_click(|checked, _, cx| {
                                cx.update_global::<TodoPrefs, _>(|prefs, _| {
                                    prefs.reminders_enabled = *checked;
                                    prefs.save();
                                });
                                poke_reminder_watcher();
                            }),
                    )
                    .child(
                        Switch::new("pref-confirm-delete")
                            .label(t!("todo.settings.confirm_delete").to_string())
                            .checked(confirm)
                            .on_click(|checked, _, cx| {
                                cx.update_global::<TodoPrefs, _>(|prefs, _| {
                                    prefs.confirm_on_delete = *checked;
                                    prefs.save();
                                });
                            }),
                    )
                    .child(
                        Switch::new("pref-complete-sound")
                            .label(t!("todo.settings.complete_sound").to_string())
                            .checked(sound)
                            .on_click(|checked, _, cx| {
                                cx.update_global::<TodoPrefs, _>(|prefs, _| {
                                    prefs.complete_sound = *checked;
                                    prefs.save();
                                });
                            }),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(t!("todo.settings.ui_scale").to_string()),
                    )
                    .child({
                        let percent = (TodoPrefs::clamp_ui_scale(cx.global::<TodoPrefs>().ui_scale)
                            * 100.0)
                            .round() as i32;
                        h_flex()
                            .gap_1()
                            .child(
                                Button::new("pref-zoom-out")
                                    .small()
                                    .ghost()
                                    .label(t!("todo.settings.zoom_out").to_string())
                                    .on_click(|_, window, cx| {
                                        cx.update_global::<TodoPrefs, _>(|prefs, _| {
                                            prefs.apply_ui_scale_delta(-0.1);
                                        });
                                        let rem = cx.global::<TodoPrefs>().rem_px();
                                        let percent = (TodoPrefs::clamp_ui_scale(
                                            cx.global::<TodoPrefs>().ui_scale,
                                        ) * 100.0)
                                            .round()
                                            as i32;
                                        window.set_rem_size(px(rem));
                                        window.push_notification(
                                            t!(
                                                "todo.settings.ui_scale_set",
                                                percent => percent.to_string()
                                            )
                                            .to_string(),
                                            cx,
                                        );
                                    }),
                            )
                            .child(
                                Button::new("pref-zoom-reset")
                                    .small()
                                    .ghost()
                                    .label(format!(
                                        "{} {}%",
                                        t!("todo.settings.zoom_reset"),
                                        percent
                                    ))
                                    .on_click(|_, window, cx| {
                                        cx.update_global::<TodoPrefs, _>(|prefs, _| {
                                            prefs.ui_scale = 1.0;
                                            prefs.save();
                                        });
                                        window.set_rem_size(px(cx.global::<TodoPrefs>().rem_px()));
                                        window.push_notification(
                                            t!(
                                                "todo.settings.ui_scale_set",
                                                percent => "100"
                                            )
                                            .to_string(),
                                            cx,
                                        );
                                    }),
                            )
                            .child(
                                Button::new("pref-zoom-in")
                                    .small()
                                    .ghost()
                                    .label(t!("todo.settings.zoom_in").to_string())
                                    .on_click(|_, window, cx| {
                                        cx.update_global::<TodoPrefs, _>(|prefs, _| {
                                            prefs.apply_ui_scale_delta(0.1);
                                        });
                                        let rem = cx.global::<TodoPrefs>().rem_px();
                                        let percent = (TodoPrefs::clamp_ui_scale(
                                            cx.global::<TodoPrefs>().ui_scale,
                                        ) * 100.0)
                                            .round()
                                            as i32;
                                        window.set_rem_size(px(rem));
                                        window.push_notification(
                                            t!(
                                                "todo.settings.ui_scale_set",
                                                percent => percent.to_string()
                                            )
                                            .to_string(),
                                            cx,
                                        );
                                    }),
                            )
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(t!("todo.settings.startup").to_string()),
                    )
                    .child(h_flex().gap_1().flex_wrap().children(boards.iter().map(
                        |(name, ix)| {
                            let selected = startup == *ix;
                            let ix = *ix;
                            let name = name.clone();
                            Button::new(("startup-board", ix as usize))
                                .small()
                                .label(name.clone())
                                .when(selected, |this| this.primary())
                                .when(!selected, |this| this.ghost())
                                .on_click(move |_, window, cx| {
                                    cx.update_global::<TodoPrefs, _>(|prefs, _| {
                                        prefs.startup_board = ix;
                                        prefs.save();
                                    });
                                    window.push_notification(
                                        t!("todo.settings.startup_opened", name => name.as_str())
                                            .to_string(),
                                        cx,
                                    );
                                })
                        },
                    ))),
            )
    });
}
