//! Existing Faust navigation, backed by typed application models.
use super::*;
use std::path::PathBuf;

impl Launcher {
    pub(super) fn shortcuts(&self, c: &Context<Self>) -> Div {
        let p = self.palette();
        let mut view = col().gap(px(8.));
        for group in [
            [
                ("game", "游戏目录", "folder"),
                ("zero", "零协会", "language"),
            ],
            [("wiki", "维基", "book"), ("nexus", "N 网", "box")],
            [
                ("github", "GitHub", "external"),
                ("bubble", "气泡文本", "file"),
            ],
        ] {
            let mut r = row().gap(px(9.));
            for (key, label, symbol) in group {
                r = r.child(
                    self.control(format!("shortcut-{key}"), label, p.card, p.hover, c)
                        .flex_1()
                        .h(px(75.))
                        .px(px(19.))
                        .gap(px(13.))
                        .rounded(px(12.))
                        .child(glyph(symbol, p))
                        .child(title(label, 14., p.text))
                        .child(gap())
                        .child(icon("external", 14., p.faint))
                        .on_click(c.listener(move |s, _, w, c| match key {
                            "game" if !s.snapshot.game.ready => s.present(Dialog::Path, w, c),
                            "game" => s.request("open", json!({"folder":"game"}), label, c),
                            _ => s.request("shortcut", json!({"name":key}), label, c),
                        })),
                );
            }
            view = view.child(r);
        }
        view
    }

    pub(super) fn skins(&self, c: &Context<Self>) -> Div {
        let p = self.palette();
        let mut content = col().gap(px(14.));
        for pair in self.snapshot.skins.chunks(2) {
            let mut r = row().gap(px(14.));
            for skin in pair {
                let id = skin.id.clone();
                let active = self.snapshot.skin == id;
                let available = skin.available;
                let color =
                    u32::from_str_radix(skin.color.trim_start_matches('#'), 16).unwrap_or(p.gold);
                let art = if !skin.image.is_empty() {
                    ImageSource::from(PathBuf::from(&skin.image))
                } else {
                    ImageSource::from(ART)
                };
                r = r.child(
                    self.control(format!("skin-{id}"), skin.name.clone(), p.card, p.hover, c)
                        .w(relative(0.49))
                        .min_w_0()
                        .flex_col()
                        .rounded(px(13.))
                        .overflow_hidden()
                        .border_1()
                        .border_color(rgb(if active { p.gold } else { p.line }))
                        .child(
                            div()
                                .relative()
                                .w_full()
                                .h(px(126.))
                                .overflow_hidden()
                                .child(img(art).w_full().h_full().object_fit(ObjectFit::Cover))
                                .when(!id.is_empty() && skin.image.is_empty(), |el| {
                                    el.child(absolute().bg(shade(color, 18, 165, 115.)))
                                }),
                        )
                        .child(
                            row()
                                .w_full()
                                .h(px(52.))
                                .gap(px(10.))
                                .px(px(17.))
                                .child(dot(color))
                                .child(title(skin.name.clone(), 14., p.text))
                                .child(gap())
                                .when(active, |el| el.child(icon("check", 17., p.gold)))
                                .when(!available, |el| el.child(icon("lock", 15., p.faint))),
                        )
                        .on_click(c.listener(move |s, _, _, c| {
                            if !available {
                                s.notify("皮肤尚未解锁", true, c)
                            } else if !active {
                                s.request("skin", json!({"id":id}), "切换皮肤", c)
                            }
                        })),
                );
            }
            content = content.child(r);
        }
        content
    }

