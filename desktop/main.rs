#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod backend;
mod clock;
mod companion;
mod controller;
mod dialogs;
mod finder;
mod home;
#[cfg(feature = "preview")]
mod interaction;
mod model;
mod motion;
mod pages;
mod platform;
#[cfg(feature = "preview")]
mod preview;
mod profile;
mod resources;
mod scene;
mod shell;
mod style;
mod terminal;
mod widgets;
mod workbench;

use backend::{Backend, Response};
use gpui::{prelude::*, *};
use gpui_component::{
    Root, Theme, ThemeMode,
    input::{InputEvent, InputState},
};
use model::*;
use motion::Tween;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use style::*;

const CLIENT_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

struct Toast {
    message: String,
    error: bool,
    start: Instant,
    duration: Duration,
}

struct Launcher {
    scene: Entity<scene::Scene>,
    companion: Entity<companion::Companion>,
    clock: Entity<clock::Clock>,
    logs: std::collections::VecDeque<String>,
    log_open: bool,
    log_motion: Tween,
    log_scroll: ScrollHandle,
    recommendation: Option<Item>,
    backend: Backend,
    generation: u64,
    serial: u64,
    pending: Option<Pending>,
    // Only the most recent page still needs loading after a serialized backend task.
    deferred_refresh: Option<bool>,
    snapshot: Snapshot,
    online: bool,
    loaded: bool,
    page: Page,
    tab: usize,
    query: String,
    resources: resources::Resources,
    finder: finder::Finder,
    manual: Vec<Item>,
    translation: Translation,
    filter: Entity<InputState>,
    colors: [Entity<InputState>; 3],
    edit_scroll: ScrollHandle,
    fonts: Value,
    prescript: String,
    catalog: [Option<Vec<Item>>; 2],
    achievements: Option<Vec<Achievement>>,
    notices: Vec<Notice>,
    problem: Option<(Page, String)>,
    toast: Option<Toast>,
    dialog: Option<Dialog>,
    dialog_error: String,
    dismissing: bool,
    closing: bool,
    hidden: bool,
    focus: FocusHandle,
    modal_focus: FocusHandle,
    uid: Entity<InputState>,
    search: Entity<InputState>,
    edit: Entity<InputState>,
    surface: Tween,
    route: Tween,
    overlay: Tween,
    sidebar: Tween,
    compact: bool,
    rail_override: Option<bool>,
    hover: HashMap<SharedString, Tween>,
    switches: HashMap<String, Tween>,
    now: Instant,
    scroll: ScrollHandle,
    #[cfg(feature = "preview")]
    preview_started: bool,
}

