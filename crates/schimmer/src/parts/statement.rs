//! `Statement` (Q11): the one sentence at a page's top that says what the page is about — "48 % sichtbar." — large,
//! with an optional second sentence in the quiet ink that puts it in context — "Platz 7 von 7.".

use std::panic::Location;

use gpui_kit::*;

use super::grown;
use crate::shell::Palette;

/// The statement's size unless an app asks for another, px: large enough to lead the page, not so large it shouts.
pub const STATEMENT_SIZE: f32 = 24.;
/// The second sentence's size, as a share of the first's: it stands under it, quieter.
const LEAD_SHARE: f32 = 0.75;
/// The line, as a multiple of the size: close-set, as a headline is.
const LINE_SHARE: f32 = 1.25;
/// The room under the statement before what follows it, px.
const ROOM_BELOW: f32 = 8.;

/// The page's one sentence, and a quieter one beside it.
#[derive(IntoElement)]
pub struct Statement {
    says: SharedString,
    lead: Option<SharedString>,
    size: f32,
    /// Where the app made it: the id of its words.
    at: &'static Location<'static>,
}

impl Statement {
    /// The page's one sentence: short, with its figure first where it has one.
    #[track_caller]
    pub fn new(says: impl Into<SharedString>) -> Self {
        Self {
            says: says.into(),
            lead: None,
            size: STATEMENT_SIZE,
            at: Location::caller(),
        }
    }

    /// Its size, px, where an app wants it larger or smaller than [`STATEMENT_SIZE`]; the second sentence follows.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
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
        let line = |text: SharedString, colour: Hsla, size: f32| {
            div()
                .text_size(grown(size))
                .line_height(grown(size * LINE_SHARE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colour)
                .child(super::words(super::made_at(self.at, &text), text))
        };
        div()
            .flex()
            .flex_col()
            .pb(grown(ROOM_BELOW))
            .child(line(self.says, palette.ink, self.size))
            .children(
                self.lead
                    .map(|lead| line(lead, palette.quiet, self.size * LEAD_SHARE)),
            )
    }
}
