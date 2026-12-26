use super::*;
use gpui_component::input::Input;

type Button = Stateful<Div>;

impl Launcher {
    pub(super) fn control(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        base: u32,
        over: u32,
        cx: &Context<Self>,
    ) -> Button {
        let id = id.into();
        let progress = self.hover.get(&id).map_or(0., |t| t.sample(self.now));
        let p = self.palette();
        let color = if base == p.bg || base == p.rail {
            alpha(p.text, (progress * 25.) as u8)
        } else {
            rgb(mix(base, over, progress))
        };
        row()
            .id(id.clone())
            .role(Role::Button)
            .aria_label(label)
            .focusable()
            .tab_stop(true)
            .cursor_pointer()
            .rounded(px(7.))
            .bg(color)
            .active(|s| s.bg(rgb(mix(over, p.text, 0.10))))
            .focus_visible(|s| s.border_1().border_color(rgb(p.gold)))
            .on_hover(cx.listener(move |this, inside: &bool, _, cx| {
                let reduce = this.reduced();
                this.hover
                    .entry(id.clone())
                    .or_insert_with(|| Tween::at(0.))
                    .retarget(
                        if *inside { 1. } else { 0. },
                        if *inside { 115 } else { 145 },
                        reduce,
                    );
                cx.notify();
            }))
    }

    pub(super) fn button(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        symbol: &'static str,
        strong: bool,
        cx: &Context<Self>,
    ) -> Button {
        let p = self.palette();
        let label = label.into();
        let (base, over, ink) = if strong {
            (p.fill, mix(p.fill, 0xffffff, 0.16), p.ink)
        } else {
            (p.raised, p.hover, p.text)
        };
        self.control(id, label.clone(), base, over, cx)
            .flex_none()
            .justify_center()
            .h(px(35.))
            .px(px(15.))
            .gap(px(8.))
            .when(!symbol.is_empty(), |b| b.child(icon(symbol, 16., ink)))
            .child(title(label, 13., ink).whitespace_nowrap())
    }

    pub(super) fn small(
        &self,
        id: impl Into<SharedString>,
        label: &'static str,
        symbol: &'static str,
        base: u32,
        cx: &Context<Self>,
    ) -> Button {
        let p = self.palette();
        self.control(id, label, base, p.hover, cx)
            .flex_none()
            .justify_center()
            .size(px(32.))
            .child(icon(symbol, 16., p.muted))
            .tooltip(move |w, c| gpui_component::tooltip::Tooltip::new(label).build(w, c))
    }

    pub(super) fn switch(&self, key: &str, on: bool, label: &str, cx: &Context<Self>) -> Button {
        let p = self.palette();
        let t = self
            .switches
            .get(key)
            .map(|t| t.sample(self.now))
            .unwrap_or(if on { 1. } else { 0. });
        let track = mix(mix(p.raised, p.muted, 0.14), p.fill, t);
        let thumb = mix(p.muted, p.ink, t);
        self.control(
            format!("toggle-{key}"),
            format!("{label}，{}", if on { "已开启" } else { "已关闭" }),
            track,
            mix(track, p.text, 0.09),
            cx,
        )
        .role(Role::Switch)
        .w(px(43.))
        .h(px(23.))
        .flex_none()
        .rounded_full()
        .child(
            center()
                .ml(px(3. + 20. * t))
                .size(px(17.))
                .rounded_full()
                .bg(rgb(thumb))
                .child(icon(if t > 0.5 { "check" } else { "x" }, 11., track)),
        )
    }

    pub(super) fn field(&self, entity: &Entity<InputState>, symbol: &'static str, cx: &App) -> Div {
        let p = self.palette();
        let focus = entity.read(cx).focus_handle(cx);
        row()
            .track_focus(&focus)
            .focus(move |s| s.border_color(rgb(p.gold)))
            .h(px(39.))
            .flex_none()
            .px(px(11.))
            .gap(px(7.))
            .rounded(px(8.))
            .border_1()
            .border_color(alpha(p.text, 43))
            .bg(alpha(
                p.text,
                if self.snapshot.options.light { 12 } else { 19 },
            ))
            .when(!symbol.is_empty(), |d| d.child(icon(symbol, 16., p.muted)))
            .child(
                div().min_w_0().flex_1().child(
                    Input::new(entity)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false),
                ),
            )
    }

    pub(super) fn heading(&self, label: impl Into<SharedString>) -> Div {
        let p = self.palette();
        row()
            .gap(px(14.))
            .flex_none()
            .child(title(label, 16., p.text))
            .child(div().flex_1().h(px(1.)).bg(rgb(p.line)))
    }

    pub(super) fn empty(&self, symbol: &'static str, name: &str, detail: &str) -> Div {
        let p = self.palette();
        col()
            .w_full()
            .items_center()
            .justify_center()
            .gap(px(7.))
            .py(px(52.))
            .child(icon(symbol, 30., p.faint))
            .child(title(name.to_string(), 18., p.text).mt(px(6.)))
            .child(
                text(detail.to_string(), 13., p.muted)
                    .max_w(px(450.))
                    .text_center(),
            )
    }

    pub(super) fn choose_path(&self, window: &Window, cx: &Context<Self>) {
        let chooser = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("选择 LimbusCompany.exe 所在目录".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(result) = chooser.await {
                let _ = this.update_in(cx, |this, window, cx| {
                    if !matches!(this.dialog, Some(Dialog::Path)) {
                        return;
                    }
                    match result {
                        Ok(Some(paths)) => {
                            if let Some(path) = paths.first() {
                                this.edit.update(cx, |s, cx| {
                                    s.set_value(path.to_string_lossy().into_owned(), window, cx)
                                });
                                this.dialog_error.clear();
                                cx.notify()
                            }
                        }
                        Err(err) => this.fail(err.to_string(), cx),
                        _ => {}
                    }
                });
            }
        })
        .detach()
    }

    pub(super) fn show_toast(&self, toast: &Toast) -> Div {
        let p = self.palette();
        let elapsed = self
            .now
            .saturating_duration_since(toast.start)
            .as_secs_f32();
        let remain = toast.duration.as_secs_f32() - elapsed;
        let t = if self.reduced() {
            1.
        } else {
            (elapsed / 0.16).min(remain / 0.17).clamp(0., 1.)
        };
        center()
            .w_full()
            .absolute()
            .bottom(px(
                if self.dialog.is_some() { 26. } else { 57. } - 7. * (1. - t)
            ))
            .opacity(t)
            .child(
                row()
                    .gap(px(10.))
                    .max_w(px(540.))
                    .py(px(11.))
                    .px(px(16.))
                    .bg(rgb(p.raised))
                    .border_1()
                    .border_color(rgb(p.line))
                    .rounded(px(11.))
                    .shadow_md()
                    .child(icon(
                        if toast.error { "info" } else { "check" },
                        18.,
                        if toast.error { p.error } else { p.good },
                    ))
                    .child(text(toast.message.clone(), 13., p.text)),
            )
    }
}
