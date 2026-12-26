use super::*;
use std::path::PathBuf;

impl Launcher {
    pub(super) fn list_header(&self, tabs: &'static [&'static str], c: &Context<Self>) -> Div {
        let p = self.palette();
        let mut header = row()
            .h(px(62.))
            .border_b_1()
            .border_color(rgb(p.line))
            .flex_none()
            .child(title(self.page.name(), 24., p.text).mr(px(if self.compact {
                17.
            } else {
                32.
            })));
        for (i, label) in tabs.iter().copied().enumerate() {
            let selected = self.tab == i;
            header = header.child(
                self.control(format!("list-tab-{i}"), label, p.bg, p.card, c)
                    .h_full()
                    .px(px(10.))
                    .rounded_none()
                    .border_b_2()
                    .border_color(if selected { rgb(p.gold) } else { rgba(0) })
                    .child(
                        text(label, 13.5, if selected { p.text } else { p.muted })
                            .whitespace_nowrap(),
                    )
                    .on_click(c.listener(move |s, _, w, c| {
                        if s.tab == i {
                            return;
                        }
                        s.tab = i;
                        s.change_content(w, c);
                        if s.page != Page::Achievements {
                            s.load_page(false, c)
                        }
                    })),
            );
        }
        header = header.child(gap());
        if matches!(self.page, Page::Library | Page::Discover) {
            let on = self.resource_filter().on();
            header = header.child(
                self.control("filter", "筛选", if on { p.tint } else { p.bg }, p.hover, c)
                    .size(px(33.))
                    .flex_none()
                    .justify_center()
                    .mr(px(7.))
                    .child(icon("filter", 17., if on { p.gold } else { p.muted }))
                    .tooltip(|w, c| gpui_component::tooltip::Tooltip::new("筛选").build(w, c))
                    .on_click(c.listener(|s, _, w, c| s.present(Dialog::Filter, w, c))),
            );
        }
        header = header.child(
            self.field(&self.search, "search", c)
                .h(px(33.))
                .w(px(if self.resources.narrow { 142. } else { 188. }))
                .mr(px(7.)),
        );
        if self.page == Page::Achievements {
            header = header
                .child(self.small("sync", "同步成就", "cloud", p.bg, c).on_click(
                    c.listener(|s, _, _, c| s.request("sync", json!({}), "同步成就", c)),
                ));
        }
        if self.page == Page::Library {
            header = header.child(
                self.small("import", "导入本地资源", "plus", p.bg, c)
                    .on_click(c.listener(|s, _, w, c| {
                        s.pick(workbench::Picker::Resource(s.category()), w, c)
                    })),
            );
            header = header.child(
                self.small("open-dir", "打开资源目录", "folder", p.bg, c)
                    .on_click(c.listener(|s, _, _, c| {
                        if s.tab == 2 {
                            s.request("manual", json!({"command":"open"}), "打开目录", c);
                            return;
                        }
                        s.request(
                            "open",
                            json!({"folder":if s.tab==0 {"addons"}else{"mods"}}),
                            "打开目录",
                            c,
                        )
                    })),
            );
        }
        header.child(
            self.small("refresh", "刷新", "refresh", p.bg, c)
                .on_click(c.listener(|s, _, _, c| s.load_page(true, c))),
        )
    }

    fn error_view(&self, c: &Context<Self>) -> Option<Div> {
        if let Some((page, message)) = &self.problem
            && *page == self.page
        {
            return Some(
                self.empty("cloud", "暂时无法加载", message).child(
                    self.button("retry", "重试", "refresh", false, c)
                        .mt(px(10.))
                        .on_click(c.listener(|s, _, _, c| s.load_page(true, c))),
                ),
            );
        }
        None
    }

    pub(super) fn library(&self, c: &Context<Self>) -> Div {
        if let Some(v) = self.error_view(c) {
            return v;
        }
        let cloud = self.page == Page::Discover;
        if self.resource_items().is_none() {
            return self.empty("cloud", "正在读取目录…", "");
        }
        let visible = self.matching_resources();
        if visible.is_empty() {
            if self.resource_filter().on() {
                return self.empty("filter", "没有匹配的资源", "").child(
                    self.button("reset-filter", "重置筛选", "refresh", false, c)
                        .on_click(c.listener(|s, _, _, c| s.reset_filter(c))),
                );
            }
            let label = if !self.query.is_empty() {
                "没有匹配的资源"
            } else if self.tab == 0 {
                "暂无插件"
            } else {
                "暂无 Mod"
            };
            let mut empty = self.empty("box", label, "");
            if self.tab == 2 && self.query.is_empty() {
                return empty.child(
                    self.button("import-single", "导入", "plus", false, c)
                        .on_click(c.listener(|s, _, w, c| {
                            s.pick(workbench::Picker::Resource("single"), w, c)
                        })),
                );
            }
            if !cloud && self.query.is_empty() {
                empty = empty.child(
                    self.button("go-download", "下载中心", "cloud", false, c)
                        .on_click(c.listener(|s, _, w, c| {
                            let tab = s.tab;
                            s.page = Page::Discover;
                            s.change_content(w, c);
                            s.tab = tab;
                            s.load_page(false, c)
                        })),
                );
            }
            return empty;
        }
        let mut list = col().pt(px(10.)).gap(px(4.));
        for (index, item) in visible
            .into_iter()
            .skip(self.resources.page * resources::PER_PAGE)
            .take(resources::PER_PAGE)
            .enumerate()
        {
            list = list.child(self.resource_row(item, index, cloud, c));
        }
        list
    }

    fn resource_row(&self, item: &Item, index: usize, cloud: bool, c: &Context<Self>) -> Div {
        let p = self.palette();
        let accent = if self.snapshot.options.light {
            0x1e68b6
        } else {
            0x68b4ff
        };
        let installed = cloud && self.installed(item);
        let id = format!("{}-{}", item.kind, item.key);
        let mut heading = row()
            .h(px(22.))
            .gap(px(8.))
            .min_w_0()
            .w_full()
            .child(title(item.name.clone(), 14.5, p.text).min_w_0().truncate());
        if item.is_new {
            heading = heading.child(self.new_badge(index))
        }
        if installed {
            heading = heading.child(chip("已安装", accent))
        }
        if !item.error.is_empty() {
            heading = heading.child(chip("清单异常", p.error))
        } else if !item.missing.is_empty() {
            heading = heading.child(chip("缺少依赖", p.error))
        }
        for tag in item
            .tags
            .iter()
            .filter(|tag| *tag != "新发布")
            .take(if self.resources.narrow { 1 } else { 2 })
        {
            heading = heading.child(chip(tag.clone(), p.gold).max_w(px(76.)).truncate());
        }
        if !item.version.is_empty() {
            let version = if item.kind == "single" {
                item.version.clone()
            } else {
                format!("v{}", item.version.trim_start_matches(['v', 'V']))
            };
            heading = heading.child(
                text(version, 11.5, p.faint)
                    .font_family("Segoe UI")
                    .whitespace_nowrap()
                    .max_w(px(112.))
                    .truncate(),
            );
        }
        let mut authors = row()
            .gap(px(5.))
            .min_w_0()
            .w_full()
            .h(px(20.))
            .overflow_hidden();
        if cloud {
            authors = authors.child(icon("cloud", 12., p.faint)).child(
                text(item.download_count.to_string(), 11.5, p.faint)
                    .font_family("Segoe UI")
                    .flex_none(),
            );
            if !item.author.is_empty() {
                authors = authors.child(text("·", 12., p.faint));
            }
        }
        if item.authors.is_empty() {
            authors = authors.child(
                text(
                    item.author.clone(),
                    12.5,
                    if cloud { accent } else { p.muted },
                )
                .truncate(),
            );
        } else {
            for (pos, author) in item.authors.iter().enumerate() {
                if pos > 0 {
                    authors = authors.child(text("·", 12., p.faint))
                }
                let url = author.url.clone();
                authors = authors.child(
                    text(
                        author.name.clone(),
                        12.5,
                        if url.is_empty() { p.muted } else { accent },
                    )
                    .truncate()
                    .min_w_0()
                    .id(format!("author-{id}-{pos}"))
                    .when(!url.is_empty(), |r| {
                        r.cursor_pointer()
                            .hover(|r| r.underline())
                            .on_click(move |_, _, c| {
                                c.stop_propagation();
                                c.open_url(&url);
                            })
                    }),
                );
            }
        }
        let summary = item
            .description
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let details = col()
            .min_w_0()
            .flex_1()
            .gap(px(1.))
            .child(heading)
            .when(!summary.is_empty(), |d| {
                d.child(
                    text(summary, 12.5, p.muted)
                        .w_full()
                        .truncate()
                        .line_height(px(20.)),
                )
            })
            .child(authors);
        let info = item.clone();
        let menu = item.clone();
        let mut entry = row()
            .w_full()
            .gap(px(6.))
            .h(px(if self.resources.narrow { 77. } else { 83. }))
            .flex_none()
            .pr(px(4.))
            .child(
                self.control(format!("details-{id}"), item.name.clone(), p.bg, p.card, c)
                    .h_full()
                    .px(px(11.))
                    .flex_1()
                    .min_w_0()
                    .gap(px(15.))
                    .child(self.resource_face(item, if self.resources.narrow { 44. } else { 52. }))
                    .child(details)
                    .on_click(c.listener(move |s, _, w, c| {
                        s.present(Dialog::Resource(info.clone(), cloud), w, c)
                    })),
            )
            .child(
                self.small(format!("more-{id}"), "详情", "more", p.bg, c)
                    .on_click(c.listener(move |s, _, w, c| {
                        s.present(Dialog::Resource(menu.clone(), cloud), w, c)
                    })),
            );
        let item = item.clone();
        if cloud {
            entry = entry.child(
                self.small(
                    format!("download-{id}"),
                    if installed { "已安装" } else { "下载" },
                    if installed { "check" } else { "cloud" },
                    p.bg,
                    c,
                )
                .when(installed, |el| {
                    el.opacity(0.58).tab_stop(false).cursor_default()
                })
                .on_click(c.listener(move |s, _, _, c| {
                    if !installed {
                        s.request(
                            "download",
                            json!({"kind":item.kind,"key":item.key}),
                            format!("正在下载 {}", item.name),
                            c,
                        )
                    }
                })),
            );
        } else if item.permanent || !item.error.is_empty() {
            entry = entry.child(center().w(px(43.)).child(icon("lock", 16., p.faint)))
        } else {
            entry = entry.child(self.switch(&id, item.enabled, &item.name, c).on_click(
                c.listener(move |s, _, _, c| {
                    if item.kind == "single" {
                        s.request(
                            "manual",
                            json!({"command":"toggle","key":item.key}),
                            "更新文件状态",
                            c,
                        )
                    } else {
                        s.request(
                            "toggle",
                            json!({"kind":item.kind,"key":item.key,"enabled":!item.enabled}),
                            "更新资源状态",
                            c,
                        )
                    }
                }),
            ));
        }
        entry
    }

    pub(super) fn achievements_view(&self, c: &Context<Self>) -> Div {
        if let Some(v) = self.error_view(c) {
            return v;
        }
        let p = self.palette();
        let Some(items) = &self.achievements else {
            return self.empty("award", "正在读取成就…", "");
        };
        let done = items.iter().filter(|i| i.completed).count();
        let mut list = col().gap(px(5.)).pt(px(18.)).child(
            row()
                .gap(px(15.))
                .mb(px(15.))
                .child(title(format!("{done} / {}", items.len()), 14., p.muted))
                .child(
                    div()
                        .h(px(4.))
                        .bg(rgb(p.raised))
                        .rounded_full()
                        .flex_1()
                        .child(
                            div()
                                .h_full()
                                .bg(rgb(p.gold))
                                .rounded_full()
                                .w(relative(done as f32 / items.len().max(1) as f32)),
                        ),
                ),
        );
        let mut count = 0;
        for item in items {
            if (self.tab == 1 && !item.completed) || (self.tab == 2 && item.completed) {
                continue;
            }
            let hidden = item.hidden && !item.completed;
            let label = if hidden { "隐藏成就" } else { &item.name };
            if !self.query.is_empty() && !label.to_lowercase().contains(&self.query) {
                continue;
            }
            count += 1;
            let path = PathBuf::from(&item.icon);
            let face = if !hidden && !item.icon.is_empty() {
                div()
                    .size(px(40.))
                    .rounded(px(9.))
                    .overflow_hidden()
                    .child(img(path).size_full())
            } else {
                glyph("award", p)
            };
            let details = if hidden {
                "隐藏成就".into()
            } else {
                item.description.clone()
            };
            list = list.child(
                self.control(
                    format!("achievement-{}", item.id),
                    label.to_owned(),
                    p.bg,
                    p.card,
                    c,
                )
                .gap(px(15.))
                .h(px(57.))
                .px(px(8.))
                .child(face)
                .child(title(label.to_owned(), 14., p.text).truncate())
                .child(gap())
                .child(text(
                    match item.rarity.as_str() {
                        "common" => "普通",
                        "uncommon" => "少见",
                        "rare" => "稀有",
                        "epic" => "史诗",
                        "legendary" => "传说",
                        _ => "",
                    },
                    12.5,
                    p.faint,
                ))
                .child(icon(
                    if item.completed { "check" } else { "lock" },
                    16.,
                    if item.completed { p.good } else { p.faint },
                ))
                .on_click(c.listener(move |s, _, _, c| s.notify(details.clone(), false, c))),
            );
        }
        if count == 0 {
            list = list.child(self.empty("award", "暂无成就", ""))
        }
        list
    }
}
