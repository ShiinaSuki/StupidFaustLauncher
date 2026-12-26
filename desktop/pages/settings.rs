use super::*;

const GROUPS: [(&str, &str); 5] = [
    ("通用", "sliders"),
    ("启动", "play"),
    ("美化", "brush"),
    ("云端", "cloud"),
    ("外观", "palette"),
];

impl Launcher {
    pub(crate) fn edit_field(&mut self, key: &str, w: &mut Window, c: &mut Context<Self>) {
        if key == "game_path" {
            self.present(Dialog::Path, w, c);
        } else if let Some(field) = self.snapshot.field(key) {
            self.present(Dialog::Edit(field.clone()), w, c)
        }
    }

    fn field_row(&self, f: &Field, c: &Context<Self>) -> Div {
        let p = self.palette();
        let key = f.key.clone();
        let on = f.value.as_bool().unwrap_or(false);
        let name = f
            .name
            .trim_start_matches("启用")
            .replace("Mod功能", " Mod")
            .replace("汉化包平台方", "汉化源");
        let mut r = row()
            .h(px(56.))
            .w_full()
            .gap(px(14.))
            .rounded(px(8.))
            .hover(move |s| s.bg(rgb(mix(p.bg, p.card, 0.55))))
            .child(
                text(name.clone(), 14., p.text)
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            );
        if f.kind == "boolean" {
            r = r.child(
                self.switch(&key, on, &name, c)
                    .aria_description(f.description.clone())
                    .on_click(c.listener(move |s, _, _, c| s.save(&key, json!(!on), c))),
            );
        } else if f.kind == "range2" {
            let values = f
                .value
                .as_array()
                .filter(|v| v.len() == 2)
                .map(|v| {
                    [
                        v[0].as_i64().unwrap_or(f.min as i64),
                        v[1].as_i64().unwrap_or(f.max as i64),
                    ]
                })
                .unwrap_or([f.min as i64, f.max as i64]);
            let mut controls = row().flex_none().gap(px(5.));
            for i in 0..2 {
                if i == 1 {
                    controls = controls.child(text("–", 13., p.faint))
                }
                let mut stepper = row().h(px(34.)).bg(rgb(p.raised)).rounded(px(7.));
                for sign in [-1, 1] {
                    let mut next = values;
                    next[i] += sign;
                    let enabled =
                        next[0] >= f.min as i64 && next[1] <= f.max as i64 && next[0] <= next[1];
                    let field = key.clone();
                    let label = match (i, sign) {
                        (0, -1) => "减小最短时间",
                        (0, _) => "增大最短时间",
                        (_, -1) => "减小最长时间",
                        _ => "增大最长时间",
                    };
                    stepper = stepper.child(
                        self.small(
                            format!("{field}-{i}-{sign}"),
                            label,
                            if sign < 0 { "minus" } else { "plus" },
                            p.raised,
                            c,
                        )
                        .w(px(27.))
                        .when(!enabled, |el| el.opacity(0.3).tab_stop(false))
                        .on_click(c.listener(move |s, _, _, c| {
                            if enabled {
                                s.save(&field, json!(next), c)
                            }
                        })),
                    );
                    if sign < 0 {
                        stepper = stepper.child(center().w(px(33.)).child(title(
                            values[i].to_string(),
                            13.,
                            p.text,
                        )))
                    }
                }
                controls = controls.child(stepper);
            }
            r = r.child(controls.child(text("秒", 12., p.muted)))
        } else if matches!(f.kind.as_str(), "integer" | "float") {
            let mut ctrl = row()
                .gap(px(3.))
                .h(px(35.))
                .rounded(px(7.))
                .bg(rgb(p.raised));
            let x = f.value.as_f64().unwrap_or(f.min);
            for sign in [-1., 1.] {
                let val = (x + sign * f.step).clamp(f.min, f.max);
                let new = if f.kind == "integer" {
                    json!(val.round() as i64)
                } else {
                    json!((val * 10000.).round() / 10000.)
                };
                let id = key.clone();
                ctrl = ctrl.child(
                    self.small(
                        format!("{}-{sign}", key),
                        if sign < 0. { "减小" } else { "增大" },
                        if sign < 0. { "minus" } else { "plus" },
                        p.raised,
                        c,
                    )
                    .when(val == x, |b| b.opacity(0.35))
                    .on_click(c.listener(move |s, _, _, c| {
                        if val != x {
                            s.save(&id, new.clone(), c)
                        }
                    })),
                );
                if sign < 0. {
                    let id = key.clone();
                    ctrl = ctrl.child(
                        self.control(format!("val-{id}"), name.clone(), p.raised, p.hover, c)
                            .w(px(60.))
                            .h(px(30.))
                            .justify_center()
                            .child(title(f.label(), 13., p.text))
                            .on_click(c.listener(move |s, _, w, c| s.edit_field(&id, w, c))),
                    );
                }
            }
            r = r.child(ctrl);
        } else {
            let symbol = if !f.options.is_empty() {
                "down"
            } else if f.key == "game_path" {
                "folder"
            } else {
                "next"
            };
            r = r.child(
                self.control(format!("edit-{key}"), name, p.raised, p.hover, c)
                    .aria_description(f.description.clone())
                    .px(px(13.))
                    .gap(px(12.))
                    .h(px(36.))
                    .w(relative(0.51))
                    .child(text(f.label(), 13., p.text).truncate().flex_1().min_w_0())
                    .child(icon(symbol, 14., p.muted))
                    .on_click(c.listener(move |s, _, w, c| s.edit_field(&key, w, c))),
            );
        }
        r
    }

