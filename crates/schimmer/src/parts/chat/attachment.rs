//! A file that goes with a message or waits in the field ([`ChatAttachment`]).

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::*;

use super::Act;
use crate::parts::{HOVER_VEIL, LABEL_LINE, Tip, focus_of, grown, words};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// A file's well: its height, the room inside it, its corner, its widest, and the side and corner of its sign or
/// picture, px.
pub(super) const FILE_HEIGHT: f32 = 44.;
const FILE_PAD: f32 = 8.;
const FILE_CORNER: f32 = 12.;
const FILE_WIDEST: f32 = 260.;
const FILE_SIGN: f32 = 28.;
const FILE_SIGN_CORNER: f32 = 6.;
/// The side of the × that takes a file out of the field, px.
const REMOVE: f32 = 20.;

/// A file that goes with a message, or waits in the field to be sent with one: a small well with a sign or a
/// picture, the file's name and a word about it ("PDF, 2,4 MB"). Its id is its own in the whole window — a file's
/// name alone is not, where the same file is sent twice: give it the message's id with it.
#[derive(IntoElement)]
pub struct ChatAttachment {
    id: ElementId,
    name: SharedString,
    detail: Option<SharedString>,
    icon: IconName,
    picture: Option<ImageSource>,
    open: Option<Act>,
    remove: Option<(SharedString, Act)>,
}

impl ChatAttachment {
    /// The file `name`.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            detail: None,
            icon: IconName::File,
            picture: None,
            open: None,
            remove: None,
        }
    }

    /// A word about it under its name: its kind, its size.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Its sign, in place of a file's.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }

    /// A small picture of it in place of its sign: for a picture, its own.
    pub fn picture(mut self, picture: impl Into<ImageSource>) -> Self {
        self.picture = Some(picture.into());
        self
    }

    /// Called on a click, Enter or Space: it opens.
    pub fn on_open(mut self, open: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.open = Some(Rc::new(open));
        self
    }

    /// A × that takes it away, named `name` for a screen reader and in its tooltip ("Anhang entfernen"): while it
    /// waits in the field.
    pub fn on_remove(
        mut self,
        name: impl Into<SharedString>,
        remove: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.remove = Some((name.into(), Rc::new(remove)));
        self
    }
}

impl RenderOnce for ChatAttachment {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let sign = match self.picture {
            Some(picture) => img(picture)
                .size(grown(FILE_SIGN))
                .rounded(grown(FILE_SIGN_CORNER))
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(grown(FILE_SIGN))
                .child(Icon::new(self.icon).text_color(palette.quiet))
                .into_any_element(),
        };
        let words = div()
            .flex()
            .flex_col()
            .min_w_0()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(relative(LABEL_LINE))
                    .truncate()
                    .child(self.name.clone()),
            )
            .children(self.detail.map(|detail| {
                div()
                    .text_xs()
                    .text_color(palette.quiet)
                    .line_height(relative(LABEL_LINE))
                    .truncate()
                    .child(words((self.id.clone(), "detail"), detail))
            }));
        let content = div()
            .flex()
            .items_center()
            .gap(grown(FILE_PAD))
            .min_w_0()
            .h_full()
            .pl(grown(FILE_PAD))
            .pr(grown(if self.remove.is_some() { 0. } else { FILE_PAD }))
            .rounded(grown(FILE_CORNER))
            .child(sign)
            .child(words);
        let content = match self.open {
            // One that opens is a stop for the Tab key, and its click is its own.
            Some(open) => {
                let focus = focus_of(&self.id, window, cx);
                let focused = focus.is_focused(window);
                BaseButton::new(self.id.clone())
                    .track_focus(&focus)
                    .accessibility_label(self.name.clone())
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        open(window, cx);
                    })
                    .cursor_pointer()
                    .min_w_0()
                    .h_full()
                    .rounded(grown(FILE_CORNER))
                    .hover(move |style| style.bg(palette.ink.opacity(HOVER_VEIL)))
                    .keyed_ring(focused, window, cx)
                    .child(content)
                    .into_any_element()
            }
            None => content.into_any_element(),
        };
        let remove = self.remove.map(|(name, remove)| {
            let id = ElementId::from((self.id.clone(), "remove"));
            let focus = focus_of(&id, window, cx);
            let focused = focus.is_focused(window);
            let ink = palette.ink;
            BaseButton::new(id)
                .track_focus(&focus)
                .accessibility_label(name.clone())
                .tooltip(move |window, cx| Tip::new(name.clone()).build(window, cx))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    remove(window, cx);
                })
                .cursor_pointer()
                .hover(move |style| style.bg(ink.opacity(HOVER_VEIL)))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(grown(REMOVE))
                .mr(grown(FILE_PAD))
                .rounded_full()
                .keyed_ring(focused, window, cx)
                .child(Icon::new(IconName::Close).xsmall())
        });
        div()
            .flex()
            .items_center()
            .max_w(grown(FILE_WIDEST))
            .h(grown(FILE_HEIGHT))
            .rounded(grown(FILE_CORNER))
            .bg(palette.well)
            .text_color(palette.ink)
            .child(content)
            .children(remove)
    }
}
