mod collection;
mod legacy;
mod settings;
mod utilities;

use super::*;
use gpui::StyledImage;

impl Launcher {
    pub(super) fn page_body(&self, c: &Context<Self>) -> Div {
        let mut body = col()
            .size_full()
            .px(px(if self.compact { 26. } else { 40. }));
        if self.page == Page::Settings {
            return body.child(self.settings(c));
        }
        let title = match self.page {
            Page::Library => self.list_header(&["插件", "Mod", "单文件"], c),
            Page::Discover => self.list_header(&["插件", "Mod"], c),
            Page::Achievements => self.list_header(&["全部", "已达成", "未达成"], c),
            Page::Home => div(),
            _ => row().h(px(73.)).flex_none().child(title(
                self.page.name(),
                25.,
                self.palette().text,
            )),
        };
        let content = match self.page {
            Page::Home => unreachable!(),
            Page::Library | Page::Discover => self.library(c),
            Page::Achievements => self.achievements_view(c),
            Page::Tools => self.tools(c),
            Page::Skins => self.skins(c),
            Page::Shortcuts => self.shortcuts(c),
            Page::Inbox => self.inbox(c),
            Page::User => self.account(c),
            Page::About => self.about(c),
            Page::Settings => unreachable!(),
        };
        body = body.child(title);
        let has_pager = matches!(self.page, Page::Library | Page::Discover)
            && self.resource_items().is_some()
            && self
                .problem
                .as_ref()
                .is_none_or(|(page, _)| *page != self.page);
        let transition = if has_pager {
            self.resources.slide.sample(self.now)
        } else {
            1.
        };
        body.child(
            div()
                .id("content")
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .flex_1()
                .min_h_0()
                .pb(px(if has_pager { 8. } else { 26. }))
                .child(
                    content
                        .relative()
                        .left(px(self.resources.direction * 12. * (1. - transition)))
                        .opacity(transition),
                ),
        )
        .when(has_pager, |view| view.child(self.pager(c)))
    }
}
