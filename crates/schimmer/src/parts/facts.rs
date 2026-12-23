//! Facts: a list of terms and what they are — "Größe 2,4 MB", "Erstellt 3. Mai" — the term quiet in a column of
//! its own, the value in the ink beside it. A value may be words or a part (a badge, a link). To a screen reader it
//! is a description list of terms and their definitions. Where its slab is narrow, a value wraps under its own
//! width; the column of terms keeps its width.

use gpui_kit::*;

use super::grown;
use crate::shell::Palette;

/// The column of terms, px, unless the list is told otherwise.
const TERM_COLUMN: f32 = 140.;
/// The room between a term and its value, px.
const TERM_GAP: f32 = 16.;
/// The room between two facts, px.
const FACT_GAP: f32 = 10.;

/// A list of facts.
#[derive(IntoElement)]
pub struct Facts {
    id: ElementId,
    facts: Vec<(SharedString, AnyElement)>,
    column: f32,
}

impl Facts {
    /// An empty list.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            facts: Vec::new(),
            column: TERM_COLUMN,
        }
    }

    /// A fact at its end: `term` ("Größe") and its `value` — words, or a part.
    pub fn fact(mut self, term: impl Into<SharedString>, value: impl IntoElement) -> Self {
        self.facts.push((term.into(), value.into_any_element()));
        self
    }

    /// How wide the column of terms is, px.
    pub fn column(mut self, column: f32) -> Self {
        self.column = column;
        self
    }
}

impl RenderOnce for Facts {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let column = self.column;
        let id = self.id.clone();
        div()
            .id(self.id)
            .role(Role::DescriptionList)
            .flex()
            .flex_col()
            .gap(grown(FACT_GAP))
            .text_sm()
            .children(
                self.facts
                    .into_iter()
                    .enumerate()
                    .map(|(index, (term, value))| {
                        div()
                            .flex()
                            .items_start()
                            .gap(grown(TERM_GAP))
                            .child(
                                div()
                                    .id((id.clone(), SharedString::from(format!("term-{index}"))))
                                    .role(Role::Term)
                                    .flex_none()
                                    .w(grown(column))
                                    .text_color(palette.quiet)
                                    .child(term),
                            )
                            .child(
                                div()
                                    .id((id.clone(), SharedString::from(format!("value-{index}"))))
                                    .role(Role::Definition)
                                    .flex_1()
                                    .min_w_0()
                                    // A part given as the value keeps its own width: a badge is no bar.
                                    .flex()
                                    .flex_wrap()
                                    .text_color(palette.ink)
                                    // Words longer than the room break in it.
                                    .child(div().min_w_0().child(value)),
                            )
                    }),
            )
    }
}
