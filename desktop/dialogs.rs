use super::*;

impl Launcher {
    pub(super) fn present(&mut self, dialog: Dialog, w: &mut Window, c: &mut Context<Self>) {
        self.dialog_error.clear();
        let initial = match &dialog {
            Dialog::NewLayer => Some((String::new(), "图层名称")),
            Dialog::Gradient => Some((String::new(), "输入文本")),
            Dialog::EditText { value, .. } => Some((value.clone(), "输入译文")),
            Dialog::Path => Some((self.snapshot.game.path.clone(), "选择或粘贴安装目录")),
            Dialog::Edit(field) if field.options.is_empty() => Some((
                field
                    .value
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| field.value.to_string()),
                "请输入新值",
            )),
            _ => None,
        };
        if matches!(dialog, Dialog::Account) {
            self.uid.update(c, |s, c| {
                s.set_value("", w, c);
                s.focus(w, c)
            });
        } else if let Some((value, placeholder)) = initial {
            self.edit.update(c, |s, c| {
                s.set_placeholder(placeholder, w, c);
                s.set_value(value, w, c);
                s.focus(w, c);
            });
        } else {
            w.focus(&self.modal_focus, c)
        }
        self.dialog = Some(dialog);
        self.dismissing = false;
        self.overlay.retarget(1., 210, self.reduced());
        c.notify()
    }

    pub(super) fn dismiss(&mut self, w: &mut Window, c: &mut Context<Self>) {
        if self.dialog.is_none() {
            return;
        }
        if matches!(
            self.dialog,
            Some(Dialog::EditText { .. } | Dialog::NewLayer)
        ) {
            self.present(Dialog::Translation, w, c);
            return;
        }
        if matches!(self.dialog, Some(Dialog::Account)) {
            self.uid.update(c, |input, c| input.set_value("", w, c));
        }
        self.dismissing = true;
        self.overlay.retarget(0., 160, self.reduced());
        w.focus(&self.focus, c);
        c.notify();
    }

    pub(super) fn submit_edit(&mut self, _w: &mut Window, c: &mut Context<Self>) {
        if self.dismissing || self.pending.is_some() {
            return;
        }
        let value = self.edit.read(c).value().to_string();
        match self.dialog.clone() {
            Some(Dialog::NewLayer) => {
                self.editor(json!({"command":"create","marker":value.trim()}), c)
            }
            Some(Dialog::EditText {
                field,
                value: previous,
                ..
            }) => self.editor(
                json!({"command":"save","file":self.translation.file,
                "field":field,"value":value,"previous":previous}),
                c,
            ),
            Some(Dialog::Gradient) => self.generate_gradient(c),
            Some(Dialog::Path) => self.save("game_path", json!(value.trim()), c),
            Some(Dialog::Edit(f)) => {
                let parsed = match f.kind.as_str() {
                    "integer" => value.trim().parse::<i64>().ok().map(Value::from),
                    "float" => value
                        .trim()
                        .parse::<f64>()
                        .ok()
                        .filter(|x| x.is_finite())
                        .map(Value::from),
                    "string" => Some(json!(value)),
                    _ => None,
                };
                if let Some(val) = parsed {
                    self.save(&f.key, val, c)
                } else {
                    self.fail("请检查输入的数值。".into(), c)
                }
            }
            _ => {}
        }
    }

    fn dialog_fields(&self, d: &Dialog, c: &Context<Self>) -> Div {
        let p = self.palette();
        let mut body = col().w_full().gap(px(15.));
        match d {
            Dialog::Search | Dialog::Filter => unreachable!(),
            Dialog::Notes => {
                body = body
                    .child(
                        text(self.snapshot.notes.trim().replace("## ", ""), 14., p.text)
                            .line_height(px(26.)),
                    )
                    .child(
                        row()
                            .gap(px(8.))
                            .child(
                                self.button("pull-notes", "刷新", "refresh", false, c)
                                    .on_click(c.listener(|s, _, _, c| {
                                        s.request("changelog", json!({}), "获取更新记录", c)
                                    })),
                            )
                            .child(
                                self.button("releases", "版本发布", "external", false, c)
                                    .on_click(|_, _, c| {
                                        c.open_url(
                                            "https://github.com/f0lkskill/FaustLauncher/releases",
                                        )
                                    }),
                            ),
                    );
            }
            Dialog::Quick => {
                for (key, label, symbol) in [
                    ("check_translate_update", "自动更新汉化", "language"),
                    ("enable_mods", "加载 Mod", "box"),
                    ("steam_force_d3d11", "强制 D3D11", "bolt"),
                ] {
                    if self.snapshot.field(key).is_none() {
                        continue;
                    }
                    let on = self.snapshot.enabled(key);
                    body = body.child(
                        row()
                            .h(px(33.))
                            .gap(px(12.))
                            .child(icon(symbol, 17., p.muted))
                            .child(text(label, 14., p.text))
                            .child(gap())
                            .child(self.switch(key, on, label, c).on_click(
                                c.listener(move |s, _, _, c| s.save(key, json!(!on), c)),
                            )),
                    );
                }
                body = body.child(line(p)).child(
                    row()
                        .gap(px(12.))
                        .child(icon("eye", 17., p.muted))
                        .child(text("背景视差", 14., p.text))
                        .child(gap())
                        .child(
                            self.switch("parallax", self.snapshot.options.parallax, "背景视差", c)
                                .on_click(c.listener(|s, _, _, c| {
                                    s.option("parallax", !s.snapshot.options.parallax, c)
                                })),
                        ),
                );
            }
            Dialog::Path => {
                body = body
                    .child(text("LimbusCompany.exe", 13., p.muted))
                    .child(self.field(&self.edit, "folder", c))
                    .child(
                        row()
                            .gap(px(9.))
                            .child(
                                self.button("browse", "选择目录", "folder", false, c)
                                    .on_click(c.listener(|s, _, w, c| s.choose_path(w, c))),
                            )
                            .child(
                                self.button("locate", "检测 Steam", "scan", false, c)
                                    .on_click(c.listener(|s, _, _, c| {
                                        s.request("locate", json!({}), "正在查找游戏", c)
                                    })),
                            ),
                    );
            }
            Dialog::Edit(f) => {
                if f.options.is_empty() {
                    body = body.child(self.field(&self.edit, "", c));
                    if matches!(f.kind.as_str(), "integer" | "float") {
                        body = body.child(text(
                            format!("可选范围  {} – {}    ·    步长  {}", f.min, f.max, f.step),
                            12.5,
                            p.faint,
                        ));
                    }
                } else {
                    for (i, option) in f.options.iter().enumerate() {
                        let selected = f.value.as_u64() == Some(i as u64);
                        let key = f.key.clone();
                        body = body.child(
                            self.control(
                                format!("option-{i}"),
                                option.clone(),
                                if selected { p.tint } else { p.raised },
                                p.hover,
                                c,
                            )
                            .px(px(14.))
                            .h(px(41.))
                            .w_full()
                            .child(text(
                                option.clone(),
                                13.5,
                                if selected { p.gold } else { p.text },
                            ))
                            .child(gap())
                            .when(selected, |d| d.child(icon("check", 17., p.gold)))
                            .on_click(c.listener(move |s, _, _, c| s.save(&key, json!(i), c))),
                        );
                    }
                }
            }
            Dialog::Account => {
                body = body
                    .child(self.field(&self.uid, "user", c))
                    .when(!self.snapshot.account.cloud, |d| {
                        d.child(text("未配置云端服务", 13., p.faint))
                    })
                    .child(
                        self.button("confirm-user", "登录", "arrow", true, c)
                            .on_click(c.listener(|s, _, _, c| s.submit_login(c))),
                    );
            }
            Dialog::Translation
            | Dialog::EditText { .. }
            | Dialog::NewLayer
            | Dialog::Fonts
            | Dialog::Prescript
            | Dialog::Gradient => {
                body = self.tool_dialog(d, c);
            }
            Dialog::Mail(n) => {
                body = body
                    .child(text(n.date.clone(), 12., p.muted))
                    .child(text(n.content.clone(), 14., p.text).line_height(px(25.)))
                    .child(
                        self.button("mail-back", "返回收件箱", "back", false, c)
                            .on_click(c.listener(|s, _, w, c| s.dismiss(w, c))),
                    );
            }
            Dialog::Resource(item, cloud) => {
                let i = item.clone();
                body = body
                    .child(
                        row()
                            .gap(px(9.))
                            .child(self.resource_face(item, 48.))
                            .child(chip(
                                if item.kind == "addon" {
                                    "插件"
                                } else {
                                    "Mod"
                                },
                                p.gold,
                            ))
                            .child(text(item.version.clone(), 13., p.muted))
                            .child(text(item.author.clone(), 13., p.muted).truncate()),
                    )
                    .child(text(item.description.clone(), 14., p.text).line_height(px(24.)))
                    .when(!item.error.is_empty(), |d| {
                        d.child(text(item.error.clone(), 13., p.error))
                    })
                    .when(!item.requires.is_empty(), |d| {
                        d.child(text(
                            format!("依赖    {}", item.requires.join("、")),
                            13.,
                            p.muted,
                        ))
                    })
                    .when(!item.missing.is_empty(), |d| {
                        d.child(text(
                            format!("缺少    {}", item.missing.join("、")),
                            13.,
                            p.error,
                        ))
                    });
                if *cloud {
                    body=body.child(text("只安装你信任的资源。插件可能在本机运行代码，安装时会同时处理所需依赖。",13.,p.muted))
                        .child(self.button("download-now","确认安装","cloud",true,c)
                        .on_click(c.listener(move|s,_,w,c|{
                            s.dismiss(w,c);
                            s.request("download",json!({"kind":i.kind,"key":i.key}),format!("正在下载 {}",i.name),c)
                        })));
                } else {
                    let mut controls = row().gap(px(8.));
                    if i.kind != "single" {
                        let item = i.clone();
                        controls = controls.child(
                            self.button("open-item", "打开目录", "folder", false, c)
                                .on_click(c.listener(move |s, _, _, c| {
                                    s.request(
                                    "open",
                                    json!({"folder":"resource","kind":item.kind,"key":item.key}),
                                    "打开目录",
                                    c,
                                )
                                })),
                        );
                    }
                    if i.kind == "addon" && i.enabled && !i.permanent && i.error.is_empty() {
                        let key = i.key.clone();
                        controls = controls.child(
                            self.button("run", "运行", "play", true, c)
                                .on_click(c.listener(move |s, _, w, c| {
                                    s.dismiss(w, c);
                                    s.request(
                                        "resource",
                                        json!({"kind":"addon","key":key,"operation":"run"}),
                                        "启动插件",
                                        c,
                                    )
                                })),
                        );
                    }
                    if i.kind == "mod" {
                        let key = i.key.clone();
                        controls = controls.child(
                            self.button("restore", "还原", "refresh", false, c)
                                .on_click(c.listener(move |s, _, w, c| {
                                    s.present(
                                    Dialog::Confirm {
                                        title: "还原游戏资源".into(),
                                        detail: "还原该 Mod 替换的资源，保留安装包。".into(),
                                        action: "resource",
                                        args: json!({"kind":"mod","key":key,"operation":"restore"}),
                                    },
                                    w,
                                    c,
                                )
                                })),
                        );
                    }
                    if !i.permanent && i.error.is_empty() {
                        controls = controls.child(gap()).child(
                            self.button("remove", "移除", "trash", false, c)
                                .on_click(c.listener(move |s, _, w, c| {
                                    let (action, args) = if i.kind == "single" {
                                        ("manual", json!({"command":"delete","key":i.key}))
                                    } else {
                                        (
                                            "resource",
                                            json!({"kind":i.kind,"key":i.key,"operation":"remove"}),
                                        )
                                    };
                                    s.present(
                                        Dialog::Confirm {
                                            title: format!("移除 {}", i.name),
                                            detail: "将删除本地资源文件。此操作无法撤销。".into(),
                                            action,
                                            args,
                                        },
                                        w,
                                        c,
                                    )
                                })),
                        );
                    }
                    body = body.child(controls);
                }
            }
            Dialog::Confirm {
                detail,
                action,
                args,
                ..
            } => {
                let (action, args) = (*action, args.clone());
                body = body.child(text(detail.clone(), 14., p.muted)).child(
                    self.button("confirm", "确认继续", "", true, c)
                        .on_click(c.listener(move |s, _, w, c| {
                            s.dismiss(w, c);
                            s.request(action, args.clone(), "正在处理", c)
                        })),
                );
            }
        }
        body
    }

    pub(super) fn modal(&self, d: &Dialog, c: &Context<Self>) -> Div {
        let p = self.palette();
        let t = self.overlay.sample(self.now);
        if matches!(d, Dialog::Search) {
            return self.search_palette(c);
        }
        if matches!(d, Dialog::Filter) {
            return self.filter_menu(c);
        }
        let name = match d {
            Dialog::Search | Dialog::Filter => unreachable!(),
            Dialog::Notes => "更新记录",
            Dialog::Quick => "快捷设置",
            Dialog::Path => "游戏路径",
            Dialog::Edit(f) => &f.name,
            Dialog::Account => "启动器账号",
            Dialog::Translation => "自定义汉化",
            Dialog::NewLayer => "新建图层",
            Dialog::EditText { title, .. } => title,
            Dialog::Fonts => "字体修改",
            Dialog::Prescript => "今日指令",
            Dialog::Gradient => "渐变文本",
            Dialog::Resource(i, _) => &i.name,
            Dialog::Mail(n) => &n.title,
            Dialog::Confirm { title, .. } => title,
        };
        let save = matches!(d, Dialog::Path | Dialog::EditText { .. } | Dialog::NewLayer)
            || matches!(d,Dialog::Edit(f) if f.options.is_empty());
        let mut footer = row().w_full().mt(px(18.)).gap(px(9.));
        if let Dialog::Edit(field) = d {
            let field = field.clone();
            footer = footer.child(
                self.button("default", "恢复默认", "refresh", false, c)
                    .on_click(
                        c.listener(move |s, _, _, c| s.save(&field.key, field.default.clone(), c)),
                    ),
            );
        }
        if save {
            footer = footer
                .child(gap())
                .child(
                    self.button("dismiss", "取消", "", false, c)
                        .on_click(c.listener(|s, _, w, c| s.dismiss(w, c))),
                )
                .child(
                    self.button("save", "保存", "", true, c)
                        .on_click(c.listener(|s, _, w, c| s.submit_edit(w, c))),
                );
        }
        absolute()
            .flex()
            .items_center()
            .justify_center()
            .opacity(t)
            .child(
                absolute()
                    .id("scrim")
                    .occlude()
                    .bg(rgba(0x0606089c))
                    .on_click(c.listener(|s, _, w, c| s.dismiss(w, c))),
            )
            .child(
                col()
                    .relative()
                    .top(px(11. * (1. - t)))
                    .occlude()
                    .w(px(
                        if matches!(d, Dialog::Translation | Dialog::EditText { .. }) {
                            672.
                        } else {
                            504.
                        },
                    ))
                    .max_h(relative(0.86))
                    .p(px(25.))
                    .bg(rgb(p.card))
                    .rounded(px(17.))
                    .border_1()
                    .border_color(rgb(p.line))
                    .shadow_lg()
                    .child(
                        row()
                            .mb(px(17.))
                            .flex_none()
                            .child(title(name.to_owned(), 19., p.text).flex_1().truncate())
                            .child(
                                self.small("dismiss-x", "关闭", "x", p.card, c)
                                    .on_click(c.listener(|s, _, w, c| s.dismiss(w, c))),
                            ),
                    )
                    .child(
                        div()
                            .id("dialog-scroll")
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(self.dialog_fields(d, c)),
                    )
                    .when(!self.dialog_error.is_empty(), |e| {
                        e.child(text(self.dialog_error.clone(), 13., p.error).mt(px(12.)))
                    })
                    .when(save || matches!(d, Dialog::Edit(_)), |e| e.child(footer)),
            )
    }
}
