//! In-process GPUI smoke test using real hit testing and key dispatch.
//! Only compiled with the opt-in preview feature. Never sends system input.
use super::*;
use std::path::Path;

fn key(cx: &mut AsyncWindowContext, key: &'static str) -> anyhow::Result<()> {
    cx.update(|w, c| {
        w.dispatch_event(
            PlatformInput::KeyDown(KeyDownEvent {
                keystroke: Keystroke::parse(key).unwrap(),
                is_held: false,
                prefer_character_input: false,
            }),
            c,
        );
    })
}

fn click(cx: &mut AsyncWindowContext, x: f32, y: f32) -> anyhow::Result<()> {
    cx.update(|w, c| {
        let position = point(px(x), px(y));
        w.simulate_mouse_move(position, c);
        w.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..Default::default()
            }),
            c,
        );
        w.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..Default::default()
            }),
            c,
        );
    })
}
async fn settle(cx: &AsyncWindowContext, ms: u64) {
    cx.background_executor()
        .timer(Duration::from_millis(ms))
        .await;
}

async fn check(
    this: &WeakEntity<Launcher>,
    cx: &mut AsyncWindowContext,
    expected: Page,
    dialog: Option<&str>,
) -> anyhow::Result<()> {
    settle(cx, 330).await;
    this.update_in(cx, |s, _, _| {
        let name = match s.dialog {
            None => None,
            Some(Dialog::Search) => Some("search"),
            Some(Dialog::Quick) => Some("quick"),
            Some(Dialog::Notes) => Some("notes"),
            Some(Dialog::Path) => Some("path"),
            Some(Dialog::Filter) => Some("filter"),
            Some(Dialog::Resource(..)) => Some("resource"),
            _ => Some("other"),
        };
        anyhow::ensure!(
            s.page == expected && name == dialog,
            "Expected {expected:?}/{dialog:?}, got {:?}/{name:?}",
            s.page
        );
        eprintln!("OK {:?} {:?}", s.page, name);
        Ok(())
    })?
}

