//! Fields: wells to write in (Q14), a shade deeper than their slab, as pills for one line and with corners for
//! several. A text field, a text area, a search field (its sign before the words, a × to empty it) and a number field
//! with − and + beside its figure. The editing is gpui-kit's; the frame and the ink are Schimmer's — the words wear
//! the palette's ink, so an app's own colours (Q22) reach them too.

use gpui_kit::assets::IconName;
use gpui_kit::base::input::{InputBaseState, InputEditorStyle, InputModeKind};
use gpui_kit::base::{Button as BaseButton, NumberInput as BaseNumberInput};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::{Icon, Sizable as _, ThemeStyled as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{CONTROL_HEIGHT, DISABLED, HOVER_VEIL, Inert as _, PRESS_VEIL, bounds, grown};
use crate::shell::{Palette, hold_still};

/// The room between the well's edge and what it holds, px.
const INSET: f32 = 4.;
/// The room before a field's first word or sign, px: a pill's round end wants more than a corner.
const LEAD: f32 = 10.;
/// The corner of a field of several lines, px: a pill only suits one line.
const AREA_CORNER: f32 = 14.;
/// The room between a field's sign and its words, px.
const SIGN_GAP: f32 = 6.;
/// How a selection shows: the chosen colour, faint enough to read the words through it.
const SELECTION: f32 = 0.24;
/// A number field's width, px: room for a few figures between its keys.
const NUMBER_WIDTH: f32 = 128.;
/// The width of a field's edge, px at the words' own size.
const EDGE_WIDTH: f32 = 1.;
/// The side of the − and + keys in a number field, px: as far from the edge above and below as beside.
const STEP_KEY: f32 = CONTROL_HEIGHT - 2. * (INSET + EDGE_WIDTH);

/// The words of the field `state` in the palette's ink. gpui-kit's input paints them in its theme's colours and sets
/// those again whenever it is drawn; this paints them over between drawing and painting, so it stands before the
/// input among its siblings.
pub(super) fn inked<M: InputModeKind + 'static>(
    state: &Entity<InputBaseState<M>>,
    palette: Palette,
) -> impl IntoElement {
    let state = state.clone();
    canvas(
        move |_, _, cx| {
            state.update(cx, |state, _| {
                state.set_editor_style(InputEditorStyle {
                    foreground: palette.ink,
                    muted_foreground: palette.quiet,
                    caret: palette.ink,
                    selection: palette.chosen.opacity(SELECTION),
                    ..InputEditorStyle::default()
                });
            });
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_0()
}

/// The well every field of one line sits in, within its bounds — in the colour of danger where what is written in it
/// is wrong. The edge is always there, so the words do not move when it changes.
fn well(
    palette: Palette,
    focused: bool,
    disabled: bool,
    invalid: bool,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    div()
        .relative()
        .flex()
        .items_center()
        .h(grown(CONTROL_HEIGHT))
        .px(grown(INSET))
        .rounded_full()
        .bg(palette.well)
        .border_1()
        .border_color(edge_of(&palette, invalid))
        .text_color(palette.ink)
        .when(disabled, |well| {
            well.inert().cursor_not_allowed().opacity(DISABLED)
        })
        .when(focused, |well| well.focus_ring_style(window, cx))
        // The ring tints the edge it finds; a fault keeps its colour under it.
        .when(invalid && focused, |well| well.border_color(palette.danger))
        // Words are selected by dragging: in a float, that must not move the window.
        .on_mouse_down(MouseButton::Left, |_, _, cx| hold_still(cx))
}

/// The edge of a field's well: its bounds, or the colour of danger where what is written in it is wrong.
fn edge_of(palette: &Palette, invalid: bool) -> Hsla {
    if invalid {
        palette.danger
    } else {
        bounds(palette)
    }
}

/// A field for one line of text.
#[derive(IntoElement)]
pub struct TextField {
    state: Entity<InputState>,
    name: Option<SharedString>,
    icon: Option<IconName>,
    clearable: bool,
    disabled: bool,
    invalid: bool,
}

impl TextField {
    /// A field over `state`, which holds its text and its placeholder.
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            name: None,
            icon: None,
            clearable: false,
            disabled: false,
            invalid: false,
        }
    }

    /// What a screen reader calls it, when no label stands beside it and its placeholder does not say.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// A sign before its words: what the field is for.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A × at its end while it holds words, to empty it.
    pub fn clearable(mut self) -> Self {
        self.clearable = true;
        self
    }

    /// Whether it cannot be written in: it shows its words, fainter.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether what is written in it is wrong: its well wears an edge in the colour of danger. The app says why
    /// beside it (`FormField::fault`).
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let focused = self.state.focus_handle(cx).is_focused(window);
        well(palette, focused, self.disabled, self.invalid, window, cx)
            .w_full()
            .pl(grown(LEAD))
            .child(inked(&self.state, palette))
            .child(
                Input::new(&self.state)
                    .small()
                    .appearance(false)
                    .disabled(self.disabled)
                    .cleanable(self.clearable)
                    .gap(grown(SIGN_GAP))
                    .when_some(self.name, |input, name| input.aria_label(name))
                    .when_some(self.icon, |input, icon| {
                        input.prefix(Icon::new(icon).small().text_color(palette.quiet))
                    }),
            )
    }
}

