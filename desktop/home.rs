//! The original dashboard's two actions, status, date and feeds live over one
//! continuous wallpaper. The middle is deliberately left free for the artwork.
use super::*;
use gpui_component::tooltip::Tooltip;

const WHITE: u32 = 0xfffcf7;
const MUTED: u32 = 0xe0e1eb;
const GREETING: &str = "今天也新增了一批书籍，大家，再努努力！那边那位~工作时请勿睡觉！";

pub(super) fn panels_top_from_bottom(height: f32) -> f32 {
    if height < 660. {
        40. + 20. + 102.
    } else {
        40. + 30. + (height * 0.17).clamp(114., 138.)
    }
}

fn glow(hue: u32, hover: f32) -> Vec<BoxShadow> {
    let layer = |alpha_value: u8, radius: f32, spread: f32, y: f32| BoxShadow {
        inset: false,
        color: alpha(hue, alpha_value).into(),
        offset: point(px(0.), px(y)),
        blur_radius: px(radius),
        spread_radius: px(spread),
    };
    vec![
        layer((88. + hover * 46.) as u8, 29. + 7. * hover, 1.5, 4.),
        layer((108. + hover * 52.) as u8, 12. + 5. * hover, 0., 1.),
    ]
}

impl Launcher {
    pub(super) fn dashboard(&self, width: f32, height: f32, c: &Context<Self>) -> Div {
        let small = height < 660.;
        let margin = (width * 0.04).clamp(26., 65.);
        let available = width
            - (72. + 161. * self.sidebar.sample(self.now))
            - 2. * margin
            - 26.
            - 312. * clock::scale(width, height);
        let greeting = if available < if small { 410. } else { 445. } {
            GREETING.replacen('！', "！\n", 1)
        } else {
            GREETING.to_string()
        };
        let who = self.display_name();
        let game = &self.snapshot.game;
        let status = row()
            .gap(px(16.))
            .child(
                row()
                    .id("path-status")
                    .cursor_pointer()
                    .gap(px(8.))
                    .py(px(5.))
                    .child(dot(if game.ready { 0x85debf } else { 0xffc584 }))
                    .child(text(
                        if game.ready {
                            "游戏就绪"
                        } else {
                            "设置路径"
                        },
                        13.,
                        MUTED,
                    ))
                    .child(icon("folder", 15., MUTED))
                    .aria_label("游戏路径")
                    .tooltip({
                        let path = game.path.clone();
                        move |w, c| {
                            Tooltip::new(if path.is_empty() {
                                "游戏目录".to_string()
                            } else {
                                path.clone()
                            })
                            .build(w, c)
                        }
                    })
                    .on_click(c.listener(|s, _, w, c| s.present(Dialog::Path, w, c))),
            )
            .child(div().h(px(13.)).w(px(1.)).bg(rgba(0xffffff44)))
            .child(
                row()
                    .id("source-status")
                    .cursor_pointer()
                    .gap(px(7.))
                    .py(px(5.))
                    .child(text(game.source.clone(), 13., MUTED))
                    .child(icon("down", 13., MUTED))
                    .tooltip({
                        let status = game.translation.clone();
                        move |w, c| Tooltip::new(status.clone()).build(w, c)
                    })
                    .on_click(c.listener(|s, _, w, c| s.edit_field("translate_source", w, c))),
            )
            .child(
                center()
                    .id("home-options")
                    .cursor_pointer()
                    .size(px(28.))
                    .rounded(px(7.))
                    .hover(|e| e.bg(rgba(0xffffff23)))
                    .child(icon("sliders", 16., MUTED))
                    .tooltip(|w, c| Tooltip::new("快捷设置").build(w, c))
                    .on_click(c.listener(|s, _, w, c| s.present(Dialog::Quick, w, c))),
            );
        let mut actions = row()
            .gap(px(18.))
            .mt(px(if small { 17. } else { 24. }))
            .mb(px(14.));
        if let Some(job) = self.pending.as_ref().filter(|job| job.cancellable()) {
            actions = actions.child(
                self.button(
                    "cancel-home",
                    if job.cancelling {
                        "正在取消"
                    } else {
                        "取消任务"
                    },
                    "stop",
                    false,
                    c,
                )
                .h(px(44.))
                .on_click(c.listener(|s, _, _, c| s.cancel(c))),
            );
        } else {
            for (action, label, symbol, color) in [
                ("launch", "启动游戏", "power", 0x247dea),
                ("translate", "汉化更新", "language", 0x16946a),
            ] {
                let primary = action == "launch";
                let hover = self.hover.get(action).map_or(0., |v| v.sample(self.now));
                let hue = if primary { 0x268cff } else { 0x14e498 };
                let top = mix(color, 0xffffff, 0.13 + hover * 0.10);
                let bottom = mix(color, hue, 0.13 + hover * 0.25);
                actions = actions.child(
                    self.control(action, label, color, mix(color, 0xffffff, 0.16), c)
                        .bg(linear_gradient(
                            166.,
                            linear_color_stop(rgb(top), 0.),
                            linear_color_stop(rgb(bottom), 1.),
                        ))
                        .w(px(if primary { 150. } else { 142. }))
                        .h(px(if small { 43. } else { 48. }))
                        .rounded(px(12.))
                        .justify_center()
                        .gap(px(10.))
                        .border_1()
                        .border_color(rgba(0xffffff55))
                        .shadow(glow(hue, hover))
                        .active(move |d| d.bg(rgb(color)).shadow(glow(hue, -0.6)))
                        .child(icon(symbol, 20., 0xffffff))
                        .child(title(label, 15., 0xffffff))
                        .on_click(c.listener(move |s, _, w, c| {
                            if !s.snapshot.game.ready {
                                s.present(Dialog::Path, w, c)
                            } else {
                                s.request(
                                    action,
                                    json!({}),
                                    if primary {
                                        "正在准备启动"
                                    } else {
                                        "正在检查汉化"
                                    },
                                    c,
                                )
                            }
                        })),
                );
            }
        }
        let left = col()
            .flex_1()
            .min_w_0()
            .child(title(format!("您好，{who}"), if small { 26. } else { 31. }, WHITE).truncate())
            .child(
                text(greeting, if small { 13. } else { 14. }, 0xeeeef3)
                    .line_height(px(if small { 21. } else { 23. }))
                    .mt(px(6.))
                    .w_full(),
            )
            .child(actions)
            .child(status);
        col()
            .size_full()
            .px(px(margin))
            .pt(px(if small { 20. } else { height * 0.056 }))
            .pb(px(if small { 20. } else { 30. }))
            .child(
                div()
                    .flex()
                    .gap(px(26.))
                    .child(left)
                    .child(self.clock.clone()),
            )
            .child(gap())
            .child(self.home_panels(height, c))
    }

