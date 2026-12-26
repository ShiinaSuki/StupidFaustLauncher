use serde::Deserialize;
use serde_json::Value;

#[derive(Default, Debug, Deserialize)]
pub struct Snapshot {
    pub version: String,
    pub game: Game,
    pub player: Player,
    #[serde(default)]
    pub characters: Vec<Character>,
    pub account: Account,
    pub options: Options,
    pub settings: Vec<Field>,
    pub items: Vec<Item>,
    pub contributors: Vec<Credit>,
    pub skins: Vec<Skin>,
    pub skin: String,
    pub notes: String,
}

#[derive(Debug, Deserialize, PartialEq)]
pub struct Character {
    pub image: String,
    pub lines: Vec<String>,
}

#[derive(Default, Debug, Deserialize)]
pub struct Credit {
    pub name: String,
    pub role: String,
    pub image: String,
    pub description: String,
    pub links: std::collections::BTreeMap<String, String>,
}

#[derive(Default, Debug, Clone, Deserialize)]
pub struct Skin {
    pub id: String,
    pub name: String,
    pub color: String,
    pub image: String,
    pub available: bool,
}

#[derive(Default, Debug, Deserialize)]
pub struct Player {
    pub avatar: String,
    pub level: Option<u32>,
    pub stamina: Option<u32>,
    pub maximum: Option<u32>,
    pub as_of: Option<String>,
}
impl Player {
    pub fn energy(&self, now: chrono::DateTime<chrono::Utc>) -> Option<(u32, u32)> {
        let cap = self.maximum.filter(|v| *v > 0)?;
        let amount = self.stamina?;
        let ticks = self
            .as_of
            .as_deref()
            .and_then(|stamp| chrono::DateTime::parse_from_rfc3339(stamp).ok())
            .map_or(0, |base| {
                now.signed_duration_since(base).num_seconds().max(0) / 300
            });
        Some((
            amount.saturating_add(ticks.min(cap as i64) as u32).min(cap),
            cap,
        ))
    }
}

#[derive(Default, Debug, Deserialize)]
pub struct Account {
    pub name: String,
    pub logged_in: bool,
    pub cloud: bool,
    pub launches: i64,
}

#[derive(Default, Debug, Deserialize)]
pub struct Game {
    pub ready: bool,
    pub path: String,
    pub translation: String,
    pub source: String,
}

#[derive(Default, Clone, Copy, Debug, Deserialize)]
pub struct Options {
    pub light: bool,
    pub reduce_motion: bool,
    pub parallax: bool,
}

#[derive(Default, Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Field {
    pub key: String,
    pub name: String,
    pub description: String,
    pub page: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub options: Vec<String>,
    pub value: Value,
    pub default: Value,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl Field {
    pub fn label(&self) -> String {
        match &self.value {
            Value::String(s) if s.is_empty() => "未设置".into(),
            Value::String(s) => s.clone(),
            Value::Number(n) if !self.options.is_empty() => n
                .as_u64()
                .and_then(|i| self.options.get(i as usize))
                .cloned()
                .unwrap_or_else(|| "未设置".into()),
            other => other.to_string(),
        }
    }
}

#[derive(Default, Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Author {
    pub name: String,
    pub url: String,
}

#[derive(Default, Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Item {
    pub authors: Vec<Author>,
    pub tags: Vec<String>,
    pub is_new: bool,
    pub download_count: u64,
    pub icon_ref: String,
    pub kind: String,
    pub key: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub enabled: bool,
    pub permanent: bool,
    pub requires: Vec<String>,
    pub missing: Vec<String>,
    pub icon: String,
    pub error: String,
}

impl Item {
    pub fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || (self.is_new && "新发布".contains(query))
            || self.tags.iter().any(|t| t.to_lowercase().contains(query))
            || [&self.name, &self.author, &self.description, &self.key]
                .iter()
                .any(|s| s.to_lowercase().contains(query))
    }
}

#[derive(Default, Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Achievement {
    pub id: String,
    pub name: String,
    pub description: String,
    pub rarity: String,
    pub completed: bool,
    pub hidden: bool,
    pub icon: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Notice {
    pub id: String,
    pub title: String,
    pub date: String,
    pub content: String,
    pub read: bool,
}

impl Snapshot {
    pub fn field(&self, key: &str) -> Option<&Field> {
        self.settings.iter().find(|field| field.key == key)
    }

    pub fn enabled(&self, key: &str) -> bool {
        self.field(key)
            .and_then(|f| f.value.as_bool())
            .unwrap_or(false)
    }
}

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq)]
pub enum Page {
    #[default]
    Home,
    Library,
    Discover,
    Tools,
    Shortcuts,
    Skins,
    Achievements,
    Inbox,
    User,
    Settings,
    About,
}

