use super::*;
use gpui::StyledImage;
use gpui_component::FocusTrapElement;
use gpui_component::tooltip::Tooltip;

impl Launcher {
    pub(super) fn window_buttons(&self, window: &Window, cx: &Context<Self>) -> Div {
        let p = if self.page == Page::Home {
            NIGHT
        } else {
            self.palette()
        };
        let button = |id: &'static str, symbol: &'static str, desc: &'static str| {
            center()
                .id(id)
                .role(Role::Button)
                .aria_label(desc)
                .cursor_pointer()
                .w(px(34.))
                .h(px(30.))
                .rounded(px(6.))
                .hover(move |s| {
                    s.bg(if symbol == "x" {
                        rgb(0xc04c4b)
                    } else {
                        alpha(p.text, 28)
                    })
                })
                .child(icon(symbol, 14., p.text))
        };
        row()
            .gap(px(1.))
            .pr(px(9.))
            .flex_none()
            .child(
                button("min", "minus", "最小化").on_click(|_, window, _| window.minimize_window()),
            )
            .child(
                button(
                    "max",
                    if window.is_maximized() {
                        "restore"
                    } else {
                        "max"
                    },
                    "切换最大化",
                )
                .on_click(|_, window, _| window.zoom_window()),
            )
            .child(
                button("close", "x", "关闭")
                    .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
            )
    }

    fn chrome(&self, window: &Window, c: &Context<Self>) -> Div {
        let p = if self.page == Page::Home {
            NIGHT
        } else {
            self.palette()
        };
        let drag = div()
            .h_full()
            .flex_1()
            .window_control_area(WindowControlArea::Drag);
        let mut bar = row().w_full().h(px(42.)).flex_none().gap(px(5.));
        bar = bar
            .child(drag)
            .when(!self.online, |e| {
                e.child(
                    self.button("retry-connect", "重新连接", "refresh", true, c)
                        .h(px(29.))
                        .on_click(c.listener(|s, _, w, c| s.reconnect(w, c))),
                )
            })
            .child(
                self.small(
                    "quick-theme",
                    "切换明暗主题",
                    if self.snapshot.options.light {
                        "moon"
                    } else {
                        "sun"
                    },
                    p.rail,
                    c,
                )
                .on_click(c.listener(|s, _, _, c| s.option("light", !s.snapshot.options.light, c))),
            )
            .child(
                self.small("quick-options", "快捷设置", "sliders", p.rail, c)
                    .on_click(c.listener(|s, _, w, c| s.present(Dialog::Quick, w, c))),
            )
            .child(div().h(px(14.)).w(px(1.)).mx(px(8.)).bg(alpha(p.text, 51)));
        bar.child(self.window_buttons(window, c))
    }

    fn sidebar(&self, height: f32, c: &Context<Self>) -> Div {
        let p = self.palette();
        let t = self.sidebar.sample(self.now);
        let row_h = ((height - 350.) / 8.).clamp(29., 42.);
        let label_h = if height < 600. {
            18.
        } else if height < 650. {
            22.
        } else {
            29.
        };
        let labels = t > 0.38;
        let logo = self
            .control("launcher-brand", "FaustLauncher", p.rail, p.hover, c)
            .h(px(if height < 600. { 43. } else { 54. }))
            .w_full()
            .flex_none()
            .px(px(8.))
            .gap(px(10.))
            .overflow_hidden()
            .bg(rgba(0))
            .hover(move |el| el.bg(alpha(p.text, 16)))
            .tooltip(|w, c| Tooltip::new("版本与更新记录").build(w, c))
            .child(
                img("faust-icon.png")
                    .size(px(35.))
                    .object_fit(ObjectFit::Contain)
                    .flex_none(),
            )
            .when(labels, |el| {
                el.child(
                    col()
                        .gap(px(1.))
                        .flex_1()
                        .min_w_0()
                        .opacity(t)
                        .child(
                            title("FaustLauncher", 16., p.text)
                                .font_family("Segoe UI")
                                .font_weight(FontWeight::BOLD)
                                .whitespace_nowrap(),
                        )
                        .child(text("浮士德启动器", 11.5, p.muted).whitespace_nowrap()),
                )
                .child(icon("chevrons", 15., p.faint))
            })
            .on_click(c.listener(|s, _, w, c| s.present(Dialog::Notes, w, c)));
        let search = self
            .control("global-search", "快速搜索", p.raised, p.hover, c)
            .rounded(px(9.))
            .border_1()
            .border_color(alpha(p.text, 36))
            .h(px(35.))
            .flex_none()
            .w_full()
            .gap(px(9.))
            .overflow_hidden()
            .px(px(17. - 6. * t))
            .mt(px(9.))
            .mb(px(13.))
            .bg(alpha(
                p.text,
                if self.snapshot.options.light { 10 } else { 15 },
            ))
            .hover(move |e| e.bg(alpha(p.text, 29)))
            .aria_keyshortcuts("Control+K")
            .child(icon("search", 16., p.muted))
            .when(labels, |el| {
                el.child(
                    text("快速搜索…", 12.5, p.muted)
                        .whitespace_nowrap()
                        .opacity(t),
                )
                .child(gap())
                .child(text("Ctrl K", 11.5, p.faint).whitespace_nowrap().opacity(t))
            })
            .on_click(c.listener(|s, _, w, c| s.quick_search(w, c)));
        let mut rail = col()
            .h_full()
            .flex_none()
            .w(px(72. + 161. * t))
            .bg(alpha(
                p.rail,
                if self.snapshot.options.light {
                    224
                } else {
                    211
                },
            ))
            .px(px(10. + 3. * t))
            .pt(px(13.))
            .pb(px(11.))
            .overflow_hidden()
            .border_r_1()
            .border_color(alpha(p.text, 21))
            .child(logo)
            .child(search);
        let mut pages = col()
            .id("navigation")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll();
        for (index, page) in Page::ALL[..8].iter().copied().enumerate() {
            if let Some(group) = match index {
                1 => Some("资源"),
                3 => Some("工具"),
                6 => Some("个人"),
                _ => None,
            } {
                pages = pages.child(
                    row()
                        .w_full()
                        .flex_none()
                        .h(px(if labels { label_h } else { 7. }))
                        .px(px(13.))
                        .when(labels, |r| {
                            r.child(text(group, 11.5, p.faint).whitespace_nowrap().opacity(t))
                        })
                        .when(!labels, |r| r.child(line(p))),
                );
            }
            let selected = self.page == page;
            let ink = if selected {
                p.text
            } else {
                mix(p.muted, p.text, 0.46)
            };
            let id = SharedString::from(format!("nav-{}", page.symbol()));
            let amount = self.hover.get(&id).map_or(0., |v| v.sample(self.now));
            let nav = self
                .control(
                    id,
                    page.name(),
                    if selected { p.tint } else { p.rail },
                    p.hover,
                    c,
                )
                .h(px(row_h))
                .rounded(px(9.))
                .gap(px(13.))
                .w_full()
                .flex_none()
                .pl(px(16. - 3. * t))
                .overflow_hidden()
                .when(!selected, |el| el.bg(alpha(p.text, (amount * 22.) as u8)))
                .when(selected, |el| {
                    el.bg(alpha(p.gold, 39))
                        .border_1()
                        .border_color(alpha(p.gold, 43))
                })
                .child(icon(
                    page.symbol(),
                    18.,
                    if selected { p.gold } else { p.muted },
                ))
                .when(labels, |el| {
                    el.child(
                        text(page.name(), 14., ink)
                            .whitespace_nowrap()
                            .opacity(t)
                            .when(selected, |d| d.font_weight(FontWeight::SEMIBOLD)),
                    )
                })
                .when(!labels, |el| {
                    el.tooltip(move |w, c| Tooltip::new(page.name()).build(w, c))
                })
                .on_click(c.listener(move |s, _, w, c| s.navigate(page, w, c)));
            pages = pages.child(nav);
        }
        rail = rail.child(pages).child(line(p).mt(px(6.)).mb(px(6.)));
        rail.child(self.profile_strip(t, c))
            .child(self.rail_buttons(t, c))
    }

    fn workspace(
        &self,
        width: f32,
        height: f32,
        w: &Window,
        c: &Context<Self>,
    ) -> impl IntoElement {
        let p = self.palette();
        let t = self.route.sample(self.now);
        let scene = self.scene.clone();
        let exit_scene = self.scene.clone();
        let parallax = !self.reduced() && self.snapshot.options.parallax && self.dialog.is_none();
        let backdrop = absolute().child(self.scene.clone());
        let mut content = div()
            .relative()
            .h_full()
            .min_w_0()
            .flex_1()
            .overflow_hidden();
        let home = self.page == Page::Home;
        if home {
            content = content
                .child(
                    absolute()
                        .h(relative(0.68))
                        .bg(shade(0x090f1d, 184, 0, 180.)),
                )
                .child(
                    absolute()
                        .w(relative(0.69))
                        .bg(shade(0x0a1021, 149, 0, 90.)),
                )
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .w_full()
                        .h(relative(0.51))
                        .bg(shade(0x070b17, 0, 249, 180.)),
                );
        } else {
            content = content.child(absolute().bg(alpha(
                p.bg,
                if self.snapshot.options.light {
                    201
                } else {
                    178
                },
            )));
        }
        let body = if home {
            self.dashboard(width, height, c)
        } else {
            self.page_body(c)
        };
        content = content
            .child(
                absolute().pb(px(40.)).child(
                    div()
                        .size_full()
                        .relative()
                        .left(px(13. * (1. - t)))
                        .opacity(t)
                        .child(body),
                ),
            )
            .when(home, |layer| {
                layer.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .bottom(px(home::panels_top_from_bottom(height)))
                        .child(self.companion.clone()),
                )
            })
            .child(self.terminal(c));
        div()
            .size_full()
            .relative()
            .id("workspace")
            .child(backdrop)
            .child(
                absolute().flex().child(self.sidebar(height, c)).child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(self.chrome(w, c).bg(if home {
                            alpha(0x090f1d, 184)
                        } else {
                            alpha(
                                p.bg,
                                if self.snapshot.options.light {
                                    201
                                } else {
                                    178
                                },
                            )
                        }))
                        .child(content),
                ),
            )
            .when(parallax, |root| {
                root.on_mouse_move(move |evt, _, cx| {
                    let position = [
                        2. * f32::from(evt.position.x) / width - 1.,
                        2. * f32::from(evt.position.y) / height - 1.,
                    ];
                    scene.update(cx, |s, c| s.aim(position, c));
                })
                .on_hover(move |inside, _, cx| {
                    if !*inside {
                        exit_scene.update(cx, |s, c| s.aim([0., 0.], c))
                    }
                })
            })
    }

    fn keyboard(&mut self, evt: &KeyDownEvent, w: &mut Window, c: &mut Context<Self>) {
        let k = &evt.keystroke;
        if k.modifiers.control && k.key == "k" && matches!(self.dialog, None | Some(Dialog::Search))
        {
            if !evt.is_held {
                self.quick_search(w, c)
            }
        } else if matches!(self.dialog, Some(Dialog::Search))
            && matches!(k.key.as_str(), "down" | "up")
        {
            if self.finder.composing(c) {
                return;
            }
            self.finder.step(k.key == "down");
            c.notify();
        } else if k.key == "escape" {
            if self.dialog.is_some() {
                self.dismiss(w, c)
            } else if self.log_open {
                self.toggle_log(c)
            } else if !self.query.is_empty() {
                self.query.clear();
                self.search.update(c, |s, c| s.set_value("", w, c));
                w.focus(&self.focus, c)
            } else {
                w.focus(&self.focus, c)
            }
        } else if self.dialog.is_none() {
            if k.modifiers.control {
                match k.key.as_str() {
                    "f" if matches!(
                        self.page,
                        Page::Settings | Page::Library | Page::Achievements | Page::Discover
                    ) =>
                    {
                        self.search.update(c, |s, c| s.focus(w, c))
                    }
                    "," => self.navigate(Page::Settings, w, c),
                    "b" => self.toggle_sidebar(c),
                    "l" => self.toggle_log(c),
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                        self.navigate(Page::ALL[k.key.as_bytes()[0] as usize - 49], w, c)
                    }
                    _ => return,
                }
            } else if matches!(self.page, Page::Library | Page::Discover)
                && matches!(k.key.as_str(), "pageup" | "pagedown")
            {
                let page = self.resources.page;
                self.turn_page(
                    if k.key == "pageup" {
                        page.saturating_sub(1)
                    } else {
                        page + 1
                    },
                    c,
                )
            } else if k.key == "f5" {
                self.load_page(true, c)
            } else {
                return;
            }
        } else {
            return;
        }
        c.stop_propagation();
    }

    fn tick(&mut self, window: &Window) {
        self.now = Instant::now();
        let now = self.now;
        let compact = self
            .rail_override
            .unwrap_or(f32::from(window.viewport_size().width) < 992.);
        if compact != self.compact {
            self.compact = compact;
            self.sidebar
                .retarget(if compact { 0. } else { 1. }, 220, self.reduced());
        }
        if self.dismissing && !self.overlay.active(now) {
            self.dialog = None;
            self.dismissing = false;
            self.dialog_error.clear();
        }
        let mut active = [
            self.surface,
            self.route,
            self.overlay,
            self.sidebar,
            self.log_motion,
        ]
        .iter()
        .any(|t| t.active(now));
        self.hover.retain(|_, t| {
            active |= t.active(now);
            t.active(now) || t.sample(now) > 0.
        });
        self.switches.retain(|_, t| t.active(now));
        active |= !self.switches.is_empty();
        if let Some(toast) = &self.toast {
            let elapsed = now.duration_since(toast.start);
            if elapsed >= toast.duration {
                self.toast = None
            } else if elapsed.as_millis() < 170
                || toast.duration - elapsed <= Duration::from_millis(180)
            {
                active = true
            }
        }
        if active {
            window.request_animation_frame()
        }
    }
}

