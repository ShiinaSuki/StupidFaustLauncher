//! Home companion. One sleeping task per visit, no continuous idle animation.
use super::*;
use ::image::{Frame, ImageReader, Limits, imageops};
use gpui::StyledImage;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edge {
    Right,
    Bottom,
    Top,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Timing {
    appear: [u64; 2],
    speech: [u64; 2],
    stay: [u64; 2],
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            appear: [10, 30],
            speech: [10, 15],
            stay: [40, 60],
        }
    }
}

fn limits(s: &Snapshot, key: &str, default: [u64; 2]) -> [u64; 2] {
    let Some(field) = s.field(key) else {
        return default;
    };
    let (Some(a), Some(b)) = (field.value[0].as_u64(), field.value[1].as_u64()) else {
        return default;
    };
    let low = field.min.max(1.) as u64;
    let high = (field.max as u64).clamp(low.min(300), 300);
    [
        a.min(b).clamp(low.min(high), high),
        a.max(b).clamp(low.min(high), high),
    ]
}

fn duration(range: [u64; 2]) -> Duration {
    Duration::from_millis(fastrand::u64(range[0] * 1000..=range[1] * 1000))
}

fn choose(count: usize, previous: usize) -> usize {
    if count < 2 {
        return 0;
    }
    if previous >= count {
        return fastrand::usize(0..count);
    }
    let n = fastrand::usize(0..count - 1);
    n + usize::from(n >= previous)
}

fn read_art(path: &str, edge: Edge) -> anyhow::Result<Arc<RenderImage>> {
    let mut reader = ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let frame = reader.decode()?.thumbnail(512, 512).into_rgba8();
    let (mut x0, mut y0) = frame.dimensions();
    let (mut x1, mut y1) = (0, 0);
    for (x, y, pixel) in frame.enumerate_pixels() {
        if pixel[3] > 4 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + 1);
            y1 = y1.max(y + 1);
        }
    }
    anyhow::ensure!(x1 > x0 && y1 > y0, "角色图为空");
    let mut art = imageops::crop_imm(&frame, x0, y0, x1 - x0, y1 - y0).to_image();
    match edge {
        Edge::Right => imageops::flip_horizontal_in_place(&mut art),
        Edge::Top => imageops::flip_vertical_in_place(&mut art),
        Edge::Bottom => {}
    }
    for pixel in art.pixels_mut() {
        pixel.0.swap(0, 2)
    }
    Ok(Arc::new(RenderImage::new(vec![Frame::new(art)])))
}

#[derive(Copy, Clone, PartialEq)]
enum Phase {
    Waiting,
    Arriving,
    Speaking,
    Quiet,
    Leaving,
}

pub struct Companion {
    cast: Vec<Character>,
    timing: Timing,
    active: bool,
    reduced: bool,
    edge: Edge,
    anchor: f32,
    wide: bool,
    phase: Phase,
    visitor: usize,
    last_line: usize,
    line: String,
    image: Option<Arc<RenderImage>>,
    visit_end: Instant,
    next_line: Instant,
    since: Instant,
    arrival: Tween,
    bubble: Tween,
    wake: Option<Task<()>>,
}

impl Companion {
    pub fn new(_: &mut Context<Self>) -> Self {
        let now = Instant::now();
        Self {
            cast: Vec::new(),
            timing: Timing::default(),
            active: false,
            reduced: false,
            edge: Edge::Right,
            anchor: 0.4,
            wide: false,
            phase: Phase::Waiting,
            visitor: usize::MAX,
            last_line: usize::MAX,
            line: String::new(),
            image: None,
            visit_end: now,
            next_line: now,
            since: now,
            arrival: Tween::at(0.),
            bubble: Tween::at(0.),
            wake: None,
        }
    }

    pub fn configure(
        &mut self,
        s: &Snapshot,
        cast: Option<Vec<Character>>,
        cx: &mut Context<Self>,
    ) {
        let fallback = Timing::default();
        self.timing = Timing {
            appear: limits(s, "char_appear_interval", fallback.appear),
            speech: limits(s, "char_speech_interval", fallback.speech),
            stay: limits(s, "char_stay_interval", fallback.stay),
        };
        if let Some(cast) = cast
            && self.cast != cast
        {
            self.cast = cast;
            self.visitor = usize::MAX;
            self.active = false;
            self.stop();
        }
        self.reduced = s.options.reduce_motion;
        if self.reduced {
            self.arrival = Tween::at(if matches!(self.phase, Phase::Waiting | Phase::Leaving) {
                0.
            } else {
                1.
            });
            self.bubble = Tween::at(if self.phase == Phase::Speaking {
                1.
            } else {
                0.
            });
        }
        cx.notify();
    }