impl Page {
    pub const ALL: [Self; 11] = [
        Self::Home,
        Self::Library,
        Self::Discover,
        Self::Tools,
        Self::Shortcuts,
        Self::Skins,
        Self::Achievements,
        Self::Inbox,
        Self::User,
        Self::Settings,
        Self::About,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Home => "主页",
            Self::Library => "资源管理",
            Self::Discover => "下载中心",
            Self::Achievements => "成就",
            Self::Tools => "实用工具",
            Self::Settings => "设置",
            Self::About => "关于",
            Self::Shortcuts => "快捷方式",
            Self::Skins => "玻璃窗",
            Self::Inbox => "收件箱",
            Self::User => "用户",
        }
    }
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Home => "grid",
            Self::Library => "box",
            Self::Discover => "cloud",
            Self::Achievements => "award",
            Self::Tools => "tools",
            Self::Settings => "gear",
            Self::About => "info",
            Self::Shortcuts => "bookmark",
            Self::Skins => "picture",
            Self::Inbox => "mail",
            Self::User => "user",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Dialog {
    Filter,
    Search,
    Quick,
    Notes,
    Path,
    Edit(Field),
    Resource(Item, bool),
    Account,
    Mail(Notice),
    Fonts,
    Prescript,
    Gradient,
    Translation,
    NewLayer,
    EditText {
        field: String,
        value: String,
        title: String,
    },
    Confirm {
        title: String,
        detail: String,
        action: &'static str,
        args: Value,
    },
}

#[derive(Default, Debug, Deserialize)]
#[serde(default)]
pub struct Translation {
    pub files: Vec<String>,
    pub layers: Vec<Layer>,
    pub rows: Vec<TranslationRow>,
    pub file: String,
    pub total: usize,
    pub offset: usize,
}

#[derive(Default, Debug, Deserialize)]
pub struct Layer {
    pub marker: String,
    pub disabled: bool,
    pub active: bool,
}

#[derive(Default, Debug, Deserialize)]
#[serde(default)]
pub struct TranslationRow {
    pub p: String,
    pub t: String,
    pub v: String,
    pub c: u8,
    pub m: u8,
}

pub struct Pending {
    pub id: u64,
    pub action: &'static str,
    pub tab: usize,
    pub label: String,
    pub cancelling: bool,
    pub percent: Option<f32>,
}

impl Pending {
    /// Do not fetch a page twice if the user navigates away and back mid-request.
    pub fn covers(&self, page: Page, tab: usize) -> bool {
        match self.action {
            "catalog" => page == Page::Discover && self.tab == tab,
            "achievements" | "sync" => page == Page::Achievements,
            "player" => page == Page::User,
            "notices" => page == Page::Inbox,
            "manual" => page == Page::Library && tab == 2,
            _ => false,
        }
    }

    pub fn cancellable(&self) -> bool {
        matches!(self.action, "launch" | "translate" | "download")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, TimeDelta, Utc};

    #[test]
    fn stamina_respects_the_last_server_tick_and_cap() {
        let base: DateTime<Utc> = "2026-12-26T18:05:00Z".parse().unwrap();
        let mut player = Player {
            stamina: Some(63),
            maximum: Some(88),
            as_of: Some(base.to_rfc3339()),
            ..Default::default()
        };
        for (seconds, expected) in [
            (-100, 63),
            (0, 63),
            (299, 63),
            (300, 64),
            (599, 64),
            (600, 65),
            (86400, 88),
        ] {
            assert_eq!(
                player.energy(base + TimeDelta::seconds(seconds)),
                Some((expected, 88))
            );
        }
        player.as_of = Some("invalid".into());
        assert_eq!(player.energy(base), Some((63, 88)));
        player.maximum = Some(0);
        assert_eq!(player.energy(base), None);
        assert_eq!(Player::default().energy(base), None);
    }

    #[test]
    fn a_pending_catalog_read_only_covers_its_own_tab() {
        let mut job = Pending {
            id: 1,
            tab: 1,
            action: "catalog",
            label: "".into(),
            percent: None,
            cancelling: false,
        };
        assert!(job.covers(Page::Discover, 1));
        assert!(!job.covers(Page::Discover, 0));
        assert!(!job.covers(Page::Library, 1));
        job.action = "achievements";
        assert!(job.covers(Page::Achievements, 2));
        assert!(!job.covers(Page::User, 2));
    }
}