    pub(super) fn inbox(&self, c: &Context<Self>) -> Div {
        let p = self.palette();
        if self.notices.is_empty() {
            let status = self
                .problem
                .as_ref()
                .filter(|(page, _)| *page == Page::Inbox)
                .map_or("", |(_, msg)| msg.as_str());
            return self
                .empty(
                    "mail",
                    if self.pending.is_some() {
                        "正在读取…"
                    } else {
                        "暂无公告"
                    },
                    status,
                )
                .child(
                    self.button("reload-mail", "刷新", "refresh", false, c)
                        .on_click(c.listener(|s, _, _, c| s.load_page(true, c))),
                );
        }
        let mut list = col().gap(px(4.));
        for n in &self.notices {
            let note = n.clone();
            list = list.child(
                self.control(
                    format!("message-{}", n.id),
                    n.title.clone(),
                    p.bg,
                    p.card,
                    c,
                )
                .h(px(56.))
                .gap(px(14.))
                .px(px(12.))
                .child(dot(if n.read { p.faint } else { p.gold }))
                .child(
                    text(n.title.clone(), 14., p.text)
                        .min_w_0()
                        .flex_1()
                        .truncate(),
                )
                .child(text(n.date.clone(), 12., p.muted))
                .child(icon("next", 14., p.faint))
                .on_click(c.listener(move |s, _, w, c| {
                    s.present(Dialog::Mail(note.clone()), w, c);
                    if !note.read {
                        s.request("notices", json!({"read":note.id}), "已读", c)
                    }
                })),
            );
        }
        list
    }

    pub(super) fn account(&self, c: &Context<Self>) -> Div {
        let p = self.palette();
        let user = &self.snapshot.account;
        col()
            .gap(px(15.))
            .child(
                row()
                    .gap(px(16.))
                    .py(px(14.))
                    .child(self.avatar(62.))
                    .child(
                        self.small("player-refresh", "刷新资料", "refresh", p.bg, c)
                            .on_click(c.listener(|s, _, _, c| s.load_page(true, c))),
                    )
                    .child(
                        title(
                            if user.logged_in {
                                user.name.clone()
                            } else {
                                "本地用户".into()
                            },
                            21.,
                            p.text,
                        )
                        .flex_1()
                        .truncate(),
                    )
                    .child(
                        self.button(
                            "log-in",
                            if user.logged_in {
                                "切换账号"
                            } else {
                                "登录"
                            },
                            "user",
                            true,
                            c,
                        )
                        .on_click(c.listener(|s, _, w, c| {
                            s.present(Dialog::Account, w, c);
                        })),
                    ),
            )
            .child(line(p))
            .child(
                row()
                    .h(px(39.))
                    .child(text("游戏等级", 14., p.muted))
                    .child(gap())
                    .child(title(
                        self.snapshot
                            .player
                            .level
                            .map_or("—".into(), |n| format!("Lv. {n}")),
                        14.,
                        p.text,
                    )),
            )
            .child(
                row()
                    .h(px(39.))
                    .child(text("脑啡肽", 14., p.muted))
                    .child(gap())
                    .child(title(
                        self.snapshot
                            .player
                            .energy(chrono::Utc::now())
                            .map_or("—".into(), |(a, b)| format!("{a} / {b}")),
                        14.,
                        p.text,
                    )),
            )
            .child(
                row()
                    .h(px(39.))
                    .child(text("游戏内昵称", 14., p.muted))
                    .child(gap())
                    .child(
                        title(user.name.clone(), 14., p.text)
                            .max_w(px(240.))
                            .truncate(),
                    )
                    .child(
                        self.small("nickname", "编辑昵称", "brush", p.bg, c)
                            .on_click(c.listener(|s, _, w, c| s.edit_field("user_name", w, c))),
                    ),
            )
            .child(
                row()
                    .h(px(39.))
                    .child(text("累计启动", 14., p.muted))
                    .child(gap())
                    .child(title(format!("{} 次", user.launches), 14., p.text)),
            )
            .child(
                self.control("user-awards", "成就", p.bg, p.card, c)
                    .h(px(39.))
                    .child(text("成就", 14., p.muted))
                    .child(gap())
                    .child(icon("next", 16., p.muted))
                    .on_click(c.listener(|s, _, w, c| s.navigate(Page::Achievements, w, c))),
            )
    }
}
