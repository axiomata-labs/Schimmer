//! A quiet sheet the app lays over an editor's text to say more about code, in the order a reader wants it: the
//! problems at the place (each with the gutter's sign), the module's path, the code — a declaration, a call's
//! signature with the parameter being written firmer —, the documentation in Markdown, and an action at its foot
//! ("Fix…") with its keys. Code stands flat on the sheet, which is its ground. It leaves the keys and the focus to the
//! editor, shows that it says more than fits — a fade at its foot and a thin scrollbar while it scrolls — and tells
//! when the pointer is on it, foot and all, so the app keeps it open while the pointer goes from the text to the sheet.

use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::Scrollbar;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::model::Severity;
use super::paint::paint_sign;
use crate::parts::grown;
use crate::parts::lines::{Span, Token};
use crate::parts::overlay::{SHEET_CORNER, sheet};
use crate::parts::space::dressed;
use crate::parts::{CodeView, Kbd, Key, Markdown};
use crate::shell::{OnCard, Palette};

/// The room inside the sheet, and between its sections, px.
const CARD_PAD: f32 = 12.;
const CARD_GAP: f32 = 8.;
/// The room between a section's lines — the problems, the path over its code —, px.
const LINE_GAP: f32 = 4.;
/// The line between sections, px.
const RULE: f32 = 1.;
/// How strongly the line between sections shows, of the ink.
const RULE_INK: f32 = 0.10;
/// Its widest and tallest unless said otherwise, px.
const MOST_WIDTH: f32 = 520.;
const MOST_HEIGHT: f32 = 320.;
/// A problem's sign: the width of its column and the height of the line it is centred on, px — a line of the
/// card's small text.
const SIGN_COLUMN: f32 = 12.;
const SIGN_LINE: f32 = 20.;
/// The room between a problem's sign and its words, px.
const SIGN_GAP: f32 = 8.;
/// The room round the foot's action, and between it and its keys, px.
const FOOT_PAD: f32 = 6.;
const FOOT_GAP: f32 = 6.;
/// How high the fade at the foot is that says more lies below, px.
const FADE: f32 = 28.;
/// The sheet's edge, px: the fade stands inside it.
const SHEET_EDGE: f32 = 1.;
/// How near the end a reader still stands at it, px: the layout rounds.
const END_SLACK: f32 = 1.;

type Hovered = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type Opened = Rc<dyn Fn(&str, &mut Window, &mut App)>;
type Acted = Rc<dyn Fn(&mut Window, &mut App)>;

/// A call's signature: a line of code, its words' kinds, and the bytes of the parameter being written.
struct Signature {
    code: SharedString,
    spans: Arc<[Span]>,
    active: Option<Range<usize>>,
}

/// A problem at the place a card is about: its severity, its message, and who found it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    severity: Severity,
    message: SharedString,
    source: Option<SharedString>,
    spoken: Option<SharedString>,
}

impl Problem {
    /// A problem of `severity` that says `message` (of several lines, as the compiler wrote it).
    pub fn new(severity: Severity, message: impl Into<SharedString>) -> Self {
        Self {
            severity,
            message: message.into(),
            source: None,
            spoken: None,
        }
    }

