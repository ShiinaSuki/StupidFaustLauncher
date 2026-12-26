//! Home clock is a separate view so the one-second tick doesn't invalidate the workspace.
use super::*;
use chrono::{Datelike, Local, Timelike};

pub struct Clock {
    visible: bool,
}

impl Clock {
    pub fn new(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            loop {
                // Align with the next wall-clock second rather than accumulating timer drift.
                let now = Local::now();
                let ms = 1003 - u64::from(now.nanosecond() / 1_000_000);
                cx.background_executor()
                    .timer(Duration::from_millis(ms))
                    .await;
                if this
                    .update(cx, |clock, c| {
                        if clock.visible {
                            c.notify()
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self { visible: true }
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible
    }
}

pub(super) fn scale(width: f32, height: f32) -> f32 {
    (width / 1180.).min(height / 722.).clamp(0.70, 1.22)
}

impl Render for Clock {
    fn render(&mut self, w: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let area = w.viewport_size();
        let scale = scale(area.width.into(), area.height.into());
        let now = Local::now();
        let weekday = ["一", "二", "三", "四", "五", "六", "日"]
            [now.weekday().num_days_from_monday() as usize];
        let caption = format!(
            "{}年{}月{}日  星期{weekday}",
            now.year(),
            now.month(),
            now.day()
        );
        let digits = now.format("%H:%M:%S").to_string();
        let typography = |ink: u32, date: u32| {
            col()
                .items_end()
                .w_full()
                .child(
                    title(caption.clone(), 16.5 * scale, date)
                        .font_weight(FontWeight::BOLD)
                        .line_height(px(25. * scale))
                        .pr(px(2.))
                        .whitespace_nowrap(),
                )
                .child(
                    text(digits.clone(), 62. * scale, ink)
                        .font_family("Segoe UI")
                        .line_height(px(74. * scale))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .whitespace_nowrap(),
                )
        };
        div()
            .w(px(312. * scale))
            .h(px(155. * scale))
            .flex_none()
            .relative()
            .child(
                div()
                    .absolute()
                    .right(px(-24. * scale))
                    .top(px(-39. * scale))
                    .opacity(0.22)
                    .child(
                        svg()
                            .path("emblem")
                            .w(px(201. * scale))
                            .h(px(218. * scale))
                            .text_color(rgb(0xffc6a5)),
                    ),
            )
            .child(
                absolute()
                    .top(px(31. * scale + 2.))
                    .opacity(0.55)
                    .child(typography(0x08070a, 0x08070a)),
            )
            .child(
                absolute()
                    .top(px(31. * scale))
                    .child(typography(0xffffff, 0xeeeef1)),
            )
    }
}