pub(super) async fn run(
    this: &WeakEntity<Launcher>,
    cx: &mut AsyncWindowContext,
    path: &Path,
) -> anyhow::Result<()> {
    let size = cx.update(|w, _| w.viewport_size())?;
    anyhow::ensure!(
        size.width == px(1180.) && size.height == px(740.),
        "Smoke test requires 1180 × 740."
    );
    settle(cx, 850).await;
    check(this, cx, Page::Home, None).await?;
    click(cx, 83., 94.)?;
    check(this, cx, Page::Home, Some("search")).await?;
    key(cx, "escape")?;
    check(this, cx, Page::Home, None).await?;
    key(cx, "ctrl-k")?;
    check(this, cx, Page::Home, Some("search")).await?;
    this.update_in(cx, |s, w, c| s.finder.example("汉化", w, c))?;
    settle(cx, 130).await;
    key(cx, "enter")?;
    check(this, cx, Page::Settings, None).await?;
    anyhow::ensure!(
        this.update_in(cx, |s, _, _| s.query.contains("汉化"))?,
        "Settings query was lost"
    );
    key(cx, "escape")?;
    check(this, cx, Page::Settings, None).await?;
    click(cx, 82., 144.)?;
    check(this, cx, Page::Home, None).await?;
    click(cx, 1030., 22.)?;
    check(this, cx, Page::Home, Some("quick")).await?;
    for direction in ["tab", "shift-tab"] {
        for _ in 0..12 {
            key(cx, direction)?;
            anyhow::ensure!(
                this.update_in(cx, |s, w, c| s.modal_focus.contains_focused(w, c))?,
                "Focus escaped quick settings while pressing {direction}"
            );
        }
    }
    click(cx, 950., 453.)?;
    check(this, cx, Page::Home, None).await?;
    // Simulate several routes during an in-flight read within one UI frame.
    this.update_in(cx, |s, w, c| {
        s.request("snapshot", json!({}), "读取本地配置", c);
        s.navigate(Page::Library, w, c);
        s.navigate(Page::Settings, w, c);
        s.navigate(Page::Achievements, w, c);
    })?;
    for _ in 0..100 {
        settle(cx, 35).await;
        if this.update_in(cx, |s, _, _| s.pending.is_none())? {
            break;
        }
    }
    anyhow::ensure!(
        this.update_in(cx, |s, _, _| s.achievements.is_some()
            && s.deferred_refresh.is_none())?,
        "Last page was not loaded"
    );
    check(this, cx, Page::Achievements, None).await?;
    click(cx, 75., 211.)?;
    check(this, cx, Page::Library, None).await?;
    click(cx, 92., 669.)?;
    check(this, cx, Page::User, None).await?;
    click(cx, 34., 711.)?;
    check(this, cx, Page::Settings, None).await?;
    click(cx, 68., 711.)?;
    check(this, cx, Page::About, None).await?;
    click(cx, 199., 710.)?;
    settle(cx, 380).await;
    anyhow::ensure!(
        this.update_in(cx, |s, _, _| s.compact)?,
        "Sidebar did not contract"
    );
    key(cx, "ctrl-b")?;
    settle(cx, 380).await;
    anyhow::ensure!(
        !this.update_in(cx, |s, _, _| s.compact)?,
        "Sidebar did not expand"
    );
    key(cx, "ctrl-l")?;
    settle(cx, 280).await;
    anyhow::ensure!(
        this.update_in(cx, |s, _, _| s.log_open)?,
        "Terminal did not open"
    );
    key(cx, "escape")?;
    key(cx, "ctrl-1")?;
    check(this, cx, Page::Home, None).await?;
    for x in [351., 520.] {
        if !this.update_in(cx, |s, _, _| s.snapshot.game.ready)? {
            click(cx, x, 205.)?;
            check(this, cx, Page::Home, Some("path")).await?;
            key(cx, "escape")?;
            check(this, cx, Page::Home, None).await?;
        }
    }
    if this.update_in(cx, |s, _, c| {
        s.snapshot.enabled("char_enabled") && s.companion.read(c).has_art()
    })? {
        this.update_in(cx, |s, _, c| {
            s.companion
                .update(c, |m, c| m.visit(companion::Edge::Right, c))
        })?;
        settle(cx, 1050).await;
        let before = this.update_in(cx, |s, _, c| s.companion.read(c).dialogue().to_string())?;
        anyhow::ensure!(
            !before.is_empty(),
            "No original character greeting was shown"
        );
        click(cx, 1006., 468.)?;
        settle(cx, 300).await;
        anyhow::ensure!(
            this.update_in(cx, |s, _, c| s.companion.read(c).dialogue() != before)?,
            "The speech bubble did not advance"
        );
        click(cx, 1105., 481.)?;
        settle(cx, 420).await;
        anyhow::ensure!(
            !this.update_in(cx, |s, _, c| s.companion.read(c).visible())?,
            "The character did not retract"
        );
        eprintln!("OK character greeting, next line and dismissal");
    }
    if std::env::var_os("FAUST_PREVIEW_CATALOG").is_some() {
        click(cx, 90., 254.)?;
        for _ in 0..475 {
            settle(cx, 100).await;
            if this.update_in(cx, |s, _, _| s.pending.is_none())? {
                break;
            }
        }
        check(this, cx, Page::Discover, None).await?;
        anyhow::ensure!(
            this.update_in(cx, |s, _, _| s.matching_resources().len() > 5)?,
            "Cloud catalog missing"
        );
        click(cx, 830., 673.)?;
        settle(cx, 230).await;
        anyhow::ensure!(
            this.update_in(cx, |s, _, _| s.resources.page == 1)?,
            "Pager did not advance"
        );
        key(cx, "pageup")?;
        settle(cx, 220).await;
        anyhow::ensure!(
            this.update_in(cx, |s, _, _| s.resources.page == 0)?,
            "PageUp did not return to page 1"
        );
        click(cx, 891., 73.)?;
        check(this, cx, Page::Discover, Some("filter")).await?;
        click(cx, 780., 257.)?;
        check(this, cx, Page::Discover, None).await?;
        anyhow::ensure!(
            this.update_in(cx, |s, _, _| s.resource_filter().state == 3
                && s.matching_resources().iter().all(|i| i.is_new))?,
            "Release filter was not applied"
        );
        click(cx, 891., 73.)?;
        check(this, cx, Page::Discover, Some("filter")).await?;
        click(cx, 757., 157.)?;
        check(this, cx, Page::Discover, None).await?;
        click(cx, 1082., 154.)?;
        check(this, cx, Page::Discover, Some("resource")).await?;
        key(cx, "escape")?;
        check(this, cx, Page::Discover, None).await?;
        key(cx, "pagedown")?;
        settle(cx, 240).await;
        this.update_in(cx, |s, w, c| {
            s.search
                .update(c, |input, c| input.replace_all("镜像".to_string(), w, c))
        })?;
        settle(cx, 280).await;
        anyhow::ensure!(
            this.update_in(cx, |s, _, _| s.resources.page == 0
                && s.query == "镜像"
                && s.matching_resources().iter().all(|i| i.matches("镜像")))?,
            "Query did not reset pagination"
        );
        key(cx, "escape")?;
        click(cx, 471., 69.)?;
        settle(cx, 300).await;
        anyhow::ensure!(
            this.update_in(cx, |s, _, _| s.page == Page::Discover
                && s.tab == 1
                && s.resources.page == 0
                && s.query.is_empty())?,
            "Tab did not reset query/page"
        );
        for _ in 0..500 {
            if this.update_in(cx, |s, _, _| s.pending.is_none())? {
                break;
            }
            settle(cx, 100).await;
        }
        anyhow::ensure!(
            this.update_in(cx, |s, _, _| s.catalog[1]
                .as_ref()
                .is_some_and(|items| !items.is_empty()))?,
            "Mod catalog missing"
        );
        key(cx, "ctrl-1")?;
        check(this, cx, Page::Home, None).await?;
        eprintln!("OK catalog pagination, filter, resource details, search and tab reset");
    }
    // Exercise both directions of parallax through normal window events.
    for (x, name) in [(240., "pointer-left"), (1160., "pointer-right")] {
        cx.update(|w, c| w.simulate_mouse_move(point(px(x), px(320.)), c))?;
        settle(cx, 510).await;
        cx.update(|w, _| w.render_to_image())??
            .save(path.join(format!("{name}.png")))?;
    }
    Ok(())
}