    /// Who found it and its code, quiet under the message: `rustc E0308`, `clippy needless_return`.
    pub fn source(mut self, source: impl Into<SharedString>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// What a screen reader says for its sign, in the app's words ("Error"): the sign itself is only seen.
    pub fn spoken(mut self, severity: impl Into<SharedString>) -> Self {
        self.spoken = Some(severity.into());
        self
    }
}

/// The action at a card's foot: its words, its keys, and what it does.
struct Action {
    label: SharedString,
    keys: Option<SharedString>,
    act: Acted,
}

/// A sheet of documentation over an editor ([`super::EditorView::overlay_above`]): problems, a path, code, a
/// signature, Markdown and an action — each where it is given.
#[derive(IntoElement)]
pub struct CodeCard {
    id: ElementId,
    name: SharedString,
    problems: Vec<Problem>,
    path: Option<SharedString>,
    code: Option<(SharedString, SharedString)>,
    signature: Option<Signature>,
    markdown: Option<SharedString>,
    action: Option<Action>,
    /// Its widest and tallest as the app gave them; `None` for the default, which grows with the words.
    most: Option<Size<Pixels>>,
    hover: Option<Hovered>,
    open: Option<Opened>,
}

impl CodeCard {
    /// An empty card named `name` for a screen reader ("Documentation", "Signature").
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            problems: Vec::new(),
            path: None,
            code: None,
            signature: None,
            markdown: None,
            action: None,
            most: None,
            hover: None,
            open: None,
        }
    }

    /// The problems at the place, at its top, each with the gutter's sign; a line parts them from the rest.
    pub fn problems(mut self, problems: impl IntoIterator<Item = Problem>) -> Self {
        self.problems = problems.into_iter().collect();
        self
    }

    /// Where the thing lives — a module's path (`std::collections::hash::map`) —, small and quiet over its code.
    pub fn path(mut self, path: impl Into<SharedString>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// The thing's code — a declaration, as a language server gives it — in `language` ("rust", "ts"), its words
    /// told apart, flat on the sheet.
    pub fn code(
        mut self,
        language: impl Into<SharedString>,
        code: impl Into<SharedString>,
    ) -> Self {
        self.code = Some((language.into(), code.into()));
        self
    }

    /// A call's signature, in the editor's typeface: `code` coloured by `spans` (bytes), the bytes `active` — the
    /// parameter being written — firmer and underlined.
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

    /// Words of documentation in Markdown, below the code; its code blocks flat on the sheet too.
    pub fn markdown(mut self, source: impl Into<SharedString>) -> Self {
        self.markdown = Some(source.into());
        self
    }

    /// An action at its foot, right — `label` ("Fix…") on a small quiet key, `keys` that do the same beside it
    /// (written as GPUI writes a binding: "cmd-."), `act` on a click. The key leaves the focus to the editor and so
    /// takes no Enter or Space: the keyboard's way is the app's binding of `keys`, which the editor's keys reach.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        keys: Option<SharedString>,
        act: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some(Action {
            label: label.into(),
            keys,
            act: Rc::new(act),
        });
        self
    }

    /// Its widest and tallest, px — say 60 % and 40 % of the editor ([`super::EditorMetrics`]); it scrolls beyond,
    /// its foot staying.
    pub fn most(mut self, most: Size<Pixels>) -> Self {
        self.most = Some(most);
        self
    }

    /// Called with `true` when the pointer comes onto the card — its foot included —, `false` when it leaves.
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

/// The line between two sections.
fn rule(palette: &Palette) -> Div {
    div()
        .flex_none()
        .h(grown(RULE))
        .bg(palette.ink.opacity(RULE_INK))
}

/// One problem: its sign, its message in the ink, who found it quiet below.
fn problem_row(index: usize, problem: Problem, palette: &Palette) -> AnyElement {
    let severity = problem.severity;
    let sign_palette = *palette;
    let spoken = match &problem.spoken {
        Some(word) => format!("{word}: {}", problem.message),
        None => problem.message.to_string(),
    };
    div()
        .id(("problem", index))
        // A group, so a screen reader says its name: the severity's word and the message.
        .role(Role::Group)
        .flex()
        .gap(grown(SIGN_GAP))
        .items_start()
        .aria_label(SharedString::from(spoken))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    paint_sign(severity, bounds.center(), &sign_palette, window);
                },
            )
            .flex_none()
            .w(grown(SIGN_COLUMN))
            .h(grown(SIGN_LINE)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_sm()
                        .line_height(grown(SIGN_LINE))
                        .text_color(palette.card_ink)
                        .child(problem.message),
                )
                .when_some(problem.source, |words, source| {
                    words.child(div().text_xs().text_color(palette.card_quiet).child(source))
                }),
        )
        .into_any_element()
}

