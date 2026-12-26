//! Composited home backdrop. Depth and defocus are computed once, off the UI
//! thread. Only texture placement changes when the pointer moves.
use super::*;
use ::image::{Frame, RgbaImage, imageops};
use gpui::StyledImage;
use std::sync::Arc;

struct Layers {
    frost: Arc<RenderImage>,
    far: Arc<RenderImage>,
    near: Arc<RenderImage>,
}

fn texture(mut pixels: RgbaImage) -> Arc<RenderImage> {
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2)
    }
    Arc::new(RenderImage::new(vec![Frame::new(pixels)]))
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// The supplied archive artwork has three strong planes: recessed shelves,
// the central shaft and the cases along the floor. Feather focused regions
// instead of sliding hard cutouts against a duplicate of their outlines.
fn depth(u: f32, v: f32) -> f32 {
    let axis = (u - 0.49).abs();
    let shaft = (1. - smooth(0.048, 0.109, axis)) * smooth(0.03, 0.27, v);
    let books = smooth(0.575, 0.724, v) * (1. - smooth(0.797, 0.958, v));
    let lamps = (1. - smooth(0.048, 0.105, (u - 0.188).abs())) * smooth(0.16, 0.5, v);
    let corners = smooth(0.015, 0.28, u) * (1. - smooth(0.83, 1., u));
    let detail = 0.22 + corners * 0.32 + 0.48 * shaft.max(books).max(lamps);
    (detail * (1. - smooth(0.78, 0.97, v))).clamp(0., 1.)
}

fn prepare(source: &str) -> anyhow::Result<Layers> {
    let decoded = if source.is_empty() {
        ::image::load_from_memory(include_bytes!("art/archive.png"))?
    } else {
        let mut reader = ::image::ImageReader::open(source)?.with_guessed_format()?;
        let mut limit = ::image::Limits::default();
        limit.max_image_width = Some(8192);
        limit.max_image_height = Some(8192);
        reader.limits(limit);
        reader.decode()?
    };
    let mut near = if decoded.width() > 2560 || decoded.height() > 1600 {
        decoded
            .resize(2560, 1600, imageops::FilterType::Triangle)
            .into_rgba8()
    } else {
        decoded.into_rgba8()
    };
    let (w, h) = near.dimensions();
    let down = imageops::resize(
        &near,
        (w / 3).max(1),
        (h / 3).max(1),
        imageops::FilterType::Triangle,
    );
    let far = texture(imageops::blur(&down, 2.1));
    let tiny = imageops::resize(
        &down,
        (w / 8).max(1),
        (h / 8).max(1),
        imageops::FilterType::Triangle,
    );
    let frost = texture(imageops::blur(&tiny, 5.6));
    for (x, y, px) in near.enumerate_pixels_mut() {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let focus = if source.is_empty() {
            depth(u, v)
        } else {
            0.9 - smooth(0.60, 0.97, v) * 0.68
        };
        px[3] = (focus * 255.).round() as u8;
    }
    Ok(Layers {
        far,
        near: texture(near),
        frost,
    })
}

#[derive(Clone, Copy, Default)]
struct Axis {
    value: f32,
    velocity: f32,
    target: f32,
}
impl Axis {
    // Closed-form critically damped spring. A late frame does not overshoot.
    fn advance(&mut self, dt: f32) -> bool {
        let decay = 17.;
        let error = self.value - self.target;
        let coefficient = self.velocity + decay * error;
        let factor = (-decay * dt).exp();
        self.value = self.target + (error + coefficient * dt) * factor;
        self.velocity = (self.velocity - decay * coefficient * dt) * factor;
        if (self.value - self.target).abs() < 0.001 && self.velocity.abs() < 0.015 {
            self.value = self.target;
            self.velocity = 0.;
            false
        } else {
            true
        }
    }
}

pub(super) struct Scene {
    layers: Option<Layers>,
    source: String,
    load_id: u64,
    frost: Tween,
    reduced: bool,
    axes: [Axis; 2],
    last: Instant,
    appearance: Tween,
}

