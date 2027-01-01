use super::*;

impl ProjectItemsPanel {
    pub fn show_item_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        is_edit: bool,
        section_id: Option<String>,
    ) {
        let item_info = self.item_info.clone();
        let mut ori_item = self.initialize_item_model(is_edit, window, cx);

        // If adding a new item with a section_id, set project_id and section_id
        if !is_edit {
            // 设置默认的 project_id
            ori_item.project_id = Some(self.project.id.clone());
            // 设置 section_id（如果有）
            if let Some(sid) = section_id {
                ori_item.section_id = Some(sid);
            }
        }

        item_info.update(cx, |state, cx| {
            state.set_item(Arc::new(ori_item.clone()), window, cx);
            cx.notify();
        });

        let title = if is_edit {
            t!("todo.item.edit").to_string()
        } else {
            t!("todo.item.new").to_string()
        };
        let button = if is_edit { t!("todo.save").to_string() } else { t!("todo.add").to_string() };
        let config = crate::ui::components::ItemDialogConfig::new(&title, &button, is_edit);

        let view = cx.entity().clone();
        crate::ui::components::show_item_dialog(
            window,
            cx,
            item_info.clone(),
            config,
            move |item, window, cx| {
                item_info.update(cx, |_item_info, cx| {
                    cx.emit(ItemInfoEvent::Updated());
                    cx.notify();
                });
                view.update(cx, |this, cx| {
                    let arc_item = Arc::new((*item).clone());
                    let event = if is_edit {
                        ProjectItemEvent::Modified(arc_item.clone())
                    } else {
                        ProjectItemEvent::Added(arc_item.clone())
                    };
                    cx.emit(event);
                    this.reload_project_items(window, cx);
                });
            },
        );
    }

    pub fn show_item_delete_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(active_index) = self.active_index {
            let item_some = self.get_selected_item(IndexPath::new(active_index), cx);
            if let Some(item) = item_some {
                let view = cx.entity().clone();
                crate::ui::components::show_item_delete_dialog(
                    window,
                    cx,
                    &t!("todo.item.delete_confirm"),
                    move |window, cx| {
                        view.update(cx, |this, cx| {
                            cx.emit(ProjectItemEvent::Deleted(item.clone()));
                            this.reload_project_items(window, cx);
                        });
                    },
                );
            };
        }
    }

    pub fn show_section_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        section_id: Option<String>,
        is_edit: bool,
    ) {
        let ori_section = if is_edit {
            section_id
                .as_deref()
                .and_then(|id| cx.global::<TodoStore>().get_section(id))
                .map(|s| s.as_ref().clone())
                .unwrap_or_default()
        } else {
            // 新建 section 时，绑定当前 project 的 project_id
            todos::entity::SectionModel {
                project_id: Some(self.project.id.clone()),
                ..Default::default()
            }
        };

        let name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t!("todo.section.name_placeholder").to_string())
        });
        if is_edit {
            name_input.update(cx, |is, cx| {
                is.set_value(ori_section.name.clone(), window, cx);
                cx.notify();
            })
        };

        let title = if is_edit {
            t!("todo.section.edit").to_string()
        } else {
            t!("todo.section.new").to_string()
        };
        let button = if is_edit { t!("todo.save").to_string() } else { t!("todo.add").to_string() };
        let config = crate::ui::components::SectionDialogConfig::new(&title, &button, is_edit)
            .with_overlay(false);

        let view = cx.entity().clone();
        crate::ui::components::show_section_dialog(
            window,
            cx,
            name_input,
            config,
            move |name, window, cx| {
                view.update(cx, |this, cx| {
                    let section =
                        Arc::new(todos::entity::SectionModel { name, ..ori_section.clone() });
                    if is_edit {
                        update_section(section, cx);
                    } else {
                        add_section(section, cx);
                    }
                    this.reload_project_items(window, cx);
                });
            },
        );
    }

    pub fn show_section_delete_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        section_id: String,
    ) {
        if let Some(section) = cx.global::<TodoStore>().get_section(&section_id) {
            let view = cx.entity().clone();
            crate::ui::components::show_section_delete_dialog(
                window,
                cx,
                &t!("todo.section.delete_confirm"),
                move |window, cx| {
                    view.update(cx, |this, cx| {
                        delete_section(section.clone(), cx);
                        this.reload_project_items(window, cx);
                    });
                },
            );
        };
    }

    pub fn duplicate_section(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        section_id: String,
    ) {
        if let Some(section) = cx.global::<TodoStore>().get_section(&section_id) {
            let mut new_section = section.as_ref().clone();
            new_section.id = uuid::Uuid::new_v4().to_string();
            new_section.name = t!("todo.section.copy_name", name => &new_section.name).to_string();
            add_section(Arc::new(new_section), cx);
            window.push_notification(t!("todo.section.copied").to_string(), cx);
            self.reload_project_items(window, cx);
        }
    }

    pub fn archive_section(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        section_id: String,
    ) {
        if let Some(section) = cx.global::<TodoStore>().get_section(&section_id) {
            let mut updated_section = section.as_ref().clone();
            updated_section.is_archived = true;
            update_section(Arc::new(updated_section), cx);
            window.push_notification(t!("todo.section.archived").to_string(), cx);
            self.reload_project_items(window, cx);
        }
    }

    /// 在当前项目下新建子项目
    pub fn show_child_project_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let parent_id = self.project.id.clone();
        let name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t!("todo.project.child_placeholder").to_string())
        });
        window.open_dialog(cx, move |modal, _, _| {
            modal
                .title(t!("todo.project.child_new").to_string())
                .overlay(true)
                .overlay_closable(true)
                .child(
                    v_form().child(
                        field()
                            .label(t!("todo.field.name").to_string())
                            .required(true)
                            .child(Input::new(&name_input)),
                    ),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().child(
                            Button::new("cancel").label(t!("todo.cancel").to_string()).outline(),
                        ))
                        .child(
                            DialogAction::new().child(
                                Button::new("add").primary().label(t!("todo.add").to_string()),
                            ),
                        ),
                )
                .on_ok({
                    let input = name_input.clone();
                    let parent_id = parent_id.clone();
                    move |_, _, cx| {
                        let name = input.read(cx).value().to_string();
                        if name.trim().is_empty() {
                            return false;
                        }
                        let project = Arc::new(ProjectModel {
                            name,
                            parent_id: Some(parent_id.clone()),
                            ..ProjectModel::default()
                        });
                        add_project(project, cx);
                        true
                    }
                })
        });
    }

    pub fn show_project_edit_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t!("todo.project.name_placeholder").to_string())
        });
        name_input.update(cx, |is, cx| {
            is.set_value(self.project.name.clone(), window, cx);
            cx.notify();
        });

        let color = self.color.clone();
        if let Some(project_color) = &self.project.color
            && let Ok(hsla_color) = gpui::Hsla::parse_hex(project_color)
        {
            color.update(cx, |cs, cx| {
                cs.set_value(hsla_color, window, cx);
                cx.notify();
            });
        }

        let now = todos::utils::today_local();
        let project_due = cx.new(|cx| {
            let mut picker = DatePickerState::new(window, cx).disabled_matcher(vec![0, 6]);
            if let Some(due) = &self.project.due_date {
                if let Some(date) = todos::utils::parse_date(due) {
                    picker.set_date(date, window, cx);
                }
            } else {
                picker.set_date(now, window, cx);
            }
            picker
        });

        let view = cx.entity().clone();
        let ori_project = self.project.as_ref().clone();
        let _ = cx.subscribe(&project_due, |this, _, ev, _| match ev {
            DatePickerEvent::Change(date) => {
                this.project_due = date.format("%Y-%m-%d").map(|s| s.to_string());
            },
        });

        window.open_dialog(cx, move |modal, _, _| {
            modal
                .title(t!("todo.project.edit").to_string())
                .overlay(false)
                .keyboard(true)
                .overlay_closable(true)
                .child(
                    v_form()
                        .child(
                            field()
                                .label(t!("todo.field.name").to_string())
                                .required(true)
                                .child(Input::new(&name_input)),
                        )
                        .child(
                            field()
                                .label(t!("todo.field.color").to_string())
                                .child(todo_color_picker(&color)),
                        )
                        .child(
                            field().label(t!("todo.field.due").to_string()).child(
                                DatePicker::new(&project_due)
                                    .placeholder(t!("todo.project.due_placeholder").to_string()),
                            ),
                        ),
                )
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().child(
                            Button::new("cancel").label(t!("todo.cancel").to_string()).outline(),
                        ))
                        .child(DialogAction::new().child(
                            Button::new("save").primary().label(t!("todo.save").to_string()),
                        )),
                )
                .on_ok({
                    let view = view.clone();
                    let ori_project = ori_project.clone();
                    let name_input = name_input.clone();
                    move |_, _window: &mut Window, cx| {
                        view.update(cx, |view, cx| {
                            let updated_project = Arc::new(ProjectModel {
                                name: name_input.read(cx).value().to_string(),
                                due_date: view.project_due.clone().or(ori_project.due_date.clone()),
                                color: Some(
                                    view.selected_color.map(|c| c.to_hex()).unwrap_or_default(),
                                ),
                                ..ori_project.clone()
                            });
                            update_project(updated_project, cx);
                            cx.notify();
                        });
                        true
                    }
                })
        });
    }

    /// 显示项目删除确认对话框
    pub fn show_project_delete_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let project = self.project.clone();
        let view = cx.entity().clone();
        crate::ui::components::show_delete_dialog(
            window,
            cx,
            &t!("todo.project.delete_confirm"),
            move |_window, cx| {
                view.update(cx, |_view, cx| {
                    delete_project(project.clone(), cx);
                    cx.notify();
                });
            },
        );
    }
}
