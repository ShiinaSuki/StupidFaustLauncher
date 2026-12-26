//! Five rows per page, matching the original launcher. Only request thumbnails for visible items.
use super::*;
use gpui::StyledImage;
use std::{collections::BTreeSet, path::PathBuf};

pub const PER_PAGE: usize = 5;
const NEW: &str = "新发布";

#[derive(Default)]
pub struct Filter {
    pub state: usize,
    pub hidden: BTreeSet<String>,
}
impl Filter {
    pub fn on(&self) -> bool {
        self.state != 0 || !self.hidden.is_empty()
    }
    fn allows(&self, item: &Item, active: bool) -> bool {
        (match self.state {
            1 => active,
            2 => !active,
            3 => item.is_new,
            _ => true,
        }) && !(item.is_new && self.hidden.contains(NEW))
            && !item.tags.iter().any(|t| self.hidden.contains(t))
    }
}

pub struct Resources {
    pub page: usize,
    filters: [Filter; 5],
    requested: Vec<String>,
    icons: HashMap<String, String>,
    badges: [Entity<NewBadge>; PER_PAGE],
    pub narrow: bool,
    pub slide: Tween,
    pub direction: f32,
}

impl Resources {
    pub fn new(cx: &mut Context<Launcher>) -> Self {
        Self {
            page: 0,
            filters: Default::default(),
            requested: vec![],
            icons: HashMap::new(),
            badges: std::array::from_fn(|_| cx.new(|_| NewBadge::default())),
            narrow: false,
            slide: Tween::at(1.),
            direction: 1.,
        }
    }
    #[cfg(feature = "preview")]
    pub fn waiting(&self) -> bool {
        self.requested.iter().any(|id| !self.icons.contains_key(id))
    }
    pub fn clear_requests(&mut self) {
        self.requested.clear()
    }
    pub fn receive(&mut self, data: &Value) -> bool {
        if let (Some(token), Some(path)) = (data["ref"].as_str(), data["path"].as_str())
            && !token.is_empty()
            && !path.is_empty()
        {
            self.icons.insert(token.to_string(), path.to_string());
            return true;
        }
        false
    }
}

fn page_count(total: usize) -> usize {
    total.div_ceil(PER_PAGE).max(1)
}

fn buttons(current: usize, total: usize) -> Vec<Option<usize>> {
    if total <= 7 {
        return (0..total).map(Some).collect();
    }
    let mut buttons = vec![Some(0)];
    let first = current.saturating_sub(1).clamp(1, total - 4);
    if first > 1 {
        buttons.push(None)
    }
    buttons.extend((first..first + 3).map(Some));
    if first + 3 < total - 1 {
        buttons.push(None)
    }
    buttons.push(Some(total - 1));
    buttons
}

