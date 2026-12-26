//! Opt-in scene capture with the actual GPUI platform renderer. No desktop scraping.
use super::*;
use std::path::PathBuf;

pub(super) fn headless() -> bool {
    std::env::var_os("FAUST_PREVIEW_DIR").is_some()
        && std::env::var_os("FAUST_PREVIEW_SHOW").is_none()
        // Keyboard dispatch and focus traversal require an active GPUI window.
        && std::env::var_os("FAUST_INTERACTION_TEST").is_none()
}

pub(super) fn set_size(size: &mut Size<Pixels>) {
    if let Ok(value) = std::env::var("FAUST_PREVIEW_SIZE")
        && let Some((w, h)) = value.split_once('x')
        && let (Ok(w), Ok(h)) = (w.parse::<f32>(), h.parse::<f32>())
    {
        size.width = px(w.clamp(820., 1920.));
        size.height = px(h.clamp(560., 1080.));
    }
}

pub(super) fn start(window: &Window, cx: &mut Context<Launcher>) {
    let Some(path) = std::env::var_os("FAUST_PREVIEW_DIR") else {
        return;
    };
    let path = PathBuf::from(path);
    std::fs::create_dir_all(&path).expect("preview directory");
    cx.spawn_in(window, async move |this, cx| {
        if headless() {
            let _ = cx.update(|w, _| {
                let mut requested = size(px(1180.), px(740.));
                set_size(&mut requested);
                if w.viewport_size() != requested {
                    w.resize(requested)
                }
            });
            cx.background_executor()
                .timer(Duration::from_millis(160))
                .await;
            let _ = cx.update(|w, c| {
                w.draw(c).clear(c);
                eprintln!("Preview size {:?}", w.viewport_size())
            });
        }
        if std::env::var_os("FAUST_INTERACTION_TEST").is_some() {
            let result = interaction::run(&this, cx, &path).await;
            let report = match result {
                Ok(()) => "PASS".to_string(),
                Err(e) => format!("FAIL {e:#}"),
            };
            eprintln!("{report}");
            std::fs::write(path.join("interaction.txt"), report).unwrap();
            let _ = cx.update(|w, _| w.remove_window());
            return;
        }
        let mut player = None;
        for scene in [
            "home",
            "visitor",
            "visitor-bottom",
            "visitor-top",
            "player",
            "expanded",
            "finder",
            "search",
            "hit",
            "terminal",
            "left",
            "right",
            "quick",
            "path",
            "settings",
            "appearance",
            "library",
            "discover",
            "filter",
            "nextpage",
            "mods",
            "inbox",
            "achievements",
            "tools",
            "shortcuts",
            "skins",
            "user",
            "about",
            "light",
        ] {
            if let Ok(only) = std::env::var("FAUST_SCENES")
                && !only.split(',').any(|s| s == scene)
            {
                continue;
            }
            if matches!(scene, "discover" | "mods" | "inbox" | "filter" | "nextpage")
                && std::env::var_os("FAUST_PREVIEW_CATALOG").is_none()
            {
                continue;
            }
            if this
                .update_in(cx, |s, w, c| {
                    if let Some(original) = player.take() {
                        s.snapshot.player = original
                    }
                    s.dialog = None;
                    if !scene.starts_with("visitor") && scene != "home" {
                        s.companion.update(c, |m, c| m.sync(false, false, c));
                    }
                    if scene != "expanded" {
                        s.rail_override = None
                    }
                    if scene != "terminal" && s.log_open {
                        s.toggle_log(c)
                    }
                    if !matches!(
                        scene,
                        "hit"
                            | "settings"
                            | "library"
                            | "discover"
                            | "filter"
                            | "nextpage"
                            | "mods"
                            | "inbox"
                            | "achievements"
                            | "tools"
                            | "shortcuts"
                            | "skins"
                            | "user"
                            | "about"
                    ) {
                        s.navigate(Page::Home, w, c);
                    }
                    s.dismissing = false;
                    match scene {
                        "home" => s.navigate(Page::Home, w, c),
                        "visitor" | "visitor-bottom" | "visitor-top" => {
                            let edge = match scene {
                                "visitor" => companion::Edge::Right,
                                "visitor-top" => companion::Edge::Top,
                                _ => companion::Edge::Bottom,
                            };
                            s.companion.update(c, |m, c| {
                                m.sync(true, true, c);
                                m.visit(edge, c)
                            });
                        }
                        "player" => {
                            player = Some(std::mem::replace(
                                &mut s.snapshot.player,
                                Player {
                                    level: Some(12),
                                    stamina: Some(63),
                                    maximum: Some(88),
                                    ..Default::default()
                                },
                            ));
                        }
                        "expanded" => s.rail_override = Some(false),
                        "finder" => s.quick_search(w, c),
                        "search" => {
                            s.quick_search(w, c);
                            s.finder.example("汉化", w, c);
                        }
                        "hit" => {
                            s.quick_search(w, c);
                            s.finder.example("汉化", w, c);
                            s.choose_result(0, w, c);
                        }
                        "terminal" => {
                            s.navigate(Page::Home, w, c);
                            s.toggle_log(c)
                        }
                        "left" | "right" => {
                            if s.log_open {
                                s.toggle_log(c);
                            }
                            let sign = if scene == "left" { -1. } else { 1. };
                            s.scene
                                .update(c, |scene, c| scene.aim([sign, sign * 0.6], c));
                        }
                        "quick" => s.present(Dialog::Quick, w, c),
                        "path" => s.present(Dialog::Path, w, c),
                        "settings" => {
                            s.navigate(Page::Settings, w, c);
                            s.change_content(w, c)
                        }
                        "appearance" => {
                            s.navigate(Page::Settings, w, c);
                            s.tab = 4;
                            s.change_content(w, c)
                        }
                        "library" => s.navigate(Page::Library, w, c),
                        "discover" => s.navigate(Page::Discover, w, c),
                        "filter" => {
                            s.navigate(Page::Discover, w, c);
                            s.present(Dialog::Filter, w, c)
                        }
                        "nextpage" => {
                            s.navigate(Page::Discover, w, c);
                            s.turn_page(1, c)
                        }
                        "mods" => {
                            s.page = Page::Discover;
                            s.tab = 1;
                            s.change_content(w, c);
                            s.load_page(false, c)
                        }
                        "inbox" => s.navigate(Page::Inbox, w, c),
                        "achievements" => s.navigate(Page::Achievements, w, c),
                        "tools" => s.navigate(Page::Tools, w, c),
                        "shortcuts" => s.navigate(Page::Shortcuts, w, c),
                        "skins" => s.navigate(Page::Skins, w, c),
                        "user" => s.navigate(Page::User, w, c),
                        "about" => s.navigate(Page::About, w, c),
                        "light" => {
                            s.snapshot.options.light = true;
                            s.theme(w, c);
                            s.navigate(Page::Home, w, c);
                        }
                        _ => {}
                    }
                    c.notify();
                })
                .is_err()
            {
                return;
            }
            let _ = cx.update(|w, c| w.draw(c).clear(c));
            if matches!(scene, "discover" | "mods" | "inbox" | "achievements") {
                for _ in 0..500 {
                    if this
                        .update_in(cx, |s, _, _| s.pending.is_none())
                        .unwrap_or(true)
                    {
                        break;
                    }
                    cx.background_executor()
                        .timer(Duration::from_millis(100))
                        .await;
                }
            }
            cx.background_executor()
                .timer(Duration::from_millis(if scene.starts_with("visitor") {
                    1310
                } else if scene == "home" || scene == "achievements" {
                    950
                } else {
                    510
                }))
                .await;
            let _ = cx.update(|w, c| w.draw(c).clear(c));
            if matches!(scene, "discover" | "mods" | "nextpage") {
                for _ in 0..160 {
                    if this
                        .update_in(cx, |s, _, _| !s.resources.waiting())
                        .unwrap_or(true)
                    {
                        break;
                    }
                    cx.background_executor()
                        .timer(Duration::from_millis(100))
                        .await;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(490))
                    .await;
            }
            let _ = cx.update(|w, c| w.draw(c).clear(c));
            cx.background_executor()
                .timer(Duration::from_millis(170))
                .await;
            let _ = cx.update(|w, c| w.draw(c).clear(c));
            let dest = path.join(format!("{scene}.png"));
            let frame = cx
                .update(|window, _| window.render_to_image())
                .expect("preview window")
                .expect("GPUI render");
            frame.save(&dest).expect("write preview");
            eprintln!("Captured {}", dest.display());
        }
        let _ = cx.update(|window, _| window.remove_window());
    })
    .detach();
}
