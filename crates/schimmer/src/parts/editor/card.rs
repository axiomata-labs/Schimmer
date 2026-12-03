//! A quiet sheet the app lays over an editor's text to say more about code: the documentation under the pointer
//! (a hover), a call's signature with the parameter being written firmer, a problem's whole message. It leaves the
//! keys and the focus to the editor, scrolls when it says more than fits, and tells when the pointer is on it — so
//! the app keeps it open while the pointer goes from the text to the sheet.

use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::parts::Markdown;
use crate::parts::lines::{Span, Token};
use crate::parts::overlay::sheet;
use crate::shell::Palette;

/// The room inside the sheet, and between its signature and its words, px.
const CARD_PAD: f32 = 12.;
const CARD_GAP: f32 = 8.;
/// The line under the signature, px.
const RULE: f32 = 1.;
/// How strongly the line under the signature shows, of the ink.
const RULE_INK: f32 = 0.10;
/// Its widest and tallest unless said otherwise, px.
const MOST_WIDTH: f32 = 520.;
const MOST_HEIGHT: f32 = 320.;

type Hovered = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type Opened = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// A call's signature: a line of code, its words' kinds, and the bytes of the parameter being written.
struct Signature {
    code: SharedString,
    spans: Arc<[Span]>,
    active: Option<Range<usize>>,
}

/// A sheet of documentation over an editor ([`super::EditorView::overlay_above`]): a signature, Markdown, or both.
#[derive(IntoElement)]
pub struct CodeCard {
    id: ElementId,
    name: SharedString,
    signature: Option<Signature>,
    markdown: Option<SharedString>,
    most: Size<Pixels>,
    hover: Option<Hovered>,
    open: Option<Opened>,
}

impl CodeCard {
    /// An empty card named `name` for a screen reader ("Documentation", "Signature").
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            signature: None,
            markdown: None,
            most: size(px(MOST_WIDTH), px(MOST_HEIGHT)),
            hover: None,
            open: None,
        }
    }

    /// A call's signature at its top, in the editor's typeface: `code` coloured by `spans` (bytes), the bytes
    /// `active` — the parameter being written — firmer and underlined.
    pub fn signature(
        mut self,
        code: impl Into<SharedString>,
        spans: impl Into<Arc<[Span]>>,
        active: Option<Range<usize>>,
    ) -> Self {
        self.signature = Some(Signature {
            code: code.into(),
            spans: spans.into(),
            active,
        });
        self
    }

    /// Words of documentation in Markdown, below the signature where there is one.
    pub fn markdown(mut self, source: impl Into<SharedString>) -> Self {
        self.markdown = Some(source.into());
        self
    }

    /// Its widest and tallest, px — say 60 % and 40 % of the editor ([`super::EditorMetrics`]); it scrolls beyond.
    pub fn most(mut self, most: Size<Pixels>) -> Self {
        self.most = most;
        self
    }

    /// Called with `true` when the pointer comes onto the card, `false` when it leaves.
    pub fn on_hover(mut self, hover: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.hover = Some(Rc::new(hover));
        self
    }

    /// How a link in its Markdown is opened, in place of the system's browser.
    pub fn on_link(mut self, open: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.open = Some(Rc::new(open));
        self
    }
}

