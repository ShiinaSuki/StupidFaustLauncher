//! Rendering primitives. A disjoint, warm-neutral surface scale keeps text and
//! controls readable both on the supplied artwork and on solid content pages.
use gpui::{prelude::*, *};
use std::borrow::Cow;

pub const ART: &str = "archive.png";

pub struct Art;
impl AssetSource for Art {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        if path == "faust-icon.png" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../web/app/assets/icon/icon.png"
            ))));
        }
        if path == ART {
            return Ok(Some(Cow::Borrowed(include_bytes!("art/archive.png"))));
        }
        if path == "emblem" {
            return Ok(Some(Cow::Borrowed(include_bytes!("art/emblem.svg"))));
        }
        let d = match path {
            "return" => "M20 5V12Q20 15 17 15H4M9 10 4 15 9 20",
            "chevrons" => "M7 9 12 4 17 9M7 15 12 20 17 15",
            "facet" => "M12 3 20 12 12 21 4 12Z",
            "bookmark" => "M6 3H18V21L12 17 6 21ZM10 7H14",
            "picture" => {
                "M3 4H21V20H3ZM3 17 9 11 14 16 17 13 21 17M17 8A1.5 1.5 0 1 1 14 8 1.5 1.5 0 1 1 17 8"
            }
            "power" => "M12 2V11M6 5A9 9 0 1 0 18 5",
            "terminal" => "M4 5 11 12 4 19M13 19H21",
            "copy" => "M8 8H21V21H8ZM4 15H3V3H15V4",
            "trash" => "M3 6H21M9 3H15M6 6 7 21H17L18 6M10 10V17M14 10V17",
            "expand" => "M3 4H21V20H3ZM10 4V20M14 9 17 12 14 15",
            "collapse" => "M3 4H21V20H3ZM10 4V20M17 9 14 12 17 15",
            "heart" => "M12 21C10 19 2 14 2 8A5 5 0 0 1 12 7 5 5 0 0 1 22 8C22 14 14 19 12 21Z",
            "mark" => {
                "M2 4 11 7V21L2 17ZM22 4 13 7V21L22 17ZM5 7.5 9 8.9M5 11 9 12.4M19 7.5 15 8.9M19 11 15 12.4"
            }
            "home" => "M3 11 12 3.5 21 11V19Q21 21 19 21H15V14H9V21H5Q3 21 3 19Z",
            "box" => "M3 7 12 2 21 7V17L12 22 3 17ZM3 7 12 12 21 7M12 12V22M7.5 4.5 16.5 9.5",
            "filter" => "M3 5H21L14 13V19L10 21V13L3 5Z",
            "more" => "M12 4V4.65M12 11.67V12.33M12 19.35V20",
            "cloud" => {
                "M6 18H5A4.3 4.3 0 0 1 5 9.5 7 7 0 0 1 18.6 8.9 4.6 4.6 0 0 1 19 18H18M12 11V21M8 17 12 21 16 17"
            }
            "award" => {
                "M6 3H18V9A6 6 0 0 1 6 9ZM6 5H2Q2 12 7 12M18 5H22Q22 12 17 12M12 15V20M7 21H17"
            }
            "tools" => "M21 6A6 6 0 0 1 14 14L7 21A3 3 0 0 1 3 17L10 10A6 6 0 0 1 18 3L14 7 17 10Z",
            "gear" => {
                "M10 2H14L15 5 17 6 20 5 22 9 20 11V13L22 15 20 19 17 18 15 19 14 22H10L9 19 7 18 4 19 2 15 4 13V11L2 9 4 5 7 6 9 5ZM15.5 12A3.5 3.5 0 1 0 8.5 12 3.5 3.5 0 1 0 15.5 12"
            }
            "info" => "M22 12A10 10 0 1 1 2 12 10 10 0 1 1 22 12M12 11V17M12 7V7.4",
            "play" => "M6 4Q6 2 8 3L21 11Q22 12 21 13L8 21Q6 22 6 20Z",
            "user" => "M16.2 7A4.2 4.2 0 1 1 7.8 7 4.2 4.2 0 1 1 16.2 7M4 21Q4 14 12 14T20 21",
            "users" => {
                "M13 7A4 4 0 1 1 5 7 4 4 0 1 1 13 7M2 20Q2 14 9 14T16 20M16 3Q22 7 16 11M18 14Q22 15 22 20"
            }
            "next" => "M9 5 16 12 9 19",
            "back" => "M15 5 8 12 15 19",
            "arrow" => "M3 12H21M14 5 21 12 14 19",
            "down" => "M6 9 12 15 18 9",
            "external" => "M6 18 18 6M6 6H18V18",
            "folder" => "M2 6Q2 4 4 4H9L12 7H20Q22 7 22 9V18Q22 20 20 20H4Q2 20 2 18ZM2 10H22",
            "scan" => {
                "M3 9V4Q3 3 4 3H9M15 3H20Q21 3 21 4V9M3 15V20Q3 21 4 21H9M15 21H20Q21 21 21 20V15M7 12H17"
            }
            "search" => "M17 10.5A7 7 0 1 1 3 10.5 7 7 0 1 1 17 10.5M15.5 15.5 21 21",
            "mail" => "M2 6Q2 4 4 4H20Q22 4 22 6V18Q22 20 20 20H4Q2 20 2 18ZM3 6 12 13 21 6",
            "refresh" => "M21 9A9 9 0 0 0 5 6L3 9M3 3V9H9M3 15A9 9 0 0 0 19 18L21 15M21 21V15H15",
            "book" => "M12 6Q7 3 2 5V19Q7 17 12 20 17 17 22 19V5Q17 3 12 6V20",
            "language" => "M2 5H14M8 2V5M5 8Q7 13 12 15M12 5Q11 13 3 17M12 21 17 9 22 21M14 17H20",
            "brush" => "M11 13 20 3Q23 1 22 5L14 16ZM10 15Q6 14 5 18 4 21 2 21 12 23 12 17Z",
            "grid" => "M3 3H10V10H3ZM14 3H21V10H14ZM3 14H10V21H3ZM14 14H21V21H14Z",
            "check" => "M4 12 9 17 20 6",
            "x" => "M5 5 19 19M19 5 5 19",
            "max" => "M4 4H20V20H4Z",
            "restore" => "M4 8H16V20H4ZM8 8V4H20V16H16",
            "minus" => "M4 12H20",
            "plus" => "M4 12H20M12 4V20",
            "sun" => {
                "M17 12A5 5 0 1 1 7 12 5 5 0 1 1 17 12M12 2V4M12 20V22M2 12H4M20 12H22M4 4 5.5 5.5M18.5 18.5 20 20M4 20 5.5 18.5M18.5 5.5 20 4"
            }
            "moon" => "M21 14A9 9 0 0 1 10 3 9.5 9.5 0 1 0 21 14Z",
            "lock" => "M5 10H19V21H5ZM8 10V7A4 4 0 0 1 16 7V10M12 14V17",
            "log" => "M3 4H21V20H3ZM6 9 9 12 6 15M12 15H17",
            "eye" => "M2 12Q12 -3 22 12 12 27 2 12ZM15 12A3 3 0 1 1 9 12 3 3 0 1 1 15 12",
            "file" => "M5 2H14L20 8V22H5ZM14 2V8H20M9 13H16M9 17H14",
            "sliders" => {
                "M3 7H8M12 7H21M3 17H14M18 17H21M12 7A2 2 0 1 1 8 7 2 2 0 1 1 12 7M18 17A2 2 0 1 1 14 17 2 2 0 1 1 18 17"
            }
            "clock" => "M22 12A10 10 0 1 1 2 12 10 10 0 1 1 22 12M12 6V12L16 14",
            "palette" => {
                "M21 12Q21 16 16 15T14 20Q15 22 10 21A9.5 9.5 0 1 1 21 12ZM7 10H7.6M11 7H11.6M16 9H16.6M7.5 15H8"
            }
            "stop" => "M6 6H18V18H6Z",
            "pin" => {
                "M19 10Q19 15 12 22 5 15 5 10A7 7 0 0 1 19 10ZM14.5 10A2.5 2.5 0 1 1 9.5 10 2.5 2.5 0 1 1 14.5 10"
            }
            "exit" => "M10 4H4V20H10M10 12H22M17 7 22 12 17 17",
            "keyboard" => {
                "M2 5H22V19H2ZM5 9H6M9 9H10M13 9H14M17 9H18M7 12H8M11 12H12M15 12H16M8 16H16"
            }
            "bolt" => "M14 2 4 14H11L10 22 20 10H13Z",
            _ => return Ok(None),
        };
        let fill = if path == "play" { "black" } else { "none" };
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path fill="{fill}" stroke="black" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round" d="{d}"/></svg>"#
        );
        Ok(Some(Cow::Owned(svg.into_bytes())))
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(vec![])
    }
}

