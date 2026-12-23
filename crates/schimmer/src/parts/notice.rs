//! A notice in the page: a strip that says something about what is shown — a fact, that something went well, that
//! something needs care, that something failed — with a sign in its tone, a line in bold, an explanation, and at most
//! one key to do something about it and a × to put it away. Unlike a toast it stays where it is until the page or
//! the person changes it. A screen reader hears a warning or a failure at once (an alert), a fact or a success as a
//! status. The sign takes the tone's colour; its words stay in the ink, which reads on every tone's wash.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{Key, grown};
use crate::motion::comes;
use crate::shell::Palette;

/// The room round its words, and between sign, words and keys, px.
const NOTICE_PAD_X: f32 = 14.;
const NOTICE_PAD_Y: f32 = 10.;
const NOTICE_GAP: f32 = 10.;
/// Its corner, px.
const NOTICE_CORNER: f32 = 14.;
/// How far its sign sits below the top of its words, px: level with the first line's letters.
const SIGN_DROP: f32 = 1.;
/// The room between its title and its explanation, px.
const LINE_GAP: f32 = 2.;

/// What a notice says something about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NoticeTone {
    /// A fact: neutral, a well.
    #[default]
    Info,
    /// Something went well.
    Success,
    /// Something needs care.
    Warning,
    /// Something failed.
    Danger,
}

type Handler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A notice.
#[derive(IntoElement)]
pub struct Notice {
    id: ElementId,
    tone: NoticeTone,
    title: SharedString,
    text: Option<SharedString>,
    action: Option<(SharedString, Handler)>,
    close: Option<(SharedString, Handler)>,
}

impl Notice {
    /// A notice whose line in bold is `title` ("Keine Verbindung").
    pub fn new(id: impl Into<ElementId>, tone: NoticeTone, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            tone,
            title: title.into(),
            text: None,
            action: None,
            close: None,
        }
    }

    /// The explanation under the title.
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// A key that does something about it ("Erneut versuchen"), called on a click, Enter or Space.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(handler)));
        self
    }

    /// A × that puts it away, named `name` for a screen reader and in its tooltip ("Hinweis schließen").
    pub fn closable(
        mut self,
        name: impl Into<SharedString>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.close = Some((name.into(), Rc::new(handler)));
        self
    }
}

impl RenderOnce for Notice {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (colour, icon) = match self.tone {
            NoticeTone::Info => (palette.ink, IconName::Info),
            NoticeTone::Success => (palette.success, IconName::CircleCheck),
            NoticeTone::Warning => (palette.warning, IconName::TriangleAlert),
            NoticeTone::Danger => (palette.danger, IconName::CircleX),
        };
        let (ground, edge) = match self.tone {
            NoticeTone::Info => (palette.well, gpui_kit::transparent_black()),
            _ => palette.tinted(colour),
        };
        let urgent = matches!(self.tone, NoticeTone::Warning | NoticeTone::Danger);
        let id = self.id.clone();
        let notice = div()
            .id(self.id)
            .debug_selector(|| "notice".into())
            // Its words are its own children, each a label a screen reader reads ([`super::words`]).
            .role(if urgent { Role::Alert } else { Role::Status })
            .w_full()
            .flex()
            .items_start()
            .gap(grown(NOTICE_GAP))
            .px(grown(NOTICE_PAD_X))
            .py(grown(NOTICE_PAD_Y))
            .rounded(grown(NOTICE_CORNER))
            .bg(ground)
            .border_1()
            .border_color(edge)
            .text_color(palette.ink)
            .child(
                // One line stands in the middle of a taller key beside it; more lines than the key is high begin at
                // the top, the sign at the first.
                div()
                    .debug_selector(|| "notice-words".into())
                    .self_center()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_start()
                    .gap(grown(NOTICE_GAP))
                    .child(
                        div()
                            .flex_none()
                            .pt(grown(SIGN_DROP))
                            .child(Icon::new(icon).small().text_color(colour)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(grown(LINE_GAP))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(super::words((id.clone(), "title"), self.title)),
                            )
                            .when_some(self.text, |words, text| {
                                words.child(
                                    div()
                                        .text_sm()
                                        .text_color(palette.quiet)
                                        .child(super::words((id.clone(), "text"), text)),
                                )
                            }),
                    ),
            )
            .when_some(self.action, |notice, (label, handler)| {
                notice.child(
                    Key::new((id.clone(), "action"), label)
                        .on_click(move |event, window, cx| handler(event, window, cx)),
                )
            })
            .when_some(self.close, |notice, (name, handler)| {
                notice.child(
                    Key::icon_only((id.clone(), "close"), IconName::Close, name)
                        .quiet()
                        .on_click(move |event, window, cx| handler(event, window, cx)),
                )
            });
        // It fades in where it comes into a page that is already there; at once under less motion.
        comes(ElementId::from((id, "comes")), notice, cx)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{
        AppContext as _, Bounds, Context, IntoElement, ParentElement as _, Pixels, Render,
        Styled as _, TestAppContext, VisualTestContext, Window, WindowOptions, div, px,
    };

    use super::{NOTICE_PAD_Y, Notice, NoticeTone};
    use crate::testing::Opened as _;

    /// A notice with a key, and with a second line where it has a text.
    struct Page(Option<&'static str>);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let notice = Notice::new("notice", NoticeTone::Info, "Neue Fassung");
            let notice = match self.0 {
                Some(text) => notice.text(text),
                None => notice,
            };
            div()
                .w(px(400.))
                .child(notice.action("Laden", |_, _, _| {}))
        }
    }

    /// Where the notice and its words stand.
    fn stood(
        text: Option<&'static str>,
        cx: &mut TestAppContext,
    ) -> (Bounds<Pixels>, Bounds<Pixels>) {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| Page(text))
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        (
            visual.debug_bounds("notice").expect("it is drawn"),
            visual.debug_bounds("notice-words").expect("they are drawn"),
        )
    }

    #[gpui_kit::test]
    fn one_line_stands_in_the_middle_of_its_key(cx: &mut TestAppContext) {
        let (notice, words) = stood(None, cx);
        assert!(words.top() > notice.top() + px(NOTICE_PAD_Y) + px(2.));
        assert!((words.center().y - notice.center().y).abs() <= px(1.));
    }

    #[gpui_kit::test]
    fn more_lines_begin_at_the_top(cx: &mut TestAppContext) {
        let (notice, words) = stood(Some("Sie ist geladen und wartet auf den Neustart."), cx);
        // Inside its edge and its room.
        assert!((words.top() - notice.top() - px(NOTICE_PAD_Y)).abs() <= px(1.));
    }
}
