//! Forms: a field with its label, a help text under it and the fault the app found in what was written
//! ([`FormField`]), and a form that sets fields one under the other with their labels above, or — where it was asked
//! to and has the room — with their labels in a column of their own beside them ([`Form`]).
//!
//! Schimmer checks nothing: the app says what is wrong, in its own words, and marks the control itself
//! (`TextField::invalid`). The fault takes the help text's place, so a field never grows by two lines at once; it is
//! an alert to a screen reader, heard as it appears. A form's labels in the column beside appear from its second
//! frame on: the first measures the room.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{draw_again, grown, words_scale};
use crate::shell::Palette;

/// The room between a label, its control and the words under it, px.
const LABEL_GAP: f32 = 6.;
/// The room between two fields of a form, px.
const FIELD_GAP: f32 = 18.;
/// The column of labels beside the fields, px, unless the form is told otherwise.
const LABEL_COLUMN: f32 = 180.;
/// The room between the column of labels and the fields, px.
const COLUMN_GAP: f32 = 20.;
/// The least room the fields keep beside the column of labels, px: with less, labels stand above.
const FIELDS_MIN: f32 = 280.;
/// How far a label beside its field sits down, px: level with the words in a control of one line.
const LABEL_DROP: f32 = 7.;
/// How much the room must change, px, before it is measured anew.
const REMEASURE: f32 = 0.5;
/// The room between a label and its `*`, px.
const REQUIRED_GAP: f32 = 2.;
/// What marks a field that must be filled: a sign every system's forms know.
const REQUIRED: &str = "*";

/// Where a field's label stands.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    Above,
    /// In a column this wide, px.
    Beside(f32),
}

/// A field of a form: its label, its control, and under it a help text or a fault.
#[derive(IntoElement)]
pub struct FormField {
    label: SharedString,
    control: AnyElement,
    help: Option<SharedString>,
    fault: Option<SharedString>,
    required: bool,
    place: Place,
    /// Its id among the fields of its form; a field alone is known by its label.
    id: Option<ElementId>,
}

impl FormField {
    /// A field labelled `label` ("E-Mail") around `control` — a text field, a choice, a switch. Give the control the
    /// same name for a screen reader: GPUI does not tie a label to its control.
    pub fn new(label: impl Into<SharedString>, control: impl IntoElement) -> Self {
        Self {
            label: label.into(),
            control: control.into_any_element(),
            help: None,
            fault: None,
            required: false,
            place: Place::Above,
            id: None,
        }
    }

    /// A line under the control that says what belongs in it.
    pub fn help(mut self, help: impl Into<SharedString>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// What is wrong with what was written, shown in place of the help text. While nothing is, leave it out:
    /// `.when_some(fault, |field, fault| field.fault(fault))`.
    pub fn fault(mut self, fault: impl Into<SharedString>) -> Self {
        self.fault = Some(fault.into());
        self
    }

    /// Whether it must be filled: its label wears a `*`.
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }
}

impl RenderOnce for FormField {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let id = self
            .id
            .unwrap_or_else(|| ElementId::from(self.label.clone()));
        let label = div()
            .flex()
            .gap(grown(REQUIRED_GAP))
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .text_color(palette.ink)
            .child(super::words((id.clone(), "label"), self.label))
            .when(self.required, |label| {
                label.child(div().text_color(palette.quiet).child(REQUIRED))
            });
        let under = match (self.fault, self.help) {
            (Some(fault), _) => Some(
                div()
                    .id((id.clone(), "fault"))
                    .role(Role::Alert)
                    .flex()
                    .items_center()
                    .gap(grown(LABEL_GAP))
                    .text_xs()
                    .text_color(palette.danger)
                    .child(Icon::new(IconName::TriangleAlert).xsmall().flex_none())
                    // As wide as is left, so a long one breaks: words alone are never narrower than their line.
                    .child(div().min_w_0().child(super::words("text", fault)))
                    .into_any_element(),
            ),
            (None, Some(help)) => Some(
                div()
                    .text_xs()
                    .text_color(palette.quiet)
                    .child(super::words((id.clone(), "help"), help))
                    .into_any_element(),
            ),
            (None, None) => None,
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(grown(LABEL_GAP))
            .min_w_0()
            .child(self.control)
            .children(under);
        match self.place {
            Place::Above => div()
                .flex()
                .flex_col()
                .gap(grown(LABEL_GAP))
                .w_full()
                .child(label)
                .child(body),
            Place::Beside(column) => div()
                .flex()
                .items_start()
                .gap(grown(COLUMN_GAP))
                .w_full()
                .child(label.flex_none().w(grown(column)).pt(grown(LABEL_DROP)))
                .child(body.flex_1()),
        }
    }
}

/// A form: fields one under the other.
#[derive(IntoElement)]
pub struct Form {
    id: ElementId,
    fields: Vec<FormField>,
    beside: Option<f32>,
}