impl Render for Launcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.tick(window);
        self.update_resource_views(window, cx);
        let size = window.viewport_size();
        let (width, height) = (f32::from(size.width), f32::from(size.height));
        let p = self.palette();
        let companion_active = self.loaded
            && self.page == Page::Home
            && !self.hidden
            && !self.closing
            && !self.log_open
            && self.dialog.is_none()
            && self
                .snapshot
                .field("char_enabled")
                .is_none_or(|f| f.value != false)
            && !self.pending.as_ref().is_some_and(Pending::cancellable);
        let wide = width >= 1360. && self.snapshot.account.name.chars().count() <= 12;
        self.companion
            .update(cx, |s, c| s.sync(companion_active, wide, c));
        let t = self.surface.sample(self.now);
        let mut layer = col()
            .size_full()
            .relative()
            .overflow_hidden()
            .opacity(t)
            .top(px(if self.closing { -5. } else { 7. } * (1. - t)));
        layer = layer.child(self.workspace(width, height, window, cx));
        if let Some(dialog) = &self.dialog {
            layer = layer.child(
                self.modal(dialog, cx)
                    .focus_trap("overlay-focus", &self.modal_focus),
            );
        }
        if let Some(toast) = &self.toast {
            layer = layer.child(self.show_toast(toast));
        }
        div()
            .size_full()
            .bg(rgb(p.bg))
            .overflow_hidden()
            .font_family("Microsoft YaHei UI")
            .text_color(rgb(p.text))
            .text_size(px(14.))
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::keyboard))
            .child(layer)
    }
}
