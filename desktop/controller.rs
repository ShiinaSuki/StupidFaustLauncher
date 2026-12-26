use super::*;

impl Launcher {
    pub(super) fn listen(
        &self,
        rx: async_channel::Receiver<anyhow::Result<Response>>,
        window: &Window,
        cx: &Context<Self>,
    ) {
        let generation = self.generation;
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(response) = rx.recv().await {
                if this
                    .update_in(cx, |this, window, cx| {
                        if generation != this.generation {
                            return;
                        }
                        match response {
                            Ok(message) => this.receive(message, window, cx),
                            Err(err) => {
                                this.pending = None;
                                this.deferred_refresh = None;
                                this.online = false;
                                if this.hidden {
                                    this.reveal(window, cx)
                                }
                                this.fail(format!("{err:#}"), cx);
                            }
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn reconnect(&mut self, window: &Window, cx: &mut Context<Self>) {
        let (backend, rx) = Backend::new();
        self.generation += 1;
        self.backend = backend;
        self.resources.clear_requests();
        self.listen(rx, window, cx);
        self.online = true;
        self.pending = None;
        self.deferred_refresh = Some(false);
        self.request("snapshot", json!({}), "重新连接", cx);
    }

    pub(super) fn request(
        &mut self,
        action: &'static str,
        args: Value,
        label: impl Into<String>,
        cx: &mut Context<Self>,
    ) {
        if self.pending.is_some() {
            self.notify("上一个操作尚未完成", false, cx);
            return;
        }
        if !self.online {
            self.fail("后台已断开，请重新连接。".into(), cx);
            return;
        }
        self.serial += 1;
        self.dialog_error.clear();
        let label = label.into();
        if action != "options" {
            self.log(label.clone());
        }
        match self.backend.send(self.serial, action, args) {
            Ok(()) => {
                self.pending = Some(Pending {
                    id: self.serial,
                    action,
                    tab: self.tab,
                    label,
                    cancelling: false,
                    percent: None,
                })
            }
            Err(e) => {
                self.online = false;
                self.fail(e.to_string(), cx)
            }
        }
        cx.notify();
    }

    pub(super) fn cancel(&mut self, cx: &mut Context<Self>) {
        if let Some(job) = self.pending.as_mut()
            && job.cancellable()
            && !job.cancelling
        {
            self.serial += 1;
            if self
                .backend
                .send(self.serial, "cancel", json!({"id":job.id}))
                .is_ok()
            {
                job.cancelling = true;
                job.label = "正在取消，请稍候".into();
                cx.notify();
            }
        }
    }

    fn receive(&mut self, msg: Response, window: &mut Window, cx: &mut Context<Self>) {
        if msg.event == "icon" {
            if self.resources.receive(&msg.data) {
                cx.notify()
            }
            return;
        }
        if msg.event == "icons_queued" {
            return;
        }
        if msg.event == "tray" {
            if msg.data == "quit" {
                window.remove_window()
            } else {
                self.reveal(window, cx)
            }
            return;
        }
        let Some(job) = self.pending.as_mut() else {
            return;
        };
        if msg.id != job.id && msg.id != 0 {
            return;
        }
        if msg.event == "progress" {
            if job.cancelling {
                return;
            }
            let text = msg.data["text"].as_str().unwrap_or("");
            let stage = match msg.data["step"].as_str().unwrap_or("") {
                "download" => "检查汉化包",
                "resource" => "检查资源",
                "mods" => "同步资源",
                "install" => "应用更新",
                "launch" => "准备启动",
                _ => "",
            };
            let label = if text.is_empty() { stage } else { text };
            let changed = !label.is_empty() && job.label != label;
            if changed {
                job.label = label.to_string();
                job.percent = None;
            }
            if let Some(percent) = msg.data["progress"].as_f64() {
                let next = Some((percent as f32).clamp(0., 100.));
                if next != job.percent {
                    job.percent = next;
                    cx.notify()
                }
            }
            if changed {
                self.log(label);
                cx.notify()
            }
            return;
        }
        let (action, tab) = (job.action, job.tab);
        self.pending = None;
        let result = if !msg.error.is_empty() {
            Err(anyhow::anyhow!(msg.error))
        } else {
            self.apply(action, tab, msg.data, window, cx)
        };
        if let Err(error) = result {
            self.log(error.to_string());
            if matches!(action, "catalog" | "achievements" | "library" | "notices") {
                let target = match action {
                    "catalog" => Page::Discover,
                    "achievements" => Page::Achievements,
                    "notices" => Page::Inbox,
                    _ => Page::Library,
                };
                if target == self.page && (action != "catalog" || tab == self.tab) {
                    self.problem = Some((target, error.to_string()));
                }
            } else {
                if action == "snapshot" && !self.loaded {
                    self.online = false
                }
                self.fail(error.to_string(), cx)
            }
        }
        if self.online
            && !self.closing
            && let Some(refresh) = self.deferred_refresh.take()
        {
            self.load_page(refresh, cx);
        }
        cx.notify();
    }

    fn apply(
        &mut self,
        action: &str,
        tab: usize,
        mut data: Value,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        match action {
            "tray" => self.depart(true, window, cx),
            "snapshot" | "login" => {
                self.snapshot = serde_json::from_value(data)?;
                let cast = std::mem::take(&mut self.snapshot.characters);
                self.companion
                    .update(cx, |s, c| s.configure(&self.snapshot, Some(cast), c));
                let source = self
                    .snapshot
                    .skins
                    .iter()
                    .find(|s| s.id == self.snapshot.skin && s.available)
                    .map(|skin| skin.image.clone())
                    .unwrap_or_default();
                let reduced = self.reduced();
                self.scene.update(cx, |scene, c| {
                    scene.focus(self.page == Page::Home, reduced, c);
                    scene.load(source, c)
                });
                self.log(format!(
                    "{} · {} 项本地资源",
                    self.snapshot.version,
                    self.snapshot.items.len()
                ));
                self.loaded = true;
                if action == "login" {
                    self.achievements = None;
                    self.notices.clear();
                    self.uid.update(cx, |s, c| s.set_value("", window, c));
                    self.dismiss(window, cx);
                    self.notify("已登录启动器账号", false, cx);
                    self.request("player", json!({"refresh":true}), "读取玩家资料", cx);
                }
                self.theme(window, cx);
                self.problem = None;
                #[cfg(feature = "preview")]
                if !self.preview_started {
                    self.preview_started = true;
                    preview::start(window, cx);
                }
            }
            "save" => {
                let settings: Vec<Field> = serde_json::from_value(data["settings"].take())?;
                for field in &settings {
                    if let Some(new) = field.value.as_bool()
                        && self.snapshot.enabled(&field.key) != new
                    {
                        self.track_switch(&field.key, new);
                    }
                    if field.key == "user_name" {
                        self.snapshot.account.name = field.label()
                    }
                }
                let changed = self.snapshot.enabled("enable_local_player")
                    != settings
                        .iter()
                        .find(|f| f.key == "enable_local_player")
                        .is_some_and(|f| f.value == true);
                self.snapshot.settings = settings;
                let cast = data
                    .get_mut("characters")
                    .map(|v| serde_json::from_value(v.take()))
                    .transpose()?;
                self.companion
                    .update(cx, |s, c| s.configure(&self.snapshot, cast, c));
                if changed {
                    self.request("player", json!({}), "读取玩家资料", cx)
                }
                self.snapshot.game = serde_json::from_value(data["game"].take())?;
                if matches!(self.dialog, Some(Dialog::Edit(_) | Dialog::Path)) {
                    self.dismiss(window, cx);
                    self.notify("设置已保存", false, cx);
                }
            }
            "options" => {
                let old = self.snapshot.options;
                self.snapshot.options = serde_json::from_value(data)?;
                let new = self.snapshot.options;
                if old.reduce_motion != new.reduce_motion {
                    self.companion
                        .update(cx, |s, c| s.configure(&self.snapshot, None, c));
                    self.scene.update(cx, |s, c| {
                        s.focus(self.page == Page::Home, new.reduce_motion, c)
                    });
                }
                for (key, before, after) in [
                    ("parallax", old.parallax, new.parallax),
                    ("light", old.light, new.light),
                    ("reduce_motion", old.reduce_motion, new.reduce_motion),
                ] {
                    if before != after {
                        self.track_switch(key, after)
                    }
                }
                if new.reduce_motion || !new.parallax {
                    self.scene.update(cx, |layer, c| layer.reset(c));
                }
                if old.light != new.light {
                    self.theme(window, cx)
                }
            }
            "locate" => {
                if matches!(self.dialog, Some(Dialog::Path)) {
                    let path = data["path"].as_str().unwrap_or("").to_owned();
                    self.edit
                        .update(cx, |state, cx| state.set_value(path, window, cx));
                }
            }
            "player" => {
                self.snapshot.player = serde_json::from_value(data)?;
            }
            "manual" => {
                self.manual = serde_json::from_value(data)?;
            }
            "font" => {
                self.fonts = data;
                if !self.dismissing && self.dialog.is_none() {
                    self.present(Dialog::Fonts, window, cx)
                }
            }
            "prescript" => {
                self.prescript = data.as_str().unwrap_or("").to_owned();
                if self.dialog.is_none() {
                    self.present(Dialog::Prescript, window, cx)
                }
            }
            "gradient" => {
                cx.write_to_clipboard(ClipboardItem::new_string(
                    data.as_str().unwrap_or("").to_string(),
                ));
                self.notify("渐变文本已复制", false, cx);
            }
            "editor" => {
                let old = (&self.translation.file, self.translation.offset);
                let next: Translation = serde_json::from_value(data)?;
                if old.0 != &next.file || old.1 != next.offset {
                    self.edit_scroll = ScrollHandle::new()
                }
                self.translation = next;
                if matches!(
                    self.dialog,
                    Some(Dialog::EditText { .. } | Dialog::NewLayer)
                ) {
                    self.present(Dialog::Translation, window, cx);
                    self.notify("修改已保存", false, cx);
                }
            }
            "toggle" | "library" | "download" | "import" | "resource" => {
                let items: Vec<Item> = serde_json::from_value(data)?;
                for item in &items {
                    if self.snapshot.items.iter().any(|old| {
                        old.key == item.key && old.kind == item.kind && old.enabled != item.enabled
                    }) {
                        self.track_switch(&format!("{}-{}", item.kind, item.key), item.enabled);
                    }
                }
                self.snapshot.items = items;
                self.problem = None;
                if action == "resource" {
                    self.notify("资源操作完成", false, cx)
                }
                if action == "import" {
                    self.notify("资源已导入", false, cx)
                }
                if action == "download" {
                    self.notify("资源已安装", false, cx)
                }
                if action == "library" {
                    self.notify("本地资源已刷新", false, cx)
                }
            }
            "catalog" => {
                // The response can be empty, and the visible tab may have changed.
                self.catalog[tab.min(1)] = Some(serde_json::from_value(data)?);
                self.resources.clear_requests();
                self.problem = None;
            }
            "achievements" | "sync" => {
                self.achievements = Some(serde_json::from_value(data)?);
                self.problem = None;
                if action == "sync" {
                    self.notify("成就已同步", false, cx)
                }
            }
            "notices" => {
                self.notices = serde_json::from_value(data)?;
                self.problem = None;
            }
            "changelog" => self.snapshot.notes = data["notes"].as_str().unwrap_or("").to_owned(),
            "recommend" => self.recommendation = Some(serde_json::from_value(data)?),
            "skin" => {
                let skin: Skin = serde_json::from_value(data)?;
                self.scene.update(cx, |s, c| s.load(skin.image, c));
                self.snapshot.skin = skin.id;
                self.option("light", self.snapshot.skin == "faust", cx);
            }
            "translate" | "launch" => {
                self.snapshot.game = serde_json::from_value(data["game"].take())?;
                self.snapshot.items = serde_json::from_value(data["items"].take())?;
                self.notify(data["message"].as_str().unwrap_or("操作完成"), false, cx);
            }
            "tool" | "steam" => {
                self.notify(data["message"].as_str().unwrap_or("操作完成"), false, cx)
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn track_switch(&mut self, key: &str, on: bool) {
        let end = if on { 1. } else { 0. };
        let reduced = self.reduced();
        self.switches
            .entry(key.to_owned())
            .or_insert_with(|| Tween::at(1. - end))
            .retarget(end, 160, reduced);
    }

    pub(super) fn save(&mut self, key: &str, value: Value, cx: &mut Context<Self>) {
        self.request("save", json!({"changes":{(key):value}}), "正在保存设置", cx)
    }

    pub(super) fn option(&mut self, key: &str, value: bool, cx: &mut Context<Self>) {
        self.request(
            "options",
            json!({"changes":{(key):value}}),
            "正在更新界面",
            cx,
        )
    }

    pub(super) fn submit_login(&mut self, cx: &mut Context<Self>) {
        let uid = self.uid.read(cx).value();
        if uid.trim().is_empty() {
            self.dialog_error = "请输入启动器用户 ID。".into();
            cx.notify();
            return;
        }
        self.request("login", json!({"uid":uid.trim()}), "正在登录", cx)
    }

    pub(super) fn notify(
        &mut self,
        message: impl Into<String>,
        error: bool,
        cx: &mut Context<Self>,
    ) {
        let duration = Duration::from_millis(if error { 4500 } else { 2350 });
        self.toast = Some(Toast {
            message: message.into(),
            error,
            start: Instant::now(),
            duration,
        });
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(duration.saturating_sub(Duration::from_millis(175)))
                .await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
        cx.notify();
    }
    pub(super) fn fail(&mut self, message: String, cx: &mut Context<Self>) {
        if self.dialog.is_some() && !self.dismissing {
            self.dialog_error = message;
        } else {
            self.notify(message, true, cx);
        }
        cx.notify()
    }

    pub(super) fn navigate(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.page == page {
            return;
        }
        self.page = page;
        self.clock
            .update(cx, |clock, _| clock.set_visible(page == Page::Home));
        self.tab = 0;
        self.change_content(window, cx);
        self.load_page(false, cx);
    }

    pub(super) fn change_content(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.query.clear();
        self.resources.page = 0;
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        self.scroll = ScrollHandle::new();
        let reduced = self.reduced();
        self.scene.update(cx, |scene, c| {
            scene.focus(self.page == Page::Home, reduced, c)
        });
        self.route = Tween::enter(250, reduced);
        window.focus(&self.focus, cx);
        self.hover.clear();
        cx.notify();
    }

    pub(super) fn category(&self) -> &'static str {
        match self.tab {
            1 => "mod",
            2 => "single",
            _ => "addon",
        }
    }

    pub(super) fn load_page(&mut self, refresh: bool, cx: &mut Context<Self>) {
        if let Some(job) = &self.pending {
            self.deferred_refresh =
                (refresh || !job.covers(self.page, self.tab)).then_some(refresh);
            return;
        }
        self.problem = None;
        match self.page {
            Page::Discover if refresh || self.catalog[self.tab.min(1)].is_none() => self.request(
                "catalog",
                json!({"kind":self.category(),"refresh":refresh}),
                "正在加载云端目录",
                cx,
            ),
            Page::Achievements if refresh || self.achievements.is_none() => {
                self.request("achievements", json!({}), "正在读取成就", cx);
            }
            Page::User => self.request("player", json!({"refresh":refresh}), "读取玩家资料", cx),
            Page::Inbox if refresh || self.notices.is_empty() => {
                self.request("notices", json!({"refresh":refresh}), "读取公告", cx)
            }
            Page::Library if self.tab == 2 => {
                self.request("manual", json!({}), "读取单文件 Mod", cx)
            }
            Page::Library if refresh => self.request("library", json!({}), "扫描本地资源", cx),
            _ if refresh => self.request("snapshot", json!({}), "正在刷新", cx),
            _ => {}
        }
    }

    pub(super) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        if let Some(job) = &self.pending
            && (job.cancellable()
                || matches!(
                    job.action,
                    "save"
                        | "toggle"
                        | "steam"
                        | "manual"
                        | "editor"
                        | "resource"
                        | "import"
                        | "font"
                        | "skin"
                        | "login"
                        | "tray"
                ))
        {
            self.notify("正在处理文件，请先取消任务或等待完成。", true, cx);
            return;
        }
        if cfg!(windows)
            && self.online
            && self.loaded
            && self.pending.is_none()
            && self
                .snapshot
                .field("after_gui_exit")
                .and_then(|f| f.value.as_u64())
                == Some(0)
        {
            self.request("tray", json!({}), "最小化到系统托盘", cx);
        } else {
            self.depart(false, window, cx);
        }
    }

    pub(super) fn reveal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hidden = false;
        self.clock
            .update(cx, |clock, _| clock.set_visible(self.page == Page::Home));
        self.closing = false;
        self.surface = Tween::enter(200, self.reduced());
        platform::show(window, true);
        cx.notify();
    }

    fn depart(&mut self, hide: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.closing = true;
        let duration = if self.reduced() { 0 } else { 175 };
        self.surface.retarget(0., duration, self.reduced());
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(duration))
                .await;
            let _ = this.update_in(cx, |s, w, c| {
                if !s.closing {
                    return;
                }
                if hide && s.online && platform::show(w, false) {
                    s.hidden = true;
                    s.closing = false;
                    s.clock.update(c, |clock, _| clock.set_visible(false));
                } else if hide {
                    s.reveal(w, c);
                } else {
                    w.remove_window()
                }
            });
        })
        .detach();
    }
}
