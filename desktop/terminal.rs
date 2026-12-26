use super::*;
use gpui_component::tooltip::Tooltip;

impl Launcher {
    pub(super) fn log(&mut self, line: impl Into<String>) {
        let line = line.into();
        if self.logs.back().is_some_and(|s| s.ends_with(&line)) {
            return;
        }
        if self.logs.len() == 250 {
            self.logs.pop_front();
        }
        self.logs.push_back(format!(
            "{}    {}",
            chrono::Local::now().format("%H:%M:%S"),
            line
        ));
        self.log_scroll.scroll_to_bottom();
    }
    pub(super) fn toggle_log(&mut self, c: &mut Context<Self>) {
        self.log_open = !self.log_open;
        self.log_motion
            .retarget(if self.log_open { 1. } else { 0. }, 215, self.reduced());
        self.log_scroll.scroll_to_bottom();
        c.notify();
    }
    pub(super) fn terminal(&self, c: &Context<Self>) -> Div {
        let p = self.palette();
        let t = self.log_motion.sample(self.now);
        let icon_action = |id: &'static str, symbol: &'static str, label: &'static str| {
            center()
                .id(id)
                .cursor_pointer()
                .size(px(29.))
                .rounded(px(6.))
                .aria_label(label)
                .child(icon(symbol, 15., p.muted))
                .hover(move |s| s.bg(alpha(p.text, 23)))
                .tooltip(move |w, c| Tooltip::new(label).build(w, c))
        };
        let mut head = row()
            .h(px(39.))
            .w_full()
            .flex_none()
            .gap(px(6.))
            .px(px(15.))
            .child(
                row()
                    .id("terminal")
                    .gap(px(9.))
                    .h_full()
                    .cursor_pointer()
                    .child(icon("terminal", 14., p.muted))
                    .child(text("终端", 12., p.muted))
                    .child(icon(
                        if self.log_open { "down" } else { "next" },
                        13.,
                        p.faint,
                    ))
                    .on_click(c.listener(|s, _, _, c| s.toggle_log(c))),
            );
        if let Some(job) = &self.pending {
            head = head.child(
                text(job.label.clone(), 12., p.text)
                    .ml(px(10.))
                    .flex_1()
                    .min_w_0()
                    .truncate(),
            );
            if let Some(percent) = job.percent {
                head = head.child(text(format!("{percent:.0}%"), 12., p.gold));
            }
            if job.cancellable() {
                head = head.child(
                    icon_action("stop-job", "stop", "取消任务")
                        .on_click(c.listener(|s, _, _, c| s.cancel(c))),
                );
            }
        } else {
            head = head.child(gap())
        }
        head = head
            .child(
                icon_action("copy-logs", "copy", "复制日志").on_click(c.listener(|s, _, _, c| {
                    c.write_to_clipboard(ClipboardItem::new_string(
                        s.logs.iter().cloned().collect::<Vec<_>>().join("\n"),
                    ));
                    s.notify("已复制", false, c);
                })),
            )
            .child(
                icon_action("clear-logs", "trash", "清空终端").on_click(c.listener(
                    |s, _, _, c| {
                        s.logs.clear();
                        c.notify();
                    },
                )),
            );
        let mut bar = col()
            .absolute()
            .bottom_0()
            .w_full()
            .h(px(40. + 152. * t))
            .occlude()
            .bg(alpha(p.rail, (213. + 38. * t) as u8))
            .border_t_1()
            .border_color(alpha(p.text, 24))
            .overflow_hidden();
        if let Some(percent) = self.pending.as_ref().and_then(|job| job.percent) {
            bar = bar.child(
                div()
                    .absolute()
                    .top_0()
                    .h(px(2.))
                    .bg(rgb(p.gold))
                    .w(relative(percent / 100.)),
            );
        }
        bar.child(head).when(t > 0., |bar| {
            bar.child(
                col()
                    .id("logs")
                    .px(px(20.))
                    .pb(px(13.))
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scroll()
                    .track_scroll(&self.log_scroll)
                    .opacity(t)
                    .children(
                        self.logs
                            .iter()
                            .map(|s| text(s.clone(), 12.5, p.muted).flex_none().py(px(2.))),
                    ),
            )
        })
    }
}
