use super::*;
use gpui::StyledImage;
use gpui_component::tooltip::Tooltip;
use std::path::PathBuf;

impl Launcher {
    pub(super) fn avatar(&self, side: f32) -> Div {
        let player = &self.snapshot.player;
        let photo: ImageSource = if player.avatar.is_empty() {
            "faust-icon.png".into()
        } else {
            PathBuf::from(&player.avatar).into()
        };
        let p = self.palette();
        let inner = if player.avatar.is_empty() {
            side * 0.82
        } else {
            side - 2.
        };
        center()
            .size(px(side))
            .rounded_full()
            .border_1()
            .border_color(alpha(p.text, 32))
            .bg(rgb(p.raised))
            .overflow_hidden()
            .flex_none()
            .child(img(photo).size(px(inner)).rounded_full().object_fit(
                if player.avatar.is_empty() {
                    ObjectFit::Contain
                } else {
                    ObjectFit::Cover
                },
            ))
    }

    pub(super) fn profile_strip(&self, t: f32, c: &Context<Self>) -> Stateful<Div> {
        let p = self.palette();
        let data = &self.snapshot.player;
        let level = data
            .level
            .map_or_else(|| "Lv. —".to_owned(), |n| format!("Lv. {n}"));
        let energy = data.energy(chrono::Utc::now());
        let amount = energy.map_or_else(|| "— / —".into(), |(a, b)| format!("{a} / {b}"));
        let fraction = energy.map_or(0., |(a, b)| a as f32 / b as f32);
        let hint = format!("用户   {level}   ·   脑啡肽 {amount}");
        let selected = self.page == Page::User;
        let name = self.display_name();
        let status = col()
            .flex_1()
            .min_w_0()
            .gap(px(9.))
            .opacity(t)
            .child(
                row()
                    .gap(px(6.))
                    .w_full()
                    .child(title(name, 13.5, p.text).min_w_0().flex_1().truncate())
                    .child(
                        title(level, 11.5, p.gold)
                            .whitespace_nowrap()
                            .font_family("Segoe UI"),
                    ),
            )
            .child(
                row()
                    .gap(px(5.))
                    .w_full()
                    .child(icon(
                        "bolt",
                        12.,
                        if energy.is_some() { p.good } else { p.faint },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(5.))
                            .rounded_full()
                            .bg(rgb(mix(p.raised, p.faint, 0.24)))
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(fraction))
                                    .rounded_full()
                                    .bg(rgb(p.good)),
                            ),
                    )
                    .child(
                        text(amount, 10.5, p.muted)
                            .whitespace_nowrap()
                            .font_family("Segoe UI"),
                    ),
            );
        self.control(
            "player-profile",
            "用户",
            if selected { p.tint } else { p.rail },
            p.hover,
            c,
        )
        .h(px(63.))
        .w_full()
        .flex_none()
        .rounded(px(11.))
        .pl(px(6. + t * 3.))
        .pr(px(11. * t))
        .gap(px(10. * t))
        .overflow_hidden()
        .aria_description(hint.clone())
        .child(self.avatar(39.))
        .when(t > 0.10, |el| el.child(status))
        .tooltip(move |w, c| Tooltip::new(hint.clone()).build(w, c))
        .on_click(c.listener(|s, _, w, c| s.navigate(Page::User, w, c)))
    }

    pub(super) fn rail_buttons(&self, t: f32, c: &Context<Self>) -> Div {
        let p = self.palette();
        let size = if t < 0.42 { 27. } else { 34. };
        let mut buttons = if t < 0.42 {
            col().items_center()
        } else {
            row()
        };
        buttons = buttons
            .w_full()
            .gap(px(3.))
            .pt(px(4.))
            .flex_none()
            .when(t >= 0.42, |r| r.px(px(3.)));
        for page in [Page::Settings, Page::About] {
            let selected = self.page == page;
            buttons = buttons.child(
                self.control(
                    format!("bottom-{}", page.symbol()),
                    page.name(),
                    if selected { p.tint } else { p.rail },
                    p.hover,
                    c,
                )
                .size(px(size))
                .justify_center()
                .flex_none()
                .child(icon(
                    page.symbol(),
                    17.,
                    if selected { p.gold } else { p.muted },
                ))
                .tooltip(move |w, c| Tooltip::new(page.name()).build(w, c))
                .on_click(c.listener(move |s, _, w, c| s.navigate(page, w, c))),
            );
        }
        buttons.when(t >= 0.42, |r| r.child(gap())).child(
            self.small(
                "collapse",
                if self.compact {
                    "展开侧栏"
                } else {
                    "收起侧栏"
                },
                if self.compact { "expand" } else { "collapse" },
                p.rail,
                c,
            )
            .size(px(size))
            .on_click(c.listener(|s, _, _, c| s.toggle_sidebar(c))),
        )
    }

    pub(super) fn toggle_sidebar(&mut self, c: &mut Context<Self>) {
        self.rail_override = Some(!self.compact);
        c.notify()
    }
    pub(super) fn display_name(&self) -> String {
        let name = self.snapshot.account.name.trim();
        if name.is_empty()
            || name == "Player"
            || (!self.snapshot.account.logged_in && name.eq_ignore_ascii_case("folkskill"))
        {
            "但丁".into()
        } else {
            name.to_string()
        }
    }
}