#[derive(Copy, Clone)]
pub struct Palette {
    pub bg: u32,
    pub rail: u32,
    pub card: u32,
    pub raised: u32,
    pub hover: u32,
    pub line: u32,
    pub text: u32,
    pub muted: u32,
    pub faint: u32,
    pub gold: u32,
    pub fill: u32,
    pub ink: u32,
    pub tint: u32,
    pub good: u32,
    pub error: u32,
}
pub const NIGHT: Palette = Palette {
    bg: 0x101114,
    rail: 0x0d0e10,
    card: 0x191a1e,
    raised: 0x27282d,
    hover: 0x2e2f34,
    line: 0x303136,
    text: 0xf4f3f3,
    muted: 0xb5b3ba,
    faint: 0x908f98,
    gold: 0xf2bc82,
    fill: 0xf4bf88,
    ink: 0x2a1b0e,
    tint: 0x3c3128,
    good: 0x83d7ad,
    error: 0xf79288,
};
pub const DAY: Palette = Palette {
    bg: 0xf7f7f9,
    rail: 0xf0eff2,
    card: 0xffffff,
    raised: 0xf0f0f3,
    hover: 0xe6e5e9,
    line: 0xe4e3e8,
    text: 0x232329,
    muted: 0x595963,
    faint: 0x696974,
    gold: 0x9c5416,
    fill: 0xf1b375,
    ink: 0x2d1909,
    tint: 0xf9e4ce,
    good: 0x177751,
    error: 0xb72d30,
};

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let blend = |shift: u32| {
        let x = ((a >> shift) & 255) as f32;
        let y = ((b >> shift) & 255) as f32;
        ((x + (y - x) * t.clamp(0., 1.)).round() as u32) << shift
    };
    blend(16) | blend(8) | blend(0)
}
pub fn alpha(color: u32, opacity: u8) -> Rgba {
    rgba((color << 8) | opacity as u32)
}
pub fn row() -> Div {
    div().flex().items_center()
}
pub fn col() -> Div {
    div().flex().flex_col()
}
pub fn center() -> Div {
    row().justify_center()
}
pub fn text(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px((size * 1.48).round()))
        .text_color(rgb(color))
        .child(s.into())
}
pub fn title(s: impl Into<SharedString>, size: f32, color: u32) -> Div {
    text(s, size, color).font_weight(FontWeight::SEMIBOLD)
}
pub fn icon(name: &'static str, size: f32, color: u32) -> Svg {
    svg()
        .path(name)
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}
pub fn glyph(name: &'static str, p: Palette) -> Div {
    center()
        .size(px(38.))
        .rounded(px(11.))
        .bg(rgb(p.tint))
        .flex_none()
        .child(icon(name, 19., p.gold))
}
pub fn gap() -> Div {
    div().flex_1()
}
pub fn dot(color: u32) -> Div {
    div().size(px(6.)).rounded_full().bg(rgb(color)).flex_none()
}
pub fn chip(s: impl Into<SharedString>, color: u32) -> Div {
    title(s, 11.5, color)
        .flex_none()
        .bg(alpha(color, 24))
        .px(px(9.))
        .py(px(3.))
        .rounded(px(7.))
}
pub fn line(p: Palette) -> Div {
    div().h(px(1.)).w_full().bg(rgb(p.line)).flex_none()
}
pub fn shade(color: u32, from: u8, to: u8, angle: f32) -> Background {
    linear_gradient(
        angle,
        linear_color_stop(alpha(color, from), 0.),
        linear_color_stop(alpha(color, to), 1.),
    )
}
pub fn absolute() -> Div {
    div().absolute().top_0().left_0().size_full()
}
