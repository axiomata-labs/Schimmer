//! Several words as chips inside one field (a tag input): what was written becomes a chip on Enter or a comma; ⌫ in
//! the empty field takes the last chip away; each chip's × takes it away too. The chips are the app's: it keeps the
//! list, adds what it is asked to add (or refuses — a word twice, a word too long) and draws again. Every chip and
//! the field are stops for the Tab key.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Sizable as _, ThemeStyled as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::intercept::intercept_keys;
use super::{CONTROL_HEIGHT, Chip, DISABLED, Inert as _, bounds, grown};
use crate::shell::{Palette, hold_still};

/// The room inside the well and between its chips, px.
const TAGS_INSET: f32 = 4.;
const TAGS_GAP: f32 = 6.;
/// The corner of the well once its chips wrap to a second line, px: a pill suits one line only.
const TAGS_CORNER: f32 = 16.;
/// The least width left for typing beside the chips, px.
const TYPING_MIN: f32 = 120.;
/// What ends a word besides Enter.
const SEPARATOR: &str = ",";

type Added = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;
type Removed = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A field of chips.
#[derive(IntoElement)]
pub struct Tags {
    id: ElementId,
    state: Entity<InputState>,
    name: SharedString,
    remove_name: SharedString,
    tags: Vec<SharedString>,
    add: Option<Added>,
    remove: Option<Removed>,
    disabled: bool,
}

impl Tags {
    /// A field over `state` (where the next word is typed) showing `tags`, named `name` for a screen reader
    /// ("Schlagwörter"); each chip's × is named `remove_name` followed by the chip's word ("Entfernen: Jazz").
    pub fn new(
        id: impl Into<ElementId>,
        state: &Entity<InputState>,
        name: impl Into<SharedString>,
        remove_name: impl Into<SharedString>,
        tags: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            name: name.into(),
            remove_name: remove_name.into(),
            tags: tags.into_iter().map(Into::into).collect(),
            add: None,
            remove: None,
            disabled: false,
        }
    }

    /// Called with a word to add, already trimmed and never empty; the field is emptied before.
    pub fn on_add(mut self, add: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.add = Some(Rc::new(add));
        self
    }

    /// Called with the index of a chip to take away.
    pub fn on_remove(mut self, remove: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.remove = Some(Rc::new(remove));
        self
    }

    /// Whether it cannot be written in, nor its chips taken away.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The word `typed` holds, ready to be a chip: trimmed and without the separator, or `None` if nothing is left.
pub(crate) fn word(typed: &str) -> Option<SharedString> {
    let word = typed.trim().trim_end_matches(SEPARATOR).trim();
    (!word.is_empty()).then(|| SharedString::from(word.to_string()))
}

/// Adds what `field` holds and empties it.
fn add_typed(
    field: &Entity<InputState>,
    add: Option<&Added>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let typed = field.read(cx).value();
    let Some(word) = word(&typed) else {
        return false;
    };
    field.update(cx, |field, cx| field.set_value("", window, cx));
    if let Some(add) = add {
        add(word, window, cx);
    }
    true
}

impl RenderOnce for Tags {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let focused = self.state.focus_handle(cx).is_focused(window);
        let usable = !self.disabled;
        let count = self.tags.len();
        let chips = self.tags.iter().enumerate().map(|(index, tag)| {
            let remove = self.remove.clone();
            Chip::new(
                (self.id.clone(), SharedString::from(format!("tag-{index}"))),
                tag.clone(),
            )
            .disabled(!usable)
            .when(usable, |chip| {
                chip.on_remove(
                    format!("{}: {}", self.remove_name, tag),
                    move |window, cx| {
                        if let Some(remove) = &remove {
                            remove(index, window, cx);
                        }
                    },
                )
            })
        });
        // Its keys come before the field's own: Enter makes a chip and reaches no form or dialog around it.
        {
            let (field, add, remove) = (self.state.clone(), self.add.clone(), self.remove.clone());
            // How many chips are left: a held ⌫ repeats faster than the app draws, and must not take one twice.
            let left = Rc::new(Cell::new(count));
            intercept_keys(
                (self.id.clone(), "keys"),
                window,
                cx,
                move |keystroke, window, cx| {
                    if !usable
                        || keystroke.modifiers.modified()
                        || !field.focus_handle(cx).is_focused(window)
                    {
                        return false;
                    }
                    if keystroke.key_char.as_deref() == Some(SEPARATOR) {
                        // A comma is never typed into the field: it ends a word, or does nothing.
                        add_typed(&field, add.as_ref(), window, cx);
                        return true;
                    }
                    match keystroke.key.as_str() {
                        "enter" => add_typed(&field, add.as_ref(), window, cx),
                        "backspace" if field.read(cx).value().is_empty() && left.get() > 0 => {
                            left.set(left.get() - 1);
                            if let Some(remove) = &remove {
                                remove(left.get(), window, cx);
                            }
                            true
                        }
                        _ => false,
                    }
                },
            );
        }
        let typing = self.state.focus_handle(cx);
        div()
            .id(self.id.clone())
            .role(Role::Group)
            .aria_label(self.name.clone())
            .relative()
            .w_full()
            .min_h(grown(CONTROL_HEIGHT))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(grown(TAGS_GAP))
            .p(grown(TAGS_INSET))
            .rounded(grown(TAGS_CORNER))
            .bg(palette.well)
            .border_1()
            .border_color(bounds(&palette))
            .text_color(palette.ink)
            .when(!usable, |field| {
                field.inert().cursor_not_allowed().opacity(DISABLED)
            })
            .when(focused, |field| field.focus_ring_style(window, cx))
            // A press on the well, beside its chips, is a press on the field: it takes the focus there.
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                hold_still(cx);
                if usable {
                    window.focus(&typing, cx);
                }
            })
            .children(chips)
            .child(
                div().flex_1().min_w(grown(TYPING_MIN)).child(
                    Input::new(&self.state)
                        .small()
                        .appearance(false)
                        .disabled(self.disabled)
                        .aria_label(self.name),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::word;

    #[test]
    fn a_word_is_trimmed_and_loses_its_comma_and_nothing_is_no_word() {
        assert_eq!(word("  Jazz ").as_deref(), Some("Jazz"));
        assert_eq!(word("Jazz,").as_deref(), Some("Jazz"));
        assert_eq!(word(" , "), None);
        assert_eq!(word(""), None);
    }
}