/// A field to search with: a text field with the sign of searching and a × to empty it.
#[derive(IntoElement)]
pub struct SearchField {
    field: TextField,
}

impl SearchField {
    /// A search field over `state`, named `name` for a screen reader ("Suchen", "Stimmen suchen").
    pub fn new(state: &Entity<InputState>, name: impl Into<SharedString>) -> Self {
        Self {
            field: TextField::new(state)
                .name(name)
                .icon(IconName::Search)
                .clearable(),
        }
    }

    /// Whether it cannot be written in.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.field = self.field.disabled(disabled);
        self
    }
}

impl RenderOnce for SearchField {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.field
    }
}

/// A field for a password: a text field whose words show as dots, with a key at its end that shows them and hides
/// them again. Its state is made masked (`InputState::masked(true)`); the key turns the mask over.
#[derive(IntoElement)]
pub struct PasswordField {
    id: ElementId,
    state: Entity<InputState>,
    name: SharedString,
    show: SharedString,
    hide: SharedString,
    disabled: bool,
    invalid: bool,
}

impl PasswordField {
    /// A field over `state`, named `name` for a screen reader ("Passwort"); its key is named `show` while the words
    /// are hidden ("Passwort zeigen") and `hide` while they show ("Passwort verbergen").
    pub fn new(
        id: impl Into<ElementId>,
        state: &Entity<InputState>,
        name: impl Into<SharedString>,
        show: impl Into<SharedString>,
        hide: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            name: name.into(),
            show: show.into(),
            hide: hide.into(),
            disabled: false,
            invalid: false,
        }
    }

    /// Whether it cannot be written in.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether what is written in it is wrong, as on a text field.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
}

impl RenderOnce for PasswordField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let focused = self.state.focus_handle(cx).is_focused(window);
        // gpui-base keeps the mask without telling it: the field keeps whether its words show, beginning hidden.
        // Made anew — the first time, or after the page was away — it hides again, whatever the state was left at.
        let masked = self.state.clone();
        let shows = window.use_keyed_state((self.id.clone(), "shows"), cx, move |window, cx| {
            masked.update(cx, |state, cx| state.set_masked(true, window, cx));
            false
        });
        let hidden = !*shows.read(cx);
        let state = self.state.clone();
        well(palette, focused, self.disabled, self.invalid, window, cx)
            .w_full()
            .pl(grown(LEAD))
            .child(inked(&self.state, palette))
            .child(
                Input::new(&self.state)
                    .small()
                    .appearance(false)
                    .disabled(self.disabled)
                    .aria_label(self.name),
            )
            .child(
                super::Key::icon_only(
                    (self.id, "reveal"),
                    if hidden {
                        IconName::Eye
                    } else {
                        IconName::EyeOff
                    },
                    if hidden { self.show } else { self.hide },
                )
                .quiet()
                .disabled(self.disabled)
                .on_click(move |_, window, cx| {
                    let show = !*shows.read(cx);
                    shows.update(cx, |shows, cx| {
                        *shows = show;
                        cx.notify();
                    });
                    state.update(cx, |state, cx| state.set_masked(!show, window, cx));
                }),
            )
    }
}