    pub(super) fn settings(&self, c: &Context<Self>) -> Div {
        let p = self.palette();
        let q = &self.query;
        let group = GROUPS[self.tab.min(GROUPS.len() - 1)].0;
        let mut nav = col()
            .w(px(if self.compact { 172. } else { 213. }))
            .flex_none()
            .gap(px(3.))
            .child(
                row()
                    .gap(px(6.))
                    .mb(px(9.))
                    .child(
                        self.small("settings-home", "返回启动台", "back", p.bg, c)
                            .on_click(c.listener(|s, _, w, c| s.navigate(Page::Home, w, c))),
                    )
                    .child(title("设置", 21., p.text)),
            )
            .child(self.field(&self.search, "search", c).mb(px(11.)));
        for (i, (label, symbol)) in GROUPS.iter().copied().enumerate() {
            let selected = q.is_empty() && i == self.tab;
            nav = nav.child(
                self.control(
                    format!("group-{i}"),
                    label,
                    if selected { p.card } else { p.bg },
                    p.hover,
                    c,
                )
                .h(px(38.))
                .px(px(12.))
                .gap(px(11.))
                .child(icon(symbol, 16., if selected { p.gold } else { p.faint }))
                .child(
                    text(label, 14., if selected { p.text } else { p.muted })
                        .when(selected, |e| e.font_weight(FontWeight::SEMIBOLD)),
                )
                .on_click(c.listener(move |s, _, w, c| {
                    s.tab = i;
                    s.change_content(w, c);
                })),
            );
        }
        let mut settings = col().pb(px(26.));
        let mut total = 0;
        for (page, _) in GROUPS {
            if q.is_empty() && page != group {
                continue;
            }
            let mut rows = Vec::new();
            if page == "外观" {
                for (label, key, on) in [
                    ("浅色模式", "light", self.snapshot.options.light),
                    ("背景视差", "parallax", self.snapshot.options.parallax),
                    ("减少动态效果", "reduce_motion", self.reduced()),
                ] {
                    if !q.is_empty() && !label.contains(q) {
                        continue;
                    }
                    rows.push(
                        row()
                            .h(px(56.))
                            .child(text(label, 14., p.text))
                            .child(gap())
                            .child(
                                self.switch(key, on, label, c)
                                    .on_click(c.listener(move |s, _, _, c| s.option(key, !on, c))),
                            ),
                    );
                }
            }
            for f in self.snapshot.settings.iter().filter(|f| f.page == page) {
                if !q.is_empty() && !f.name.to_lowercase().contains(q) && !f.key.contains(q) {
                    continue;
                }
                rows.push(self.field_row(f, c));
            }
            if rows.is_empty() {
                continue;
            }
            total += rows.len();
            if !q.is_empty() {
                settings = settings.child(self.heading(page).my(px(12.)))
            }
            settings = settings.children(rows);
            if q.is_empty() && page == "启动" {
                settings = settings.child(
                    row()
                        .h(px(54.))
                        .child(text("Steam 启动参数", 14., p.text))
                        .child(gap())
                        .child(
                            self.button("steam-sync", "同步至 Steam", "refresh", false, c)
                                .on_click(c.listener(|s, _, w, c| {
                                    s.present(
                                        Dialog::Confirm {
                                            title: "同步启动参数".into(),
                                            detail: "此操作将重启 Steam 并更新启动项。".into(),
                                            action: "steam",
                                            args: json!({}),
                                        },
                                        w,
                                        c,
                                    )
                                })),
                        ),
                );
            }
        }
        if total == 0 {
            settings = settings.child(self.empty("search", "没有匹配的设置", ""))
        }
        div()
            .size_full()
            .flex()
            .pt(px(30.))
            .gap(px(if self.compact { 31. } else { 47. }))
            .child(nav)
            .child(
                col()
                    .min_w_0()
                    .flex_1()
                    .child(
                        title(if q.is_empty() { group } else { "搜索结果" }, 22., p.text)
                            .mb(px(19.)),
                    )
                    .child(
                        div()
                            .id("settings-scroll")
                            .min_h_0()
                            .flex_1()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(settings),
                    ),
            )
    }
}
