//! `Statement` (Q11): the one sentence at a page's top that says what the page is about — "48 % sichtbar." — large,
//! with an optional second sentence in the quiet ink that puts it in context — "Platz 7 von 7.".

use gpui_kit::*;

use crate::shell::Palette;

/// The statement's size and its line, px: large enough to be read across the room, close-set as a headline is.
const SIZE: f32 = 30.;
const LINE: f32 = 36.;
/// The room under the statement before what follows it, px.
const ROOM_BELOW: f32 = 8.;

/// The page's one sentence, and a quieter one beside it.
#[derive(IntoElement)]
pub struct Statement {
    says: SharedString,
    lead: Option<SharedString>,
}

impl Statement {
    /// The page's one sentence: short, with its figure first where it has one.
    pub fn new(says: impl Into<SharedString>) -> Self {
        Self {
            says: says.into(),
            lead: None,
        }
    }

    /// A second sentence in the quiet ink: what the first is measured against, or where it comes from.
    pub fn lead(mut self, lead: impl Into<SharedString>) -> Self {
        self.lead = Some(lead.into());
        self
    }
}

impl RenderOnce for Statement {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let line = |text: SharedString, colour: Hsla| {
            div()
                .text_size(px(SIZE))
                .line_height(px(LINE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colour)
                .child(text)
        };
        div()
            .flex()
            .flex_col()
            .pb(px(ROOM_BELOW))
            .child(line(self.says, palette.ink))
            .children(self.lead.map(|lead| line(lead, palette.quiet)))
    }
}