/// A field for several lines of text: the same well, with corners instead of a pill.
#[derive(IntoElement)]
pub struct TextArea {
    state: Entity<TextareaState>,
    name: Option<SharedString>,
    disabled: bool,
    invalid: bool,
}

impl TextArea {
    /// A field over `state`, which holds its text, its placeholder and how many rows it shows.
    pub fn new(state: &Entity<TextareaState>) -> Self {
        Self {
            state: state.clone(),
            name: None,
            disabled: false,
            invalid: false,
        }
    }

    /// What a screen reader calls it, when no label stands beside it and its placeholder does not say.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Whether it cannot be written in.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether what is written in it is wrong: an edge in the colour of danger, as on a text field.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }
}

impl RenderOnce for TextArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let focused = self.state.focus_handle(cx).is_focused(window);
        div()
            .relative()
            .w_full()
            .p(grown(INSET))
            .rounded(grown(AREA_CORNER))
            .bg(palette.well)
            .border_1()
            .border_color(edge_of(&palette, self.invalid))
            .text_color(palette.ink)
            .when(self.disabled, |area| {
                area.inert().cursor_not_allowed().opacity(DISABLED)
            })
            .when(focused, |area| area.focus_ring_style(window, cx))
            .when(self.invalid && focused, |area| {
                area.border_color(palette.danger)
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| hold_still(cx))
            .child(inked(&self.state, palette))
            .child(
                Textarea::new(&self.state)
                    .appearance(false)
                    .disabled(self.disabled)
                    .when_some(self.name, |area, name| area.aria_label(name)),
            )
    }
}

/// A field for a number, with − and + beside it; ↑ and ↓ step it too. Its state says the step and the bounds
/// (`InputState::step`, `min`, `max`); its owner listens to the state's input events.
#[derive(IntoElement)]
pub struct NumberField {
    state: Entity<InputState>,
    name: SharedString,
    steps: (SharedString, SharedString),
    disabled: bool,
}

impl NumberField {
    /// A number field over `state`, named `name` for a screen reader.
    pub fn new(state: &Entity<InputState>, name: impl Into<SharedString>) -> Self {
        Self {
            state: state.clone(),
            name: name.into(),
            steps: ("−".into(), "+".into()),
            disabled: false,
        }
    }

    /// What a screen reader calls its − and + keys ("Weniger", "Mehr"); without them, the signs themselves.
    pub fn steps(mut self, less: impl Into<SharedString>, more: impl Into<SharedString>) -> Self {
        self.steps = (less.into(), more.into());
        self
    }

    /// Whether it cannot be changed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// A − or + key of a number field: round, inside the well, a little lighter or darker under the pointer.
fn step_key(
    key: BaseButton,
    icon: IconName,
    name: SharedString,
    palette: Palette,
    usable: bool,
) -> BaseButton {
    key.accessibility_label(name)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(grown(STEP_KEY))
        .rounded_full()
        .text_color(palette.ink)
        .when(usable, |key| {
            key.cursor_pointer()
                .hover(move |style| style.bg(palette.ink.opacity(HOVER_VEIL)))
                .active(move |style| style.bg(palette.ink.opacity(PRESS_VEIL)))
        })
        .child(Icon::new(icon).small())
}

impl RenderOnce for NumberField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let focused = self.state.focus_handle(cx).is_focused(window);
        let usable = !self.disabled;
        let (less, more) = self.steps;
        well(palette, focused, self.disabled, false, window, cx)
            .flex_none()
            .w(grown(NUMBER_WIDTH))
            .child(inked(&self.state, palette))
            .child(
                BaseNumberInput::new(&self.state)
                    .disabled(self.disabled)
                    .accessibility_label(self.name)
                    .size_full()
                    .decrement_button(move |key| {
                        step_key(key, IconName::Minus, less, palette, usable)
                    })
                    .increment_button(move |key| {
                        step_key(key, IconName::Plus, more, palette, usable)
                    })
                    .input(
                        Input::new(&self.state)
                            .small()
                            .appearance(false)
                            .disabled(self.disabled)
                            .h_full()
                            .text_align(TextAlign::Center),
                    ),
            )
    }
}