impl Form {
    /// An empty form.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            fields: Vec::new(),
            beside: None,
        }
    }

    /// A field at its end.
    pub fn field(mut self, field: FormField) -> Self {
        self.fields.push(field);
        self
    }

    /// Fields at its end.
    pub fn fields(mut self, fields: impl IntoIterator<Item = FormField>) -> Self {
        self.fields.extend(fields);
        self
    }

    /// Its labels in a column of their own beside the fields, `column` px wide (180 px for `None`) — where the form
    /// has room for it and the fields beside; with less, they stand above as before.
    pub fn labels_beside(mut self, column: Option<f32>) -> Self {
        self.beside = Some(column.unwrap_or(LABEL_COLUMN));
        self
    }
}

/// Where the labels of a form `width` px wide stand, asked for beside in a column `beside` px wide.
fn place(beside: Option<f32>, width: f32) -> Place {
    match beside {
        Some(column) if width >= column + COLUMN_GAP + FIELDS_MIN => Place::Beside(column),
        _ => Place::Above,
    }
}

impl RenderOnce for Form {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let width = window.use_keyed_state(self.id.clone(), cx, |_, _| 0_f32);
        // Measured in the window's pixels; the column and the gap are lengths at the words' own size.
        let place = place(self.beside, *width.read(cx) / words_scale(window));
        let form_id = self.id.clone();
        div()
            .id(self.id)
            .role(Role::Form)
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .gap(grown(FIELD_GAP))
            .children(
                self.fields
                    .into_iter()
                    .enumerate()
                    .map(|(index, field)| FormField {
                        place,
                        id: Some(ElementId::from((
                            form_id.clone(),
                            SharedString::from(index.to_string()),
                        ))),
                        ..field
                    }),
            )
            // Its own width, kept for the next frame: a form inside a narrow slab sets its labels above.
            .when(self.beside.is_some(), |form| {
                form.child(
                    canvas(
                        move |bounds, window, cx| {
                            let now = f32::from(bounds.size.width);
                            if (*width.read(cx) - now).abs() >= REMEASURE {
                                width.update(cx, |width, _| *width = now);
                                draw_again(&width, window, cx);
                            }
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{
        AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
        Render, SharedString, Styled as _, TestAppContext, VisualTestContext, Window,
        WindowOptions, div, px,
    };

    use super::{COLUMN_GAP, FIELDS_MIN, FormField, Place, place};
    use crate::parts::{Check, Facts, Radio, Radios};
    use crate::testing::Opened as _;

    /// Parts with words beside something, each in 200 px.
    struct Narrow(SharedString);

    const PARTS: [&str; 4] = ["fault", "fact", "check", "radio"];

    impl Render for Narrow {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let said = &self.0;
            let radio = Radios::new("radios", "Wahl", [Radio::new(said.clone())]);
            let parts = [
                FormField::new("Name", div())
                    .fault(said.clone())
                    .into_any_element(),
                Facts::new("facts")
                    .column(60.)
                    .fact("Pfad", said.clone())
                    .into_any_element(),
                Check::new("check", said.clone()).into_any_element(),
                radio.into_any_element(),
            ];
            div().w(px(200.)).flex().flex_col().children(
                PARTS
                    .into_iter()
                    .zip(parts)
                    .map(|(name, part)| div().debug_selector(move || name.into()).child(part)),
            )
        }
    }

    #[gpui_kit::test]
    fn words_longer_than_the_room_break_in_it(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            crate::parts::words_at_own_size(cx);
        });
        let heights = |said: &'static str| -> [Pixels; 4] {
            let window = cx
                .update(|cx| {
                    gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                        cx.new(|_| Narrow(said.into()))
                    })
                })
                .opened(cx)
                .0;
            let mut visual = VisualTestContext::from_window(window, cx);
            visual.run_until_parked();
            PARTS.map(|name| visual.debug_bounds(name).expect("it is drawn").size.height)
        };
        let short = heights("Kurz.");
        let long =
            heights("Ein Satz, der in zweihundert Pixeln ganz sicher nicht auf eine Zeile passt.");
        for ((name, short), long) in PARTS.into_iter().zip(short).zip(long) {
            assert!(long > short + px(10.), "{name}: {long:?} after {short:?}");
        }
    }

    #[test]
    fn labels_stand_beside_only_where_asked_and_where_there_is_room() {
        assert_eq!(place(None, 2000.), Place::Above);
        assert_eq!(
            place(Some(180.), 180. + COLUMN_GAP + FIELDS_MIN),
            Place::Beside(180.)
        );
        assert_eq!(
            place(Some(180.), 180. + COLUMN_GAP + FIELDS_MIN - 1.),
            Place::Above
        );
        assert_eq!(place(Some(180.), 0.), Place::Above, "before it is measured");
    }
}