    pub fn sync(&mut self, active: bool, wide: bool, cx: &mut Context<Self>) {
        let active = active && !self.cast.is_empty();
        let reflow = self.wide && !wide && self.edge == Edge::Top;
        self.wide = wide;
        if !reflow && active == self.active {
            return;
        }
        self.active = active;
        self.stop();
        if active {
            self.schedule(Duration::from_millis(2700), cx);
        }
        cx.notify();
    }

    fn stop(&mut self) {
        self.wake = None;
        self.phase = Phase::Waiting;
        self.arrival = Tween::at(0.);
        self.bubble = Tween::at(0.);
        self.image = None;
    }

    fn schedule(&mut self, wait: Duration, cx: &mut Context<Self>) {
        self.wake = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |s, c| s.advance(c));
        }));
    }

    fn advance(&mut self, cx: &mut Context<Self>) {
        if !self.active {
            return;
        }
        let now = Instant::now();
        match self.phase {
            Phase::Waiting => {
                let edges =
                    &[Edge::Right, Edge::Bottom, Edge::Top][..if self.wide { 3 } else { 2 }];
                self.visit(edges[fastrand::usize(0..edges.len())], cx);
            }
            Phase::Leaving => {
                self.stop();
                self.schedule(duration(self.timing.appear), cx);
            }
            _ if now >= self.visit_end => self.leave(cx),
            Phase::Arriving | Phase::Quiet => self.speak(cx),
            Phase::Speaking => {
                self.phase = Phase::Quiet;
                self.bubble.retarget(0., 170, self.reduced);
                self.schedule(
                    self.next_line
                        .min(self.visit_end)
                        .saturating_duration_since(now),
                    cx,
                );
            }
        }
        cx.notify();
    }

    pub fn visit(&mut self, edge: Edge, cx: &mut Context<Self>) {
        self.stop();
        let next = choose(self.cast.len(), self.visitor);
        if self.visitor != next {
            self.last_line = usize::MAX
        }
        self.visitor = next;
        self.edge = edge;
        self.anchor = fastrand::f32();
        if let Some(person) = self.cast.get(self.visitor) {
            let path = person.image.clone();
            let decode = cx
                .background_executor()
                .spawn(async move { read_art(&path, edge).ok() });
            self.wake = Some(cx.spawn(async move |this, cx| {
                let image = decode.await;
                let _ = this.update(cx, |s, c| {
                    if image.is_none() {
                        // Ignore a missing/unreadable asset until the next index refresh.
                        s.cast.remove(s.visitor);
                        s.visitor = usize::MAX;
                        if !s.cast.is_empty() {
                            s.visit(edge, c)
                        }
                        return;
                    }
                    s.image = image;
                    s.arrive(c)
                });
            }));
        }
    }

    fn arrive(&mut self, cx: &mut Context<Self>) {
        self.visit_end = Instant::now() + duration(self.timing.stay);
        self.phase = Phase::Arriving;
        self.arrival = Tween::enter(450, self.reduced);
        self.schedule(
            Duration::from_millis(if self.reduced { 0 } else { 475 }),
            cx,
        );
        cx.notify()
    }

    fn speak(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        if now >= self.visit_end {
            self.leave(cx);
            return;
        }
        let lines = &self.cast[self.visitor].lines;
        if lines.is_empty() {
            self.phase = Phase::Quiet;
            self.schedule(self.visit_end - now, cx);
            return;
        }
        let index = choose(lines.len(), self.last_line);
        self.line = lines[index].clone();
        self.last_line = index;
        self.phase = Phase::Speaking;
        self.since = now;
        self.bubble = Tween::enter(195, self.reduced);
        let next = duration(self.timing.speech);
        self.next_line = now + next;
        let reading = Duration::from_millis(3500);
        self.schedule(
            reading
                .min(next.saturating_sub(Duration::from_millis(250)))
                .min(self.visit_end - now),
            cx,
        );
        cx.notify();
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        self.phase = Phase::Leaving;
        self.bubble.retarget(0., 130, self.reduced);
        self.arrival.retarget(0., 300, self.reduced);
        self.schedule(
            Duration::from_millis(if self.reduced { 0 } else { 305 }),
            cx,
        );
        cx.notify();
    }

    #[cfg(feature = "preview")]
    pub fn has_art(&self) -> bool {
        !self.cast.is_empty()
    }

    #[cfg(feature = "preview")]
    pub fn dialogue(&self) -> &str {
        &self.line
    }

    #[cfg(feature = "preview")]
    pub fn visible(&self) -> bool {
        matches!(self.phase, Phase::Speaking | Phase::Arriving | Phase::Quiet)
    }
}