impl RenderOnce for CodeCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The sheet in the slab's palette; what is on it in the card's, as the parts in it see it too (`OnCard`).
        let slab = Palette::of(cx);
        let palette = slab.on_card();
        let mono = cx.theme().mono_font_family.clone();
        let problems = (!self.problems.is_empty()).then(|| {
            div().flex().flex_col().gap(grown(LINE_GAP)).children(
                self.problems
                    .into_iter()
                    .enumerate()
                    .map(|(index, problem)| problem_row(index, problem, &palette)),
            )
        });
        let path = self.path.map(|path| {
            div()
                .font_family(mono.clone())
                .text_xs()
                .text_color(palette.card_quiet)
                .child(path)
        });
        let code = self.code.map(|(language, code)| {
            CodeView::new((self.id.clone(), "code"), code)
                .language(language)
                .flat(true)
        });
        let signature = self.signature.map(|signature| {
            let looks = signature_looks(&signature, &palette);
            div()
                .font_family(mono.clone())
                .text_sm()
                .text_color(palette.card_ink)
                .child(StyledText::new(signature.code).with_highlights(looks))
        });
        let declared = path.is_some() || code.is_some() || signature.is_some();
        let declaration = declared.then(|| {
            div()
                .flex()
                .flex_col()
                .gap(grown(LINE_GAP))
                .children(path)
                .children(code)
                .children(signature)
        });
        let markdown = self.markdown.map(|source| {
            let words = Markdown::new((self.id.clone(), "words"), source)
                .flat_code(true)
                .small(true);
            match self.open.clone() {
                Some(open) => words.on_link(move |address, window, cx| open(address, window, cx)),
                None => words,
            }
        });
        // The sections, a line between each two.
        let mut sections: Vec<AnyElement> = Vec::new();
        for section in [
            problems.map(IntoElement::into_any_element),
            declaration.map(IntoElement::into_any_element),
            markdown.map(IntoElement::into_any_element),
        ]
        .into_iter()
        .flatten()
        {
            if !sections.is_empty() {
                sections.push(rule(&palette).into_any_element());
            }
            sections.push(section);
        }
        let scroll = window
            .use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        let bar = dressed(Scrollbar::vertical(&scroll), &palette).id((self.id.clone(), "bar"));
        let faded = scroll.clone();
        let ground = palette.card.alpha(1.);
        // Painted after the content is laid out: the fade shows while more lies below where the reader stands.
        let fade = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                if faded.max_offset().y + faded.offset().y <= px(END_SLACK) {
                    return;
                }
                let fade = linear_gradient(
                    180.,
                    linear_color_stop(ground.opacity(0.), 0.),
                    linear_color_stop(ground, 1.),
                );
                window.paint_quad(fill(bounds, fade));
            },
        )
        .absolute()
        .bottom_0()
        .h(grown(FADE));
        // Inside the sheet's round corners where the fade reaches its bottom; over a foot the corners are below it.
        let fade = if self.action.is_some() {
            fade.left_0().right_0()
        } else {
            let corner = grown(SHEET_CORNER - SHEET_EDGE);
            fade.left(corner).right(corner)
        };
        let foot = self.action.map(|action| {
            let act = action.act;
            div()
                .flex_none()
                .flex()
                .flex_col()
                .child(rule(&palette))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(grown(FOOT_GAP))
                        .p(grown(FOOT_PAD))
                        .child(
                            Key::new((self.id.clone(), "action"), action.label)
                                .quiet()
                                .small()
                                .leaves_focus()
                                .on_click(move |_, window, cx| act(window, cx)),
                        )
                        .children(action.keys.map(Kbd::new)),
                )
        });
        let hover = self.hover;
        let column = div()
            .flex()
            .flex_col()
            .min_h_0()
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .child(
                        div()
                            .id((self.id.clone(), "scroll"))
                            .flex()
                            .flex_col()
                            .gap(grown(CARD_GAP))
                            .p(grown(CARD_PAD))
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .children(sections),
                    )
                    .child(fade)
                    .child(div().absolute().inset_0().child(bar)),
            )
            .children(foot);
        sheet(&slab)
            .id(self.id.clone())
            .role(Role::Tooltip)
            .aria_label(self.name)
            .occlude()
            .map(|card| match self.most {
                Some(most) => card.max_w(most.width).max_h(most.height),
                None => card.max_w(grown(MOST_WIDTH)).max_h(grown(MOST_HEIGHT)),
            })
            .flex()
            .flex_col()
            // A click on the card is the card's: the editor under it is not pressed, and keeps the focus.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .when_some(hover, |card, hover| {
                card.on_hover(move |over, window, cx| hover(*over, window, cx))
            })
            .child(OnCard::new(column))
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
