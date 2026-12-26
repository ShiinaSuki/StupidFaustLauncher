//! Local, read-only index used by Ctrl+K. Opening a result never launches a
//! game, writes settings or downloads a package.
use super::*;

#[derive(Clone)]
enum Target {
    Page(Page),
    Setting(String),
    Item(Box<Item>, bool),
    Tool(&'static str),
    Achievement(String),
    Mail(Notice),
    Path,
    Quick,
    Notes,
    Single,
}

struct Entry {
    label: String,
    kind: &'static str,
    icon: &'static str,
    target: Target,
    terms: String,
}

pub(super) struct Finder {
    input: Entity<InputState>,
    index: Vec<Entry>,
    matches: Vec<usize>,
    selection: usize,
    scroll: ScrollHandle,
}

fn parts(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

fn rank(label: &str, terms: &str, query: &[String]) -> Option<usize> {
    if query.is_empty() {
        return Some(0);
    }
    if !query.iter().all(|q| terms.contains(q)) {
        return None;
    }
    let label = label.to_lowercase();
    Some(if query.len() == 1 && label == query[0] {
        0
    } else if label.starts_with(&query[0]) {
        1
    } else if query.iter().all(|q| label.contains(q)) {
        2
    } else {
        3
    })
}

impl Finder {
    pub fn new(w: &mut Window, c: &mut Context<Launcher>) -> Self {
        let input = c.new(|c| InputState::new(w, c).placeholder("快速搜索…"));
        c.subscribe_in(&input, w, |s, field, ev: &InputEvent, w, c| {
            if !matches!(s.dialog, Some(Dialog::Search)) || s.dismissing {
                return;
            }
            match ev {
                InputEvent::Change => {
                    s.finder.filter(&field.read(c).value());
                    c.notify()
                }
                InputEvent::PressEnter { .. } => s.choose_result(s.finder.selection, w, c),
                _ => {}
            }
        })
        .detach();
        Self {
            input,
            index: vec![],
            matches: vec![],
            selection: 0,
            scroll: ScrollHandle::new(),
        }
    }

    fn filter(&mut self, query: &str) {
        let query = parts(query);
        let mut matches = self
            .index
            .iter()
            .enumerate()
            .filter_map(|(i, e)| rank(&e.label, &e.terms, &query).map(|priority| (priority, i)))
            .collect::<Vec<_>>();
        matches.sort_unstable();
        self.matches = matches.into_iter().map(|(_, i)| i).collect();
        self.selection = 0;
        self.scroll.set_offset(point(px(0.), px(0.)));
    }

    pub fn composing(&self, c: &App) -> bool {
        self.input.read(c).is_composing()
    }

    pub fn step(&mut self, down: bool) {
        let count = self.matches.len();
        if count == 0 {
            return;
        }
        self.selection = if down {
            (self.selection + 1) % count
        } else {
            (self.selection + count - 1) % count
        };
        self.scroll.scroll_to_item(self.selection);
    }

    #[cfg(feature = "preview")]
    pub fn example(&mut self, value: &str, w: &mut Window, c: &mut Context<Launcher>) {
        self.filter(value);
        self.input
            .update(c, |f, c| f.replace_all(value.to_owned(), w, c));
    }
}

impl Launcher {
    fn search_index(&self) -> Vec<Entry> {
        let mut entries = Vec::new();
        let mut add = |label: &str, kind, icon, target, extra: &str| {
            entries.push(Entry {
                label: label.to_string(),
                kind,
                icon,
                target,
                terms: format!("{label} {kind} {extra}").to_lowercase(),
            })
        };
        for (page, extra) in Page::ALL.into_iter().zip([
            "home 游戏 启动游戏 汉化更新",
            "library 插件 addon mod",
            "download 社区",
            "tools",
            "links 零协会 维基 nexus GitHub",
            "skin 皮肤 主题",
            "achievement",
            "inbox 公告",
            "profile 玩家 等级 脑啡肽 体力 登录",
            "settings 配置",
            "about 贡献者",
        ]) {
            add(
                page.name(),
                "页面",
                page.symbol(),
                Target::Page(page),
                extra,
            );
        }
        add(
            "游戏路径",
            "设置",
            "folder",
            Target::Path,
            "game_path 安装目录 Steam",
        );
        add("快捷设置", "设置", "sliders", Target::Quick, "D3D11 视差");
        add("更新记录", "版本", "bookmark", Target::Notes, "版本 日志");
        for f in &self.snapshot.settings {
            if f.key != "game_path" {
                add(
                    &f.name,
                    "设置",
                    "gear",
                    Target::Setting(f.name.clone()),
                    &format!("{} {}", f.key, f.page),
                )
            }
        }
        for label in ["浅色模式", "背景视差", "减少动态效果"] {
            add(
                label,
                "设置",
                "sliders",
                Target::Setting(label.to_string()),
                "外观",
            )
        }
        for (id, name, symbol) in [
            ("translation", "自定义汉化", "book"),
            ("gradient", "渐变文本", "palette"),
            ("prescript", "今日指令", "file"),
            ("fonts", "字体修改", "brush"),
        ] {
            add(name, "实用工具", symbol, Target::Tool(id), id);
        }
        add(
            "单文件 Mod",
            "资源管理",
            "box",
            Target::Single,
            "bank carra2 rebank",
        );
        for item in self.snapshot.items.iter().chain(self.manual.iter()) {
            add(
                &item.name,
                if item.kind == "addon" {
                    "插件"
                } else {
                    "Mod"
                },
                "box",
                Target::Item(Box::new(item.clone()), false),
                &format!("{} {} {}", item.author, item.kind, item.key),
            );
        }
        for item in self.catalog.iter().flatten().flatten() {
            add(
                &item.name,
                "下载中心",
                "cloud",
                Target::Item(Box::new(item.clone()), true),
                &item.author,
            );
        }
        for row in self
            .achievements
            .iter()
            .flatten()
            .filter(|a| !a.hidden || a.completed)
        {
            add(
                &row.name,
                "成就",
                "award",
                Target::Achievement(row.name.clone()),
                "",
            );
        }
        for n in &self.notices {
            add(&n.title, "公告", "mail", Target::Mail(n.clone()), "");
        }
        entries
    }

    pub(super) fn quick_search(&mut self, w: &mut Window, c: &mut Context<Self>) {
        if matches!(self.dialog, Some(Dialog::Search)) && !self.dismissing {
            self.dismiss(w, c);
            return;
        }
        self.finder.index = self.search_index();
        self.finder.filter("");
        self.present(Dialog::Search, w, c);
        self.finder.input.update(c, |f, c| {
            f.set_value("", w, c);
            f.focus(w, c)
        });
    }

    pub(super) fn choose_result(&mut self, pos: usize, w: &mut Window, c: &mut Context<Self>) {
        let Some(&index) = self.finder.matches.get(pos) else {
            return;
        };
        let entry = &self.finder.index[index];
        let target = entry.target.clone();
        self.dismiss(w, c);
        match target {
            Target::Page(page) => self.navigate(page, w, c),
            Target::Quick => self.present(Dialog::Quick, w, c),
            Target::Notes => self.present(Dialog::Notes, w, c),
            Target::Path => self.present(Dialog::Path, w, c),
            Target::Item(item, cloud) => self.present(Dialog::Resource(*item, cloud), w, c),
            Target::Mail(n) => self.present(Dialog::Mail(n), w, c),
            Target::Tool(tool) => self.open_native_tool(tool, w, c),
            Target::Single => self.open_native_tool("files", w, c),
            Target::Setting(q) => self.find_on_page(Page::Settings, q, w, c),
            Target::Achievement(q) => self.find_on_page(Page::Achievements, q, w, c),
        }
    }

    fn find_on_page(&mut self, page: Page, q: String, w: &mut Window, c: &mut Context<Self>) {
        self.navigate(page, w, c);
        self.tab = 0;
        self.query = q.trim().to_lowercase();
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.search.update(c, |field, c| field.set_value(q, w, c));
    }

    pub(super) fn search_palette(&self, c: &Context<Self>) -> Div {
        let p = self.palette();
        let f = &self.finder;
        let t = self.overlay.sample(self.now);
        let mut matches = col()
            .id("quick-list")
            .overflow_y_scroll()
            .max_h(px(292.))
            .track_scroll(&f.scroll)
            .px(px(9.))
            .gap(px(2.));
        for (pos, &idx) in f.matches.iter().enumerate() {
            let item = &f.index[idx];
            let selected = pos == f.selection;
            matches = matches.child(
                self.control(
                    format!("result-{idx}"),
                    item.label.clone(),
                    if selected { p.tint } else { p.card },
                    p.hover,
                    c,
                )
                .gap(px(13.))
                .h(px(40.))
                .px(px(12.))
                .flex_none()
                .child(icon(
                    item.icon,
                    16.,
                    if selected { p.gold } else { p.muted },
                ))
                .child(
                    text(item.label.clone(), 14., p.text)
                        .min_w_0()
                        .flex_1()
                        .truncate(),
                )
                .child(text(item.kind, 12., p.faint))
                .child(icon(
                    if selected { "return" } else { "next" },
                    14.,
                    if selected { p.gold } else { p.faint },
                ))
                .on_click(c.listener(move |s, _, w, c| s.choose_result(pos, w, c))),
            );
        }
        if f.matches.is_empty() {
            matches = matches.child(self.empty("search", "无匹配项", ""))
        }
        absolute()
            .flex()
            .justify_center()
            .items_start()
            .pt(relative(0.12))
            .opacity(t)
            .child(
                absolute()
                    .id("dismiss-search")
                    .bg(rgba(0x050609a2))
                    .occlude()
                    .on_click(c.listener(|s, _, w, c| s.dismiss(w, c))),
            )
            .child(
                col()
                    .relative()
                    .top(px(9. * (1. - t)))
                    .w(px(570.))
                    .h_auto()
                    .max_h(px(391.))
                    .occlude()
                    .bg(rgb(p.card))
                    .rounded(px(16.))
                    .border_1()
                    .border_color(alpha(p.text, 37))
                    .shadow_lg()
                    .child(
                        row()
                            .px(px(19.))
                            .gap(px(13.))
                            .h(px(59.))
                            .flex_none()
                            .child(icon("search", 19., p.muted))
                            .child(
                                div().flex_1().min_w_0().child(
                                    gpui_component::input::Input::new(&f.input)
                                        .appearance(false)
                                        .bordered(false)
                                        .focus_bordered(false),
                                ),
                            )
                            .child(
                                self.control("cancel-find", "关闭", p.raised, p.hover, c)
                                    .px(px(7.))
                                    .py(px(3.))
                                    .child(text("Esc", 12., p.muted))
                                    .on_click(c.listener(|s, _, w, c| s.dismiss(w, c))),
                            ),
                    )
                    .child(line(p).mb(px(8.)))
                    .child(matches)
                    .pb(px(10.)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{parts, rank};
    #[test]
    fn find_combines_words_and_handles_case() {
        assert_eq!(rank("Mod", "mod 资源", &parts(" MOD ")), Some(0));
        assert!(rank("星空", "星空 mod 张三", &parts("张三   Mod")).is_some());
        assert!(rank("星空", "星空 mod 张三", &parts("李四 mod")).is_none());
    }
}