impl Scene {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            layers: None,
            axes: [Axis::default(); 2],
            last: Instant::now(),
            appearance: Tween::at(0.),
            source: String::new(),
            load_id: 0,
            frost: Tween::at(0.),
            reduced: false,
        };
        this.load(String::new(), cx);
        this
    }

    pub fn load(&mut self, source: String, cx: &mut Context<Self>) {
        if self.source == source && self.load_id > 0 {
            return;
        }
        self.source = source.clone();
        self.load_id += 1;
        let id = self.load_id;
        let task = cx
            .background_executor()
            .spawn(async move { prepare(&source) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |s, cx| {
                if s.load_id != id {
                    return;
                }
                match result {
                    Ok(layers) => {
                        s.layers = Some(layers);
                        s.appearance = Tween::enter(245, s.reduced);
                        cx.notify();
                    }
                    Err(_) if !s.source.is_empty() => s.load(String::new(), cx),
                    Err(err) => eprintln!("无法解码背景。{err}"),
                }
            });
        })
        .detach();
    }

    pub fn focus(&mut self, on_home: bool, reduced: bool, cx: &mut Context<Self>) {
        self.reduced = reduced;
        self.frost
            .retarget(if on_home { 0. } else { 1. }, 235, reduced);
        cx.notify();
    }

    pub fn aim(&mut self, point: [f32; 2], cx: &mut Context<Self>) {
        let mut changed = false;
        for (axis, new) in self.axes.iter_mut().zip(point) {
            let value = new.clamp(-1., 1.);
            if (value - axis.target).abs() > 0.0005 {
                axis.target = value;
                changed = true
            }
        }
        if changed {
            cx.notify()
        }
    }

    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.axes = [Axis::default(); 2];
        cx.notify();
    }
}

impl Render for Scene {
    fn render(&mut self, w: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().min(1. / 30.);
        self.last = now;
        let mut active = self.appearance.active(now) || self.frost.active(now);
        for axis in &mut self.axes {
            active |= axis.advance(dt)
        }
        if active {
            w.request_animation_frame()
        }
        let size = w.viewport_size();
        let width = f32::from(size.width);
        let height = f32::from(size.height);
        let displacement = |axis: usize, range: f32| -self.axes[axis].value * range;
        let plane = |x: f32, y: f32| {
            div()
                .absolute()
                .w(px(width + 36.))
                .h(px(height + 26.))
                .left(px(-18. + displacement(0, x)))
                .top(px(-13. + displacement(1, y)))
        };
        let mut scene = absolute().overflow_hidden().bg(rgb(0x171115));
        if self.layers.is_none() || self.appearance.active(now) {
            scene =
                scene.child(plane(0., 0.).child(img(ART).size_full().object_fit(ObjectFit::Cover)));
        }
        if let Some(layer) = self.layers.as_ref() {
            let fog = self.frost.sample(now);
            let mut surface = absolute().opacity(self.appearance.sample(now));
            if fog < 1. {
                surface = surface
                    .child(
                        plane(6.5, 4.2).child(
                            img(layer.far.clone())
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        ),
                    )
                    .child(
                        plane(10., 6.5).child(
                            img(layer.near.clone())
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        ),
                    );
            }
            if fog > 0. {
                surface = surface.child(
                    plane(6.5, 4.2).opacity(fog).child(
                        img(layer.frost.clone())
                            .size_full()
                            .object_fit(ObjectFit::Cover),
                    ),
                );
            }
            scene = scene.child(surface);
        }
        scene
    }
}

#[cfg(test)]
mod tests {
    use super::{Axis, depth};
    #[test]
    fn spring_uses_time_and_stops() {
        let simulate = |hz| {
            let mut x = Axis {
                target: 1.,
                ..Default::default()
            };
            for _ in 0..hz / 4 {
                x.advance(1. / hz as f32);
            }
            x
        };
        let mut x = simulate(60);
        assert!((x.value - simulate(144).value).abs() < 0.0001);
        assert!(x.value > 0.9 && x.value < 1.);
        x.target = -1.;
        for _ in 0..144 {
            x.advance(1. / 144.);
            assert!(x.value.abs() <= 1.);
        }
        assert!(!x.advance(1. / 144.));
        assert_eq!(x.value, -1.);
    }

    #[test]
    fn focus_map_prefers_center_over_edges() {
        assert!(depth(0.49, 0.5) > depth(0.94, 0.5));
        assert!(depth(0.55, 0.72) > depth(0.55, 0.99));
    }
}