impl Launcher {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (backend, rx) = Backend::new();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let finder = finder::Finder::new(window, cx);
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("搜索"));
        let colors = ["#5DA1FF", "#EDA971", "2"]
            .map(|value| cx.new(|cx| InputState::new(window, cx).default_value(value)));
        cx.subscribe_in(&filter, window, |s, _, evt: &InputEvent, _, c| {
            if matches!(evt, InputEvent::PressEnter { .. }) {
                s.search_editor(c)
            }
            if matches!(evt, InputEvent::Change) && s.translation.file.is_empty() {
                s.edit_scroll.set_offset(point(px(0.), px(0.)));
                c.notify()
            }
        })
        .detach();
        let uid = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("启动器 ID")
                .masked(true)
        });
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索"));
        let edit = cx.new(|cx| InputState::new(window, cx));
        cx.subscribe_in(&uid, window, |this, _, evt: &InputEvent, _, cx| match evt {
            InputEvent::PressEnter { .. } if matches!(this.dialog, Some(Dialog::Account)) => {
                this.submit_login(cx)
            }
            InputEvent::Change if !this.dialog_error.is_empty() && this.online => {
                this.dialog_error.clear();
                cx.notify()
            }
            _ => {}
        })
        .detach();
        cx.subscribe_in(&search, window, |this, state, evt: &InputEvent, _, cx| {
            if matches!(evt, InputEvent::Change) {
                this.query = state.read(cx).value().trim().to_lowercase();
                this.resources.page = 0;
                this.scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(
            &edit,
            window,
            |this, _, evt: &InputEvent, window, cx| match evt {
                InputEvent::PressEnter { .. } => this.submit_edit(window, cx),
                InputEvent::Change if !this.dialog_error.is_empty() => {
                    this.dialog_error.clear();
                    cx.notify()
                }
                _ => {}
            },
        )
        .detach();
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |this, cx| this.close(window, cx)).is_err()
        });
        let compact = f32::from(window.viewport_size().width) < 992.;
        let scene = cx.new(scene::Scene::new);
        cx.observe_window_activation(window, |s, w, c| {
            if !w.is_window_active() {
                s.scene.update(c, |layer, c| layer.aim([0., 0.], c));
            } else if s.hidden {
                s.reveal(w, c)
            }
        })
        .detach();
        let mut this = Self {
            clock: cx.new(clock::Clock::new),
            companion: cx.new(companion::Companion::new),
            scene,
            logs: Default::default(),
            log_open: false,
            log_motion: Tween::at(0.),
            log_scroll: ScrollHandle::new(),
            recommendation: None,
            backend,
            generation: 1,
            serial: 0,
            pending: None,
            deferred_refresh: None,
            snapshot: Snapshot::default(),
            online: true,
            loaded: false,
            page: Page::Home,
            tab: 0,
            query: String::new(),
            resources: resources::Resources::new(cx),
            finder,
            manual: vec![],
            fonts: Value::Null,
            translation: Default::default(),
            prescript: String::new(),
            filter,
            colors,
            edit_scroll: ScrollHandle::new(),
            catalog: [None, None],
            achievements: None,
            notices: Vec::new(),
            problem: None,
            toast: None,
            dialog: None,
            dialog_error: String::new(),
            dismissing: false,
            hidden: false,
            closing: false,
            focus,
            modal_focus: cx.focus_handle(),
            uid,
            search,
            edit,
            surface: Tween::enter(260, false),
            route: Tween::at(1.),
            overlay: Tween::at(0.),
            sidebar: Tween::at(if compact { 0. } else { 1. }),
            compact,
            rail_override: None,
            hover: HashMap::new(),
            switches: HashMap::new(),
            now: Instant::now(),
            scroll: ScrollHandle::new(),
            #[cfg(feature = "preview")]
            preview_started: false,
        };
        cx.spawn(async move |view, cx| {
            loop {
                use chrono::Timelike;
                let now = chrono::Local::now();
                cx.background_executor()
                    .timer(Duration::from_millis(
                        60_020
                            - u64::from(now.second()) * 1000
                            - u64::from(now.nanosecond() / 1_000_000),
                    ))
                    .await;
                if view
                    .update(cx, |s, c| {
                        if !s.hidden && s.snapshot.player.stamina.is_some() {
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
        this.listen(rx, window, cx);
        this.request("snapshot", json!({}), "正在读取本地配置", cx);
        this
    }

    fn palette(&self) -> Palette {
        let mut p = if self.snapshot.options.light {
            DAY
        } else {
            NIGHT
        };
        let tint = self
            .snapshot
            .skins
            .iter()
            .find(|s| s.id == self.snapshot.skin)
            .and_then(|s| u32::from_str_radix(s.color.trim_start_matches('#'), 16).ok())
            .filter(|&c| c != 0xffffff)
            .unwrap_or(0x659cfe);
        p.gold = if self.snapshot.options.light {
            mix(tint, 0x002047, 0.48)
        } else {
            mix(tint, 0xffffff, 0.26)
        };
        p.fill = mix(tint, 0x1960ec, 0.5);
        p.ink = 0xffffff;
        p.tint = mix(
            p.rail,
            tint,
            if self.snapshot.options.light {
                0.12
            } else {
                0.24
            },
        );
        p
    }
    fn reduced(&self) -> bool {
        self.snapshot.options.reduce_motion
    }
    fn theme(&self, window: &mut Window, cx: &mut Context<Self>) {
        let light = self.snapshot.options.light;
        Theme::change(
            if light {
                ThemeMode::Light
            } else {
                ThemeMode::Dark
            },
            Some(window),
            cx,
        );
    }
}

fn main() {
    match backend::legacy_mode() {
        Ok(Some(code)) => std::process::exit(code),
        Err(error) => {
            eprintln!("{error:#}");
            std::process::exit(1)
        }
        Ok(None) => {}
    }
    let Some(_instance) = platform::instance() else {
        return;
    };
    gpui_platform::application().with_assets(Art).run(|cx| {
        gpui_component::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let mut initial = size(px(1180.), px(740.));
        if let Some(display) = cx.primary_display() {
            let full = display.bounds().size;
            initial.width = initial.width.min((full.width - px(36.)).max(px(820.)));
            initial.height = initial.height.min((full.height - px(84.)).max(px(560.)));
        }
        #[cfg(feature = "preview")]
        preview::set_size(&mut initial);
        let bounds = Bounds::centered(None, initial, cx);
        cx.open_window(
            WindowOptions {
                #[cfg(feature = "preview")]
                show: !preview::headless(),
                #[cfg(feature = "preview")]
                focus: !preview::headless(),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(820.), px(560.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("FaustLauncher".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(|cx| Launcher::new(window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .detach_and_log_err(cx);
        #[cfg(feature = "preview")]
        if preview::headless() {
            return;
        }
        cx.activate(true);
    });
}
