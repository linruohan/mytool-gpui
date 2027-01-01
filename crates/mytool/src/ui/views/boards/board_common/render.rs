use super::*;

/// 渲染 Board 顶部标题栏（左侧 icon + 大标题 + 弱化副标题，右侧操作）
pub fn render_board_header(
    cx: &App,
    icon: IconName,
    title: impl IntoElement,
    description: impl Into<SharedString>,
    count: usize,
    actions: impl IntoElement,
) -> impl IntoElement {
    let description = description.into();
    h_flex()
        .id("header")
        .justify_between()
        .items_start()
        .px(px(16.))
        .pt(px(12.))
        .pb(px(6.))
        .child(
            h_flex()
                .gap(px(8.))
                .items_start()
                .child(
                    Icon::new(icon)
                        .with_size(px(18.))
                        .text_color(cx.theme().muted_foreground)
                        .mt(px(3.)),
                )
                .child(
                    v_flex()
                        .gap(px(2.))
                        .child(
                            h_flex()
                                .gap(px(8.))
                                .items_baseline()
                                .child(gpui::div().text_lg().font_semibold().child(title))
                                .when(count > 0, |this| {
                                    this.child(
                                        gpui::div()
                                            .px(px(6.))
                                            .rounded(cx.theme().radius)
                                            .bg(cx.theme().muted)
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(count.to_string()),
                                    )
                                }),
                        )
                        .when(!description.is_empty(), |this| {
                            this.child(
                                gpui::div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(description),
                            )
                        }),
                ),
        )
        .child(
            gpui::div()
                .flex()
                .items_center()
                .justify_end()
                .gap(VisualHierarchy::spacing(2.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(actions),
        )
}

/// 多选工具条：完成 / 置顶 / 删除
pub fn render_batch_bar<V: BoardView + Render>(view: Entity<V>, cx: &App) -> impl IntoElement {
    let count = cx.global::<ItemSelection>().len();
    h_flex().w_full().px(px(16.)).when(count > 0, move |this| {
        this.py(px(6.))
            .gap(px(8.))
            .items_center()
            .child(
                gpui::div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(t!("todo.batch.selected", count => count).to_string()),
            )
            .child(
                Button::new("batch-complete")
                    .small()
                    .ghost()
                    .icon(IconName::CheckSquare)
                    .tooltip(t!("todo.batch.complete").to_string())
                    .on_click({
                        let view = view.clone();
                        move |_, window, cx| {
                            let n = batch_complete_selected(cx);
                            if n > 0 {
                                window.push_notification(
                                    t!("todo.batch.completed_n", count => n).to_string(),
                                    cx,
                                );
                                view.update(cx, |this, cx| this.request_store_refresh(window, cx));
                            }
                        }
                    }),
            )
            .child(
                Button::new("batch-pin")
                    .small()
                    .ghost()
                    .icon(IconName::PinSymbolic)
                    .tooltip(t!("todo.batch.pin").to_string())
                    .on_click({
                        let view = view.clone();
                        move |_, window, cx| {
                            let n = batch_pin_selected(cx);
                            if n > 0 {
                                window.push_notification(
                                    t!("todo.batch.pinned_n", count => n).to_string(),
                                    cx,
                                );
                                view.update(cx, |this, cx| this.request_store_refresh(window, cx));
                            }
                        }
                    }),
            )
            .child(
                Button::new("batch-delete")
                    .small()
                    .ghost()
                    .icon(IconName::UserTrashSymbolic)
                    .tooltip(t!("todo.batch.delete").to_string())
                    .on_click({
                        let view = view.clone();
                        move |_, window, cx| {
                            let n = cx.global::<ItemSelection>().len();
                            if n == 0 {
                                return;
                            }
                            let view = view.clone();
                            window.open_dialog(cx, move |dialog, _, _| {
                                dialog
                                    .overlay(true)
                                    .overlay_closable(true)
                                    .child(
                                        Alert::warning(
                                            "batch-delete-alert",
                                            t!("todo.batch.delete_confirm", count => n).to_string(),
                                        )
                                        .title(t!("todo.confirm")),
                                    )
                                    .on_ok({
                                        let view = view.clone();
                                        move |_, window: &mut Window, cx| {
                                            let deleted = batch_delete_selected(cx);
                                            if deleted > 0 {
                                                window.push_notification(
                                                    t!("todo.batch.deleted_n", count => deleted)
                                                        .to_string(),
                                                    cx,
                                                );
                                                view.update(cx, |this, cx| {
                                                    this.request_store_refresh(window, cx)
                                                });
                                            }
                                            true
                                        }
                                    })
                                    .on_cancel(move |_, window: &mut Window, cx| {
                                        window.push_notification(
                                            t!("todo.item.delete_cancel").to_string(),
                                            cx,
                                        );
                                        true
                                    })
                            });
                        }
                    }),
            )
    })
}

/// 列表底部留白，避免最后几行被悬浮添加按钮挡住
pub const FAB_BOTTOM_PAD: gpui::Pixels = px(56.);

/// 右下角新建任务按钮（叠在内容之上，不挤占列表高度）
pub fn render_add_task_fab(
    id: impl Into<ElementId>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    gpui::div()
        .absolute()
        .bottom(px(16.))
        .right(px(16.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            Button::new(id)
                .icon(IconName::PlusLargeSymbolic)
                .primary()
                .large()
                .rounded(px(24.))
                .tooltip(t!("todo.item.new").to_string())
                .on_click(on_click),
        )
}