impl RenderOnce for CodeCard {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let mono = cx.theme().mono_font_family.clone();
        let signature = self.signature.map(|signature| {
            let looks = signature_looks(&signature, &palette);
            div()
                .font_family(mono)
                .text_sm()
                .text_color(palette.card_ink)
                .child(StyledText::new(signature.code).with_highlights(looks))
        });
        let both = signature.is_some() && self.markdown.is_some();
        let markdown = self.markdown.map(|source| {
            let words = Markdown::new((self.id.clone(), "words"), source);
            match self.open.clone() {
                Some(open) => words.on_link(move |address, window, cx| open(address, window, cx)),
                None => words,
            }
        });
        let hover = self.hover;
        sheet(&palette)
            .id(self.id.clone())
            .role(Role::Tooltip)
            .aria_label(self.name)
            .occlude()
            .max_w(self.most.width)
            .max_h(self.most.height)
            .flex()
            .flex_col()
            // A click on the card is the card's: the editor under it is not pressed, and keeps the focus.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .when_some(hover, |card, hover| {
                card.on_hover(move |over, window, cx| hover(*over, window, cx))
            })
            .child(
                div()
                    .id((self.id, "scroll"))
                    .flex()
                    .flex_col()
                    .gap(px(CARD_GAP))
                    .p(px(CARD_PAD))
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(signature)
                    .when(both, |column| {
                        column.child(div().h(px(RULE)).bg(palette.ink.opacity(RULE_INK)))
                    })
                    .children(markdown),
            )
    }
}

/// How a signature's bytes look: its words' colours, and the parameter being written bold, in the ink, underlined
/// — firm, not the accent.
fn signature_looks(
    signature: &Signature,
    palette: &Palette,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let code = &signature.code;
    let fits = |range: &Range<usize>| {
        range.start < range.end
            && range.end <= code.len()
            && code.is_char_boundary(range.start)
            && code.is_char_boundary(range.end)
    };
    let looks = ordered(
        signature
            .spans
            .iter()
            .filter(|span| span.token != Token::Plain && fits(&span.range))
            .map(|span| (span.range.clone(), span.token.look(palette)))
            .collect(),
    );
    let Some(active) = signature.active.clone().filter(fits) else {
        return looks;
    };
    let firm = HighlightStyle {
        font_weight: Some(FontWeight::BOLD),
        color: Some(palette.ink),
        underline: Some(UnderlineStyle {
            thickness: px(RULE),
            color: None,
            wavy: false,
        }),
        ..Default::default()
    };
    cut_round(looks, active, firm)
}

/// `looks` in order of their start, each cut to begin where the one before ended: text takes its looks so, one
/// after another, never two over the same byte.
pub(super) fn ordered<T>(mut looks: Vec<(Range<usize>, T)>) -> Vec<(Range<usize>, T)> {
    looks.sort_by_key(|(range, _)| range.start);
    let mut reached = 0;
    looks
        .into_iter()
        .filter_map(|(range, look)| {
            let range = range.start.max(reached)..range.end;
            (range.start < range.end).then(|| {
                reached = range.end;
                (range, look)
            })
        })
        .collect()
}

/// `looks` (ordered, apart) with `firm` over `active`: the looks it covers are cut round it, the rest kept, in
/// order of their start.
fn cut_round<T: Clone>(
    looks: Vec<(Range<usize>, T)>,
    active: Range<usize>,
    firm: T,
) -> Vec<(Range<usize>, T)> {
    let mut out = Vec::with_capacity(looks.len() + 2);
    for (range, look) in looks {
        if range.end <= active.start || range.start >= active.end {
            out.push((range, look));
            continue;
        }
        if range.start < active.start {
            out.push((range.start..active.start, look.clone()));
        }
        if range.end > active.end {
            out.push((active.end..range.end, look));
        }
    }
    out.push((active, firm));
    out.sort_by_key(|(range, _)| range.start);
    out
}

#[cfg(test)]
mod tests {
    use super::{cut_round, ordered};

    #[test]
    fn looks_come_in_order_and_apart_and_the_active_parameter_cuts_round_them() {
        let looks = ordered(vec![
            (26..30, "type"),
            (9..13, "var"),
            (11..25, "type"),
            (0..2, "kw"),
            (1..2, "x"),
        ]);
        assert_eq!(
            looks,
            [
                (0..2, "kw"),
                (9..13, "var"),
                (13..25, "type"),
                (26..30, "type")
            ]
        );
        assert_eq!(
            cut_round(looks, 12..20, "firm"),
            [
                (0..2, "kw"),
                (9..12, "var"),
                (12..20, "firm"),
                (20..25, "type"),
                (26..30, "type")
            ]
        );
    }
}