impl Launcher {
    fn filter_slot(&self) -> usize {
        if self.page == Page::Discover {
            self.tab.min(1)
        } else {
            2 + self.tab.min(2)
        }
    }
    pub fn resource_filter(&self) -> &Filter {
        &self.resources.filters[self.filter_slot()]
    }
    pub fn reset_filter(&mut self, c: &mut Context<Self>) {
        let slot = self.filter_slot();
        self.resources.filters[slot] = Filter::default();
        self.turn_page(0, c);
    }
    pub fn installed(&self, item: &Item) -> bool {
        self.snapshot.items.iter().any(|i| {
            i.kind == item.kind && i.error.is_empty() && (i.name == item.name || i.key == item.key)
        })
    }
    pub fn resource_items(&self) -> Option<&[Item]> {
        match self.page {
            Page::Discover => self.catalog[self.tab.min(1)].as_deref(),
            Page::Library if self.tab == 2 => Some(&self.manual),
            Page::Library => Some(&self.snapshot.items),
            _ => None,
        }
    }
    pub fn matching_resources(&self) -> Vec<&Item> {
        let filter = self.resource_filter();
        self.resource_items()
            .unwrap_or_default()
            .iter()
            .filter(|i| {
                i.kind == self.category()
                    && i.matches(&self.query)
                    && filter.allows(
                        i,
                        if self.page == Page::Discover && filter.state != 0 {
                            self.installed(i)
                        } else {
                            i.enabled
                        },
                    )
            })
            .collect()
    }
    pub fn turn_page(&mut self, index: usize, c: &mut Context<Self>) {
        let old = self.resources.page;
        self.resources.page = index.min(page_count(self.matching_resources().len()) - 1);
        self.resources.direction = if self.resources.page < old { -1. } else { 1. };
        self.resources.slide = Tween::enter(185, self.reduced());
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.hover.clear();
        c.notify()
    }
    pub fn update_resource_views(&mut self, w: &Window, c: &mut Context<Self>) {
        self.resources.narrow = f32::from(w.viewport_size().width) < 1010.;
        let mut refs = Vec::<String>::new();
        let mut animate = [false; PER_PAGE];
        let mut add = |item: &Item| {
            if !item.icon_ref.is_empty() && item.icon.is_empty() && !refs.contains(&item.icon_ref) {
                refs.push(item.icon_ref.clone())
            }
        };
        if let Some(Dialog::Resource(item, _)) = &self.dialog {
            add(item)
        }
        if self.page == Page::Home {
            if let Some(item) = &self.recommendation {
                add(item)
            }
        } else if matches!(self.page, Page::Discover | Page::Library) {
            let items = self.matching_resources();
            let page = self.resources.page.min(page_count(items.len()) - 1);
            for (index, item) in items
                .into_iter()
                .skip(page * PER_PAGE)
                .take(PER_PAGE)
                .enumerate()
            {
                add(item);
                animate[index] = item.is_new
                    && !self.reduced()
                    && !self.hidden
                    && self.dialog.is_none()
                    && w.is_window_active();
            }
            self.resources.page = page;
        }
        for (entity, on) in self.resources.badges.iter().zip(animate) {
            if entity.read(c).running != on {
                entity.update(c, |badge, c| badge.set_running(on, c))
            }
        }
        if self.resources.slide.active(self.now) {
            w.request_animation_frame()
        }
        if self.online && self.resources.requested != refs {
            let missing = refs
                .iter()
                .filter(|r| !self.resources.icons.contains_key(*r))
                .collect::<Vec<_>>();
            if !missing.is_empty() {
                self.serial += 1;
                if self
                    .backend
                    .send(self.serial, "icons", json!({"refs":missing}))
                    .is_err()
                {
                    return;
                }
            }
            self.resources.requested = refs;
        }
    }
    pub fn resource_face(&self, i: &Item, side: f32) -> Div {
        let path = self.resources.icons.get(&i.icon_ref).unwrap_or(&i.icon);
        let image: ImageSource = if path.is_empty() {
            "faust-icon.png".into()
        } else {
            PathBuf::from(path).into()
        };
        center().size(px(side)).flex_none().child(
            img(image)
                .size_full()
                .object_fit(ObjectFit::Contain)
                .rounded(px(6.)),
        )
    }
    pub fn new_badge(&self, index: usize) -> Entity<NewBadge> {
        self.resources.badges[index].clone()
    }
    pub fn pager(&self, c: &Context<Self>) -> Div {
        let p = self.palette();
        let total = page_count(self.matching_resources().len());
        let current = self.resources.page.min(total - 1);
        let mut bar = row()
            .h(px(54.))
            .w_full()
            .flex_none()
            .justify_center()
            .gap(px(5.))
            .border_t_1()
            .border_color(alpha(p.text, 23));
        let arrow = |left: bool| {
            let enabled = if left {
                current > 0
            } else {
                current + 1 < total
            };
            self.small(
                if left { "prev-page" } else { "next-page" },
                if left { "上一页" } else { "下一页" },
                if left { "back" } else { "next" },
                p.bg,
                c,
            )
            .when(!enabled, |el| {
                el.opacity(0.3).tab_stop(false).cursor_default()
            })
            .on_click(c.listener(move |s, _, _, c| {
                if enabled {
                    s.turn_page(if left { current - 1 } else { current + 1 }, c)
                }
            }))
        };
        bar = bar.child(arrow(true));
        for button in buttons(current, total) {
            if let Some(index) = button {
                let on = index == current;
                bar = bar.child(
                    self.control(
                        format!("page-{index}"),
                        format!("第 {} 页", index + 1),
                        if on { p.tint } else { p.bg },
                        p.hover,
                        c,
                    )
                    .size(px(30.))
                    .justify_center()
                    .rounded(px(7.))
                    .flex_none()
                    .child(
                        title(
                            (index + 1).to_string(),
                            13.,
                            if on { p.gold } else { p.muted },
                        )
                        .font_family("Segoe UI"),
                    )
                    .on_click(c.listener(move |s, _, _, c| {
                        if !on {
                            s.turn_page(index, c)
                        }
                    })),
                );
            } else {
                bar = bar.child(center().w(px(25.)).child(text("…", 13., p.faint)))
            }
        }
        bar.child(arrow(false))
    }

