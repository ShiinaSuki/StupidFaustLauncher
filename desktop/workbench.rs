//! Native controls for local files, fonts, gradient text and layer-based translation.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum Picker {
    Resource(&'static str),
    Font(&'static str),
}

impl Launcher {
    pub(super) fn pick(&self, mode: Picker, w: &Window, c: &Context<Self>) {
        let label = match mode {
            Picker::Resource("single") => "选择 .carra2、.bank 或 .rebank",
            Picker::Resource(_) => "选择 ZIP 或 7z 资源包",
            Picker::Font(_) => "选择 TTF 或 OTF 字体",
        };
        let paths = c.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(label.into()),
        });
        c.spawn_in(w, async move |view, c| {
            let Ok(answer) = paths.await else { return };
            let _ = view.update_in(c, |s, w, c| {
                let files = match answer {
                    Ok(Some(files)) => files,
                    Ok(None) => return,
                    Err(e) => {
                        s.fail(e.to_string(), c);
                        return;
                    }
                };
                let Some(file) = files.first() else { return };
                let base = file.file_name().unwrap_or_default().to_string_lossy();
                let (name, action, args) = match mode {
                    Picker::Resource("single") => (
                        "导入单文件",
                        "manual",
                        json!({"command":"import","path":file}),
                    ),
                    Picker::Resource(kind) => {
                        ("导入资源包", "import", json!({"kind":kind,"path":file}))
                    }
                    Picker::Font(kind) => ("替换字体", "font", json!({"kind":kind,"path":file})),
                };
                let detail = if matches!(mode, Picker::Resource("addon")) {
                    format!("{base}\n插件可在本机运行代码，请确认来源可信。")
                } else {
                    format!("{base}\n同名文件可能被覆盖。")
                };
                s.present(
                    Dialog::Confirm {
                        title: name.into(),
                        detail,
                        action,
                        args,
                    },
                    w,
                    c,
                );
            });
        })
        .detach();
    }

    pub(super) fn tool_dialog(&self, d: &Dialog, c: &Context<Self>) -> Div {
        let p = self.palette();
        let mut view = col().gap(px(13.));
        match d {
            Dialog::Fonts => {
                for (kind, label) in [("context", "正文字体"), ("title", "标题字体")] {
                    let size = self.fonts[kind].as_u64().unwrap_or(0);
                    view = view.child(
                        row()
                            .gap(px(11.))
                            .h(px(42.))
                            .child(icon("file", 17., p.muted))
                            .child(title(label, 14., p.text))
                            .child(gap())
                            .child(text(
                                if size == 0 {
                                    "默认".into()
                                } else {
                                    format!("{:.1} MB", size as f32 / 1048576.)
                                },
                                12.,
                                p.muted,
                            ))
                            .when(size > 0, |r| {
                                r.child(
                                    self.small(
                                        format!("clear-{kind}"),
                                        "删除自定义字体",
                                        "trash",
                                        p.card,
                                        c,
                                    )
                                    .on_click(c.listener(
                                        move |s, _, w, c| {
                                            s.present(
                                                Dialog::Confirm {
                                                    title: format!("删除{label}"),
                                                    detail: "移除当前自定义字体文件。".into(),
                                                    action: "font",
                                                    args: json!({"kind":kind,"remove":true}),
                                                },
                                                w,
                                                c,
                                            )
                                        },
                                    )),
                                )
                            })
                            .child(
                                self.button(format!("select-{kind}"), "选择", "folder", false, c)
                                    .on_click(c.listener(move |s, _, w, c| {
                                        s.pick(workbench::Picker::Font(kind), w, c)
                                    })),
                            ),
                    );
                }
            }
            Dialog::Prescript => {
                view = view
                    .child(
                        text(self.prescript.clone(), 18., p.text)
                            .line_height(px(32.))
                            .py(px(15.)),
                    )
                    .child(
                        row()
                            .gap(px(8.))
                            .child(
                                self.button("prescript-again", "换一条", "refresh", true, c)
                                    .on_click(c.listener(|s, _, _, c| {
                                        s.request("prescript", json!({}), "今日指令", c)
                                    })),
                            )
                            .child(
                                self.button("copy-prescript", "复制", "copy", false, c)
                                    .on_click(c.listener(|s, _, _, c| {
                                        c.write_to_clipboard(ClipboardItem::new_string(
                                            s.prescript.clone(),
                                        ));
                                        s.notify("已复制", false, c)
                                    })),
                            ),
                    );
            }
            Dialog::Gradient => {
                view = view
                    .child(self.field(&self.edit, "brush", c))
                    .child(
                        row().gap(px(10.)).children(
                            ["起始色", "结束色", "渐变系数"]
                                .into_iter()
                                .enumerate()
                                .map(|(i, label)| {
                                    col()
                                        .min_w_0()
                                        .flex_1()
                                        .gap(px(6.))
                                        .child(text(label, 12., p.muted))
                                        .child(self.field(&self.colors[i], "", c))
                                }),
                        ),
                    )
                    .child(
                        self.button("gen", "生成并复制", "copy", true, c)
                            .on_click(c.listener(|s, _, _, c| s.generate_gradient(c))),
                    );
            }
            Dialog::Translation => {
                view = view.child(self.translation_view(c));
            }
            Dialog::EditText { .. } | Dialog::NewLayer => {
                view = view.child(self.field(&self.edit, "", c));
            }
            _ => {}
        }
        view
    }

    pub(super) fn generate_gradient(&mut self, c: &mut Context<Self>) {
        let a: Vec<_> = self
            .colors
            .iter()
            .map(|f| f.read(c).value().to_string())
            .collect();
        let value = self.edit.read(c).value().to_string();
        self.request(
            "gradient",
            json!({"text":value,"start":a[0],"end":a[1],"rate":a[2]}),
            "渐变文本",
            c,
        )
    }

    pub(super) fn editor(&mut self, args: Value, c: &mut Context<Self>) {
        self.request("editor", args, "读取汉化文本", c)
    }

    fn translation_view(&self, c: &Context<Self>) -> Div {
        let p = self.palette();
        let model = &self.translation;
        let mut view = col().gap(px(11.));
        let doc = &model.file;
        let mut header = row().gap(px(9.));
        if !doc.is_empty() {
            header = header.child(
                self.small("back-files", "返回文件", "back", p.card, c)
                    .on_click(c.listener(|s, _, _, c| s.editor(json!({"command":"files"}), c))),
            );
        }
        header = header.child(div().flex_1().min_w_0().child(self.field(
            &self.filter,
            "search",
            c,
        )));
        if !doc.is_empty() {
            header = header.child(
                self.button("find-rows", "搜索", "", false, c)
                    .on_click(c.listener(|s, _, _, c| s.search_editor(c))),
            );
        }
        view = view.child(header);
        let mut layers = row().gap(px(5.));
        for layer in &model.layers {
            let marker = layer.marker.clone();
            let enabled = !layer.disabled;
            let name = if marker.is_empty() {
                "默认".into()
            } else {
                marker.clone()
            };
            layers = layers.child(
                self.control(
                    format!("activate-{marker}"),
                    name.clone(),
                    if layer.active { p.tint } else { p.raised },
                    p.hover,
                    c,
                )
                .flex_none()
                .px(px(10.))
                .gap(px(6.))
                .h(px(29.))
                .when(layer.active, |el| el.child(icon("check", 13., p.gold)))
                .child(
                    text(name, 12.5, if enabled { p.text } else { p.faint })
                        .max_w(px(131.))
                        .truncate(),
                )
                .on_click(c.listener(move |s, _, _, c| {
                    s.editor(json!({"command":"activate","marker":marker}), c)
                })),
            );
            let marker = layer.marker.clone();
            layers = layers.child(
                self.small(
                    format!("layer-status-{marker}"),
                    if enabled {
                        "停用图层"
                    } else {
                        "启用图层"
                    },
                    if enabled { "eye" } else { "minus" },
                    p.card,
                    c,
                )
                .on_click(c.listener(move |s, _, _, c| {
                    s.editor(
                        json!({"command":"toggle","marker":marker,"disabled":enabled}),
                        c,
                    )
                })),
            );
        }
        view = view.child(
            row()
                .child(
                    div()
                        .id("layers")
                        .flex_1()
                        .min_w_0()
                        .overflow_x_scroll()
                        .child(layers),
                )
                .child(
                    self.small("new-layer", "添加图层", "plus", p.card, c)
                        .on_click(c.listener(|s, _, w, c| s.present(Dialog::NewLayer, w, c))),
                ),
        );
        let mut list = col().gap(px(3.));
        if doc.is_empty() {
            let filter = self.filter.read(c).value().to_lowercase();
            let shown = model
                .files
                .iter()
                .filter(|file| file.to_lowercase().contains(filter.trim()))
                .take(120);
            let mut any = false;
            for file in shown {
                any = true;
                let file = file.clone();
                list = list.child(
                    self.control(format!("file-{file}"), file.clone(), p.card, p.hover, c)
                        .h(px(35.))
                        .px(px(8.))
                        .gap(px(9.))
                        .child(icon("file", 15., p.muted))
                        .child(text(file.clone(), 13., p.text).flex_1().truncate())
                        .child(icon("next", 14., p.faint))
                        .on_click(c.listener(move |s, _, w, c| {
                            s.filter.update(c, |f, c| f.set_value("", w, c));
                            s.editor(json!({"command":"open","file":file}), c)
                        })),
                );
            }
            if !any {
                list = list.child(
                    text(
                        if model.files.is_empty() {
                            "暂无汉化文件"
                        } else {
                            "无匹配项"
                        },
                        14.,
                        p.faint,
                    )
                    .py(px(21.)),
                )
            }
            view = view.child(text(format!("{} 个文件", model.files.len()), 12., p.muted));
        } else {
            let mut pager = row()
                .gap(px(5.))
                .child(text(doc.clone(), 13., p.muted).flex_1().truncate());
            let offset = model.offset;
            if offset > 0 {
                pager = pager.child(
                    self.small("prev-rows", "上一页", "back", p.card, c)
                        .on_click(c.listener(move |s, _, _, c| {
                            s.editor(
                                json!({"command":"page","offset":offset.saturating_sub(60)}),
                                c,
                            )
                        })),
                );
            }
            pager = pager.child(text(
                format!("{} / {}", offset / 60 + 1, model.total.div_ceil(60).max(1)),
                12.,
                p.muted,
            ));
            if offset + 60 < model.total {
                pager = pager.child(
                    self.small("next-rows", "下一页", "next", p.card, c)
                        .on_click(c.listener(move |s, _, _, c| {
                            s.editor(json!({"command":"page","offset":offset+60}), c)
                        })),
                );
            }
            view = view.child(pager);
            for e in &model.rows {
                if e.c == 1 {
                    list = list.child(title(e.t.clone(), 12., p.faint).mt(px(8.)).truncate());
                } else {
                    let edit = Dialog::EditText {
                        field: e.p.clone(),
                        value: e.v.clone(),
                        title: e.t.clone(),
                    };
                    list = list.child(
                        self.control(format!("row-{}", e.p), e.t.clone(), p.card, p.hover, c)
                            .gap(px(12.))
                            .h(px(35.))
                            .px(px(8.))
                            .child(text(e.t.clone(), 13., p.muted).w(px(136.)).truncate())
                            .child(
                                text(e.v.clone(), 13., if e.m == 1 { p.gold } else { p.text })
                                    .min_w_0()
                                    .flex_1()
                                    .truncate(),
                            )
                            .child(icon("brush", 14., p.muted))
                            .on_click(c.listener(move |s, _, w, c| s.present(edit.clone(), w, c))),
                    );
                }
            }
            if model.total == 0 {
                list = list.child(text("无匹配项", 13., p.muted))
            }
        }
        view.child(
            div()
                .id("translation-list")
                .h(px(211.))
                .overflow_y_scroll()
                .track_scroll(&self.edit_scroll)
                .child(list),
        )
    }

    pub(super) fn search_editor(&mut self, c: &mut Context<Self>) {
        if !self.translation.file.is_empty() {
            self.editor(
                json!({"command":"page","query":self.filter.read(c).value().to_string()}),
                c,
            );
        }
    }
}