    fn home_panels(&self, height: f32, c: &Context<Self>) -> Div {
        let short = height < 660.;
        let h = if short {
            102.
        } else {
            (height * 0.17).clamp(114., 138.)
        };
        let card = || {
            col()
                .min_w_0()
                .h_full()
                .pt(px(13.))
                .border_t_1()
                .border_color(rgba(0xffffff54))
        };
        let head = |name: &'static str, symbol: &'static str| {
            row()
                .gap(px(9.))
                .h(px(24.))
                .child(icon(symbol, 16., 0xa2b9e6))
                .child(title(name, 13.5, MUTED))
                .child(gap())
        };
        let action = |id: &'static str, symbol: &'static str, label: &'static str| {
            center()
                .size(px(27.))
                .id(id)
                .cursor_pointer()
                .hover(|s| s.bg(alpha(WHITE, 30)))
                .rounded(px(7.))
                .aria_label(label)
                .role(Role::Button)
                .child(icon(symbol, 16., MUTED))
                .tooltip(move |w, c| Tooltip::new(label).build(w, c))
        };
        let line1 = self
            .snapshot
            .notes
            .lines()
            .map(|s| s.trim_start_matches(['#', ' ', '-', '*']))
            .find(|s| !s.is_empty())
            .unwrap_or("更新内容");
        let version = card()
            .flex_1()
            .child(
                head("当前版本", "bookmark").child(
                    action("versions", "external", "更新记录")
                        .on_click(c.listener(|s, _, w, c| s.present(Dialog::Notes, w, c))),
                ),
            )
            .child(gap())
            .child(
                title(CLIENT_VERSION, if short { 18. } else { 21. }, WHITE)
                    .font_family("Segoe UI")
                    .truncate(),
            )
            .child(
                row()
                    .id("release-notes")
                    .cursor_pointer()
                    .gap(px(9.))
                    .mt(px(6.))
                    .child(text(line1.to_owned(), 12.5, MUTED).truncate())
                    .child(icon("next", 13., MUTED))
                    .on_click(c.listener(|s, _, w, c| s.present(Dialog::Notes, w, c))),
            );
        let suggested = self
            .recommendation
            .as_ref()
            .or_else(|| self.snapshot.items.iter().find(|i| i.error.is_empty()));
        let mut recommend = card()
            .w(relative(0.425))
            .child(
                head(
                    if self.recommendation.is_some() {
                        "随机推荐"
                    } else {
                        "本地资源"
                    },
                    "heart",
                )
                .child(action("recommend", "refresh", "换一条推荐").on_click(
                    c.listener(|s, _, _, c| s.request("recommend", json!({}), "刷新推荐", c)),
                )),
            )
            .child(gap());
        if let Some(i) = suggested {
            let item = i.clone();
            let cloud = self.recommendation.is_some();
            recommend = recommend.child(
                row()
                    .id("view-rec")
                    .cursor_pointer()
                    .gap(px(13.))
                    .w_full()
                    .child(self.resource_face(i, if short { 41. } else { 52. }))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(3.))
                            .child(title(i.name.clone(), 16., WHITE).truncate())
                            .child(
                                text(
                                    [
                                        if i.kind == "addon" { "插件" } else { "Mod" },
                                        &i.version,
                                        &i.author,
                                    ]
                                    .into_iter()
                                    .filter(|s| !s.is_empty())
                                    .collect::<Vec<_>>()
                                    .join("  ·  "),
                                    12.,
                                    MUTED,
                                )
                                .truncate(),
                            ),
                    )
                    .child(icon("next", 15., MUTED))
                    .on_click(c.listener(move |s, _, w, c| {
                        s.present(Dialog::Resource(item.clone(), cloud), w, c)
                    })),
            );
        } else {
            recommend = recommend.child(
                row()
                    .id("open-cloud")
                    .cursor_pointer()
                    .gap(px(10.))
                    .child(icon("cloud", 19., WHITE))
                    .child(title("下载中心", 15., WHITE))
                    .child(icon("next", 15., MUTED))
                    .on_click(c.listener(|s, _, w, c| s.navigate(Page::Discover, w, c))),
            );
        }
        div()
            .flex()
            .w_full()
            .h(px(h))
            .flex_none()
            .gap(px(44.))
            .child(version)
            .child(recommend)
    }
}
