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