    pub fn filter_menu(&self, c: &Context<Self>) -> Div {
        let p = self.palette();
        let slot = self.filter_slot();
        let is_cloud = self.page == Page::Discover;
        let filter = self.resource_filter();
        let mut tags = BTreeSet::new();
        for item in self
            .resource_items()
            .unwrap_or_default()
            .iter()
            .filter(|i| i.kind == self.category())
        {
            tags.extend(item.tags.iter().cloned());
            if item.is_new {
                tags.insert(NEW.to_string());
            }
        }
        let mut menu = col()
            .w(px(227.))
            .max_h(relative(0.69))
            .bg(rgb(p.card))
            .p(px(9.))
            .occlude()
            .border_1()
            .border_color(alpha(p.text, 37))
            .rounded(px(12.))
            .shadow_lg()
            .child(
                row()
                    .px(px(10.))
                    .h(px(35.))
                    .child(title("筛选", 14., p.text))
                    .child(gap())
                    .when(filter.on(), |r| {
                        r.child(
                            self.control("reset-filters", "全部显示", p.card, p.hover, c)
                                .child(text("全部显示", 12.5, p.gold))
                                .on_click(c.listener(|s, _, _, c| s.reset_filter(c))),
                        )
                    }),
            );
        let states = if is_cloud {
            &["全部", "已安装", "未安装", "新发布"][..]
        } else {
            &["全部", "已启用", "未启用"][..]
        };
        for (index, label) in states.iter().copied().enumerate() {
            let selected = filter.state == index;
            menu = menu.child(
                self.control(
                    format!("filter-state-{index}"),
                    label,
                    if selected { p.tint } else { p.card },
                    p.hover,
                    c,
                )
                .w_full()
                .h(px(34.))
                .px(px(11.))
                .gap(px(10.))
                .flex_none()
                .child(
                    center()
                        .w(px(15.))
                        .when(selected, |d| d.child(icon("check", 15., p.gold))),
                )
                .child(text(label, 13., if selected { p.gold } else { p.text }))
                .on_click(c.listener(move |s, _, w, c| {
                    let f = &mut s.resources.filters[slot];
                    f.state = index;
                    if index == 3 {
                        f.hidden.remove(NEW);
                    }
                    s.turn_page(0, c);
                    s.dismiss(w, c);
                })),
            );
        }
        if !tags.is_empty() {
            menu = menu
                .child(line(p).my(px(7.)))
                .child(text("标签筛选", 12., p.faint).mx(px(11.)).my(px(4.)));
            let mut rows = col().id("filter-tags").overflow_y_scroll().min_h_0();
            for tag in tags {
                let on = !filter.hidden.contains(&tag);
                rows = rows.child(
                    self.control(format!("filter-tag-{tag}"), tag.clone(), p.card, p.hover, c)
                        .h(px(34.))
                        .px(px(10.))
                        .gap(px(9.))
                        .flex_none()
                        .child(
                            center()
                                .size(px(16.))
                                .rounded(px(4.))
                                .border_1()
                                .border_color(alpha(p.text, 57))
                                .when(on, |d| d.bg(rgb(p.fill)).child(icon("check", 12., p.ink))),
                        )
                        .child(dot(if tag == NEW { 0x48cf69 } else { p.gold }))
                        .child(text(tag.clone(), 13., if on { p.text } else { p.faint }).truncate())
                        .on_click(c.listener(move |s, _, _, c| {
                            let f = &mut s.resources.filters[slot];
                            if !f.hidden.remove(&tag) {
                                f.hidden.insert(tag.clone());
                            }
                            s.turn_page(0, c)
                        })),
                );
            }
            menu = menu.child(rows);
        }
        let t = self.overlay.sample(self.now);
        let right = if self.resources.narrow {
            26. + 142.
        } else {
            40. + 188.
        } + if is_cloud { 39. } else { 103. };
        absolute()
            .flex()
            .justify_end()
            .items_start()
            .pt(px(96.))
            .pr(px(right))
            .opacity(t)
            .child(
                absolute()
                    .id("close-filter")
                    .occlude()
                    .on_click(c.listener(|s, _, w, c| s.dismiss(w, c))),
            )
            .child(menu.relative().top(px(-5. * (1. - t))))
    }
}

