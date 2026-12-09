//! The tooltip: a small sheet that names what the pointer rests on — a key that is only its sign, a chip's ×, a page
//! in the folded rail — and, where it has one, the keys that do the same ([`Kbd`]). Drawn by Schimmer on gpui-base's
//! unstyled tooltip, which says "tooltip" to a screen reader; when it shows and where it stands is GPUI's. It fades in
//! as an overlay comes ([`crate::motion::comes`]).
//!
//! An element takes it as GPUI's tooltips are taken: `.tooltip(tip("Löschen"))`, or
//! `.tooltip(move |window, cx| Tip::new(name.clone()).keys("cmd-backspace").build(window, cx))`.

use gpui_kit::base::Tooltip as BaseTooltip;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::overlay::sheet;
use super::{Kbd, grown};
use crate::motion::comes;
use crate::shell::Palette;

/// The room round its words and between its words and its keys, px.
const TIP_PAD_X: f32 = 10.;
const TIP_PAD_Y: f32 = 5.;
const TIP_GAP: f32 = 10.;
/// Its corner, px: smaller than a sheet's, as it is smaller.
const TIP_CORNER: f32 = 10.;
/// How far it stays from what it names, px.
const TIP_OFFSET: f32 = 8.;
/// The widest it gets before its words wrap, px.
const TIP_MAX: f32 = 320.;

/// A tooltip's view.
pub struct Tip {
    text: SharedString,
    keys: Option<SharedString>,
}

impl Tip {
    /// A tooltip that says `text`.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            keys: None,
        }
    }

    /// The keys that do the same, as a key binding is written ("cmd-shift-k", see [`Kbd::new`]).
    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.keys = Some(keys.into());
        self
    }

    /// The view an element's `.tooltip(..)` asks for.
    pub fn build(self, _window: &mut Window, cx: &mut App) -> AnyView {
        cx.new(|_| self).into()
    }
}

impl Render for Tip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        // The wrapper keeps the sheet off the pointer and off what it names: GPUI places the view's own box there.
        // A tooltip lies beside the window's root, not in it, so it takes the typeface itself.
        div()
            .font_family(cx.theme().font_family.clone())
            .p(grown(TIP_OFFSET))
            .child(
                BaseTooltip::new("schimmer-tip").child(comes(
                    "schimmer-tip-comes",
                    sheet(&palette)
                        .rounded(grown(TIP_CORNER))
                        .flex()
                        .items_center()
                        .gap(grown(TIP_GAP))
                        .max_w(grown(TIP_MAX))
                        .px(grown(TIP_PAD_X))
                        .py(grown(TIP_PAD_Y))
                        .text_sm()
                        .child(self.text.clone())
                        .when_some(self.keys.clone(), |sheet, keys| sheet.child(Kbd::new(keys))),
                    cx,
                )),
            )
    }
}

/// What `.tooltip(..)` takes for a tooltip that says `text`.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| Tip::new(text.clone()).build(window, cx)
}
