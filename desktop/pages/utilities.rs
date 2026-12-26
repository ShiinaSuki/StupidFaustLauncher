use super::*;

impl Launcher {
    pub(crate) fn open_native_tool(&mut self, key: &str, w: &mut Window, c: &mut Context<Self>) {
        match key {
            "translation" => {
                self.translation = Translation::default();
                self.filter.update(c, |f, c| f.set_value("", w, c));
                self.present(Dialog::Translation, w, c);
                self.editor(json!({"command":"files"}), c)
            }
            "fonts" => {
                self.present(Dialog::Fonts, w, c);
                self.request("font", json!({}), "读取字体", c)
            }
            "gradient" => self.present(Dialog::Gradient, w, c),
            "prescript" => {
                self.present(Dialog::Prescript, w, c);
                self.request("prescript", json!({}), "今日指令", c)
            }
            "files" => {
                self.navigate(Page::Library, w, c);
                self.tab = 2;
                self.load_page(true, c);
            }
            _ => {}
        }
    }

    pub(super) fn tools(&self, c: &Context<Self>) -> Div {
        let p = self.palette();
        let mut view = col().gap(px(3.));
        for (group, action, items) in [
            (
                "工具",
                "native",
                &[
                    ("translation", "自定义汉化", "book"),
                    ("fonts", "字体修改", "brush"),
                    ("gradient", "渐变文本", "palette"),
                    ("prescript", "今日指令", "file"),
                    ("files", "单文件 Mod", "box"),
                ][..],
            ),
            (
                "工作区",
                "open",
                &[
                    ("lang", "汉化目录", "language"),
                    ("config", "配置目录", "sliders"),
                    ("logs", "运行日志", "log"),
                ][..],
            ),
            (
                "独立工具",
                "tool",
                &[
                    ("yisang_workflow", "创意工坊", "tools"),
                    ("custom_translation", "汉化编辑器 · 高级", "book"),
                    ("legacy", "兼容界面", "external"),
                ][..],
            ),
        ] {
            view = view.child(self.heading(group).my(px(12.)));
            for &(key, name, symbol) in items {
                view = view.child(
                    self.control(key, name, p.bg, p.card, c)
                        .gap(px(14.))
                        .px(px(9.))
                        .h(px(46.))
                        .child(icon(symbol, 18., p.muted))
                        .child(text(name, 14., p.text))
                        .child(gap())
                        .child(icon(
                            if action == "native" {
                                "next"
                            } else {
                                "external"
                            },
                            15.,
                            p.faint,
                        ))
                        .on_click(c.listener(move |s, _, w, c| {
                            if action == "native" {
                                s.open_native_tool(key, w, c);
                                return;
                            }
                            let args = if action == "tool" {
                                json!({"name":key})
                            } else {
                                json!({"folder":key})
                            };
                            s.request(action, args, name, c);
                        })),
                );
            }
        }
        view
    }

    pub(super) fn about(&self, c: &Context<Self>) -> Div {
        let p = self.palette();
        let mut content = col()
            .gap(px(4.))
            .child(
                row()
                    .gap(px(15.))
                    .my(px(8.))
                    .child(icon("mark", 42., p.gold))
                    .child(title("FaustLauncher", 25., p.text))
                    .child(chip(CLIENT_VERSION, p.gold))
                    .child(gap())
                    .child(
                        self.small("original", "上游项目", "mark", p.bg, c)
                            .on_click(|_, _, c| {
                                c.open_url("https://github.com/f0lkskill/FaustLauncher")
                            }),
                    )
                    .child(
                        self.button("github", "GitHub", "external", false, c)
                            .on_click(|_, _, c| {
                                c.open_url("https://github.com/ShiinaSuki/StupidFaustLauncher")
                            }),
                    ),
            )
            .child(self.heading("贡献者").my(px(17.)));
        for credit in &self.snapshot.contributors {
            let url = credit.links.values().next().cloned();
            let desc = credit.description.clone();
            content = content.child(
                self.control(
                    format!("credit-{}", credit.name),
                    credit.name.clone(),
                    p.bg,
                    p.card,
                    c,
                )
                .h(px(53.))
                .px(px(8.))
                .gap(px(14.))
                .when(!credit.image.is_empty(), |r| {
                    r.child(
                        img(std::path::PathBuf::from(&credit.image))
                            .size(px(32.))
                            .object_fit(ObjectFit::Cover)
                            .rounded(px(8.)),
                    )
                })
                .when(credit.image.is_empty(), |r| {
                    r.child(center().size(px(32.)).child(icon("user", 16., p.muted)))
                })
                .child(
                    title(credit.name.clone(), 14., p.text)
                        .w(px(160.))
                        .truncate(),
                )
                .child(
                    text(credit.role.clone(), 13., p.muted)
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                )
                .when(url.is_some(), |el| el.child(icon("external", 14., p.faint)))
                .on_click(c.listener(move |s, _, _, c| {
                    if let Some(url) = url.as_ref() {
                        c.open_url(url)
                    } else {
                        s.notify(desc.clone(), false, c)
                    }
                })),
            );
        }
        content.child(line(p).mt(px(22.))).child(
            row()
                .mt(px(12.))
                .gap(px(10.))
                .child(text("© FaustLauncher", 12., p.faint))
                .child(gap())
                .child(text("CC BY-NC-SA 4.0", 12., p.muted)),
        )
    }
}