impl Render for Companion {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut layer = absolute().overflow_hidden();
        if !self.active || self.phase == Phase::Waiting {
            return layer;
        }
        let now = Instant::now();
        let height = f32::from(w.viewport_size().height);
        let small = height < 660.;
        let side = if small {
            137.
        } else {
            (height * 0.255).clamp(159., 210.)
        };
        let t = self.arrival.sample(now);
        let b = self.bubble.sample(now);
        let elapsed = now.saturating_duration_since(self.since).as_secs_f32();
        let bounce = if self.phase == Phase::Speaking && !self.reduced && elapsed < 0.64 {
            (elapsed * std::f32::consts::TAU / 0.64).sin().abs() * (1. - elapsed / 0.64) * 7.
        } else {
            0.
        };
        if self.arrival.active(now)
            || self.bubble.active(now)
            || (!self.reduced && self.phase == Phase::Speaking && elapsed < 0.64)
        {
            w.request_animation_frame();
        }
        let edge = if self.edge == Edge::Top && !self.wide {
            Edge::Bottom
        } else {
            self.edge
        };
        let Some(art) = self.image.clone() else {
            return layer;
        };
        let mut sprite = div()
            .absolute()
            .id("visitor")
            .cursor_pointer()
            .role(Role::Button)
            .aria_label("收起角色")
            .size(px(side))
            .opacity(t)
            .child(img(art).size_full().object_fit(ObjectFit::Contain))
            .on_click(cx.listener(|s, _, _, c| s.leave(c)));
        let mut bubble = div()
            .absolute()
            .id("visitor-dialogue")
            .cursor_pointer()
            .role(Role::Button)
            .aria_label("下一句")
            .max_w(px(if small { 222. } else { 252. }))
            .py(px(10.))
            .px(px(15.))
            .rounded(px(13.))
            .shadow_md()
            .bg(rgba(0x211e2bf2))
            .border_1()
            .border_color(rgba(0xffd7ab60))
            .opacity(b)
            .child(text(self.line.clone(), 13.5, 0xfff4df).line_height(px(21.)))
            .on_click(cx.listener(|s, _, _, c| s.speak(c)));
        let entry = (1. - t) * side;
        match edge {
            Edge::Right => {
                sprite = sprite
                    .right(px(entry - side * 0.19))
                    .bottom(px(bounce - side * 0.14));
                bubble = bubble
                    .right(px(side * 0.81 + 11. + 6. * (1. - b)))
                    .bottom(px(side * 0.28))
                    .rounded_br(px(3.));
            }
            Edge::Bottom => {
                let offset = if small {
                    36. + self.anchor * 95.
                } else {
                    66. + self.anchor * 165.
                };
                sprite = sprite
                    .right(px(offset))
                    .bottom(px(bounce - entry - side * 0.22));
                bubble = bubble
                    .right(px(offset + side + 8.))
                    .bottom(px(17. + 5. * b))
                    .rounded_br(px(3.));
            }
            Edge::Top => {
                sprite = sprite
                    .right(relative(0.388))
                    .top(px(-entry - bounce - side * 0.22));
                bubble = bubble
                    .right(relative(0.337))
                    .top(px(side * 0.81 + 11. + 6. * (1. - b)))
                    .rounded_t(px(5.));
            }
        }
        layer = layer.child(sprite);
        if b > 0. && self.phase != Phase::Leaving {
            layer = layer.child(bubble);
        }
        layer
    }
}

#[cfg(test)]
mod tests {
    use super::{Field, Snapshot, choose, json, limits};
    #[test]
    fn does_not_repeat_the_previous_line() {
        assert_eq!(choose(0, 0), 0);
        assert_eq!(choose(1, 0), 0);
        for n in 2..20 {
            for previous in 0..n {
                let index = choose(n, previous);
                assert!(index < n && index != previous);
            }
        }
    }
    #[test]
    fn normalizes_old_and_missing_ranges() {
        let mut s = Snapshot::default();
        assert_eq!(limits(&s, "test", [3, 8]), [3, 8]);
        s.settings.push(Field {
            key: "test".into(),
            min: 2.,
            max: 60.,
            value: json!([75, 0]),
            ..Default::default()
        });
        assert_eq!(limits(&s, "test", [3, 8]), [2, 60]);
    }
}