// The original badge has a three-second period: six keyframes followed by a rest.
fn pulse(time: f32) -> (f32, f32, f32) {
    let steps = [
        (0., 1., 0.),
        (-8., 1.1, 0.52),
        (8., 1.18, 1.),
        (-5., 1.12, 0.48),
        (3., 1.04, 0.17),
        (0., 1., 0.),
    ];
    let x = (time / 0.24).clamp(0., 5.);
    let i = (x as usize).min(4);
    let t = x - i as f32;
    let ease = t * t * (3. - 2. * t);
    let a = steps[i];
    let b = steps[i + 1];
    (
        a.0 + (b.0 - a.0) * ease,
        a.1 + (b.1 - a.1) * ease,
        a.2 + (b.2 - a.2) * ease,
    )
}

#[derive(Default)]
pub struct NewBadge {
    running: bool,
    start: Option<Instant>,
    wake: Option<Task<()>>,
}
impl NewBadge {
    fn set_running(&mut self, on: bool, c: &mut Context<Self>) {
        self.running = on;
        self.start = on.then(Instant::now);
        self.wake = None;
        c.notify();
    }
}

impl Render for NewBadge {
    fn render(&mut self, w: &mut Window, c: &mut Context<Self>) -> impl IntoElement {
        let elapsed = self.start.map_or(2., |v| v.elapsed().as_secs_f32() % 3.);
        if self.running {
            if elapsed < 1.2 {
                w.request_animation_frame()
            } else if self.wake.is_none() {
                self.wake = Some(c.spawn(async move |this, c| {
                    c.background_executor()
                        .timer(Duration::from_secs_f32(3. - elapsed + 0.001))
                        .await;
                    let _ = this.update(c, |s, c| {
                        s.wake = None;
                        c.notify()
                    });
                }));
            }
        }
        let (angle, scale, heat) = pulse(elapsed);
        let light = Theme::global(c).mode == ThemeMode::Light;
        let ink = mix(
            if light { 0x10872b } else { 0x56e240 },
            if light { 0x0a5123 } else { 0xffffff },
            heat,
        );
        let fill = if light { 0x5fcf69 } else { 0x32db16 };
        let lean = angle.to_radians().sin();
        center().w(px(59.)).h(px(21.)).flex_none().relative().child(
            center()
                .relative()
                .top(px(-2.6 * heat))
                .w(px(51. * scale))
                .h(px(17.5 * scale))
                .bg(alpha(fill, (35. + 110. * heat) as u8))
                .rounded_full()
                .border_1()
                .border_color(alpha(
                    if light { 0x1da343 } else { 0x64ff44 },
                    (102. + 153. * heat) as u8,
                ))
                .children(["新", "发", "布"].into_iter().enumerate().map(|(i, ch)| {
                    title(ch, 10.5 * scale, ink)
                        .relative()
                        .top(px((i as f32 - 1.) * lean * 10.5 * scale))
                        .line_height(px(14. * scale))
                        .whitespace_nowrap()
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Filter, Item, buttons, page_count, pulse};
    #[test]
    fn pages_cover_boundaries() {
        for (n, p) in [(0, 1), (1, 1), (5, 1), (6, 2), (28, 6), (71, 15)] {
            assert_eq!(page_count(n), p)
        }
        for n in 1..35 {
            for i in 0..n {
                let buttons = buttons(i, n);
                let pages: Vec<_> = buttons.iter().flatten().copied().collect();
                assert!(pages.contains(&i));
                assert_eq!(pages.first(), Some(&0));
                assert_eq!(pages.last(), Some(&(n - 1)));
                assert!(pages.windows(2).all(|w| w[0] < w[1]));
                assert!(buttons.len() <= 7);
            }
        }
    }
    #[test]
    fn status_and_tag_filters_compose() {
        let item = Item {
            is_new: true,
            tags: vec!["工具".to_string()],
            ..Default::default()
        };
        let mut f = Filter {
            state: 2,
            ..Default::default()
        };
        assert!(!f.allows(&item, true));
        assert!(f.allows(&item, false));
        f.hidden.insert("工具".into());
        assert!(!f.allows(&item, false));
        assert!(item.matches("新发布") && item.matches("工具"));
    }
    #[test]
    fn badge_rests_between_pulses() {
        assert_eq!(pulse(0.), (0., 1., 0.));
        assert_eq!(pulse(0.48), (8., 1.18, 1.));
        assert_eq!(pulse(1.2), pulse(2.99));
    }
}
