//! A field with suggestions (a combobox): typing narrows a list of options shown under the field — those that begin
//! with what was typed first, then those that hold it. ↓ ↑ light one, Enter takes the lit one, Esc or a click
//! beside the list puts it away until the words change. Nothing is lit until an arrow is pressed, so Enter on what
//! was typed keeps it: the field takes any words, the options only suggest. The focus stays in the field the whole
//! time, so typing goes on while the list is open; a click on an option takes it too.
//!
//! The typing is gpui-kit's; the list is a menu's sheet ([`super::overlay`]), in the same marker. Its keys are
//! taken before the field's own ([`super::intercept`]): with the list open, Enter and Esc reach no dialog around it.

use std::rc::Rc;

use gpui_kit::component::input::InputState;
use gpui_kit::*;

use super::intercept::intercept_keys;
use super::marker::Spots;
use super::overlay::{HANG, MenuItem, SHEET_INSET, WINDOW_ROOM, items, menu_height, sheet};
use super::reading::interface;
use super::{TextField, draw_again, grown};
use crate::shell::Palette;

/// The most options the list shows at once; more wait for more letters.
const MOST_SHOWN: usize = 8;

type Picked = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// What a combobox keeps from frame to frame.
#[derive(Default)]
struct ComboState {
    /// The option under the light, among those shown; none until an arrow is pressed.
    lit: Option<usize>,
    /// The words the light belongs to: when they change, the light goes out.
    lit_for: SharedString,
    /// The words for which the list was put away: it stays away until they change.
    away_for: Option<SharedString>,
    /// Where the field stood when last laid out: the list hangs under it.
    at: Bounds<Pixels>,
}

/// A field with suggestions.
#[derive(IntoElement)]
pub struct Combobox {
    id: ElementId,
    state: Entity<InputState>,
    name: SharedString,
    options: Vec<SharedString>,
    pick: Option<Picked>,
    disabled: bool,
}

impl Combobox {
    /// A field over `state` suggesting `options`, named `name` for a screen reader ("City").
    pub fn new(
        id: impl Into<ElementId>,
        state: &Entity<InputState>,
        name: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            name: name.into(),
            options: options.into_iter().map(Into::into).collect(),
            pick: None,
            disabled: false,
        }
    }

    /// Called with the index among the options of the one taken, after its words were put in the field.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }

    /// Whether it cannot be written in.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The options that suit `typed`, as indices into `options`: those beginning with it, then those holding it, each
/// in their own order, ignoring case; at most [`MOST_SHOWN`]. Nothing typed, or only what is there already, suits
/// nothing: the list would only hide the page.
pub(crate) fn suiting(options: &[SharedString], typed: &str) -> Vec<usize> {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return Vec::new();
    }
    let lower: Vec<String> = options.iter().map(|option| option.to_lowercase()).collect();
    if lower.contains(&typed) {
        return Vec::new();
    }
    let starting = (0..options.len()).filter(|&index| lower[index].starts_with(&typed));
    let holding = (0..options.len())
        .filter(|&index| !lower[index].starts_with(&typed) && lower[index].contains(&typed));
    starting.chain(holding).take(MOST_SHOWN).collect()
}

/// What an open list shows: the words typed, the options shown for them, the one lit.
type Open = (SharedString, Vec<usize>, Option<usize>);

/// Everything a combobox needs to answer a key or a click, read as it stands at that moment.
#[derive(Clone)]
struct Combo {
    state: Entity<ComboState>,
    field: Entity<InputState>,
    options: Rc<Vec<SharedString>>,
    pick: Option<Picked>,
    usable: bool,
}

impl Combo {
    /// What the list shows, if it is open in `window` now.
    fn open(&self, window: &Window, cx: &App) -> Option<Open> {
        if !self.usable || !self.field.focus_handle(cx).is_focused(window) {
            return None;
        }
        let typed = self.field.read(cx).value();
        let shown = suiting(&self.options, &typed);
        let state = self.state.read(cx);
        if shown.is_empty() || state.away_for.as_ref() == Some(&typed) {
            return None;
        }
        let lit = state
            .lit
            .filter(|_| state.lit_for == typed)
            .map(|lit| lit.min(shown.len() - 1));
        Some((typed, shown, lit))
    }

    /// Lights the shown option `lit`, for the words `typed`.
    fn light(&self, lit: usize, typed: SharedString, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.lit = Some(lit);
            state.lit_for = typed;
            cx.notify();
        });
    }

    /// Puts the list away until the words change.
    fn away(&self, cx: &mut App) {
        let typed = self.field.read(cx).value();
        self.state.update(cx, |state, cx| {
            state.away_for = Some(typed);
            state.lit = None;
            cx.notify();
        });
    }

    /// Takes the option `index` (among the options): its words into the field, the list away, the app told.
    fn take(&self, index: usize, window: &mut Window, cx: &mut App) {
        let option = self.options[index].clone();
        self.field
            .update(cx, |field, cx| field.set_value(option.clone(), window, cx));
        self.state.update(cx, |state, cx| {
            state.away_for = Some(option);
            state.lit = None;
            cx.notify();
        });
        if let Some(pick) = &self.pick {
            pick(index, window, cx);
        }
    }

    /// Answers `keystroke` while the list is open: whether it was the list's.
    fn key(&self, keystroke: &Keystroke, window: &mut Window, cx: &mut App) -> bool {
        if keystroke.modifiers.modified() {
            return false;
        }
        let Some((typed, shown, lit)) = self.open(window, cx) else {
            return false;
        };
        let count = shown.len();
        match keystroke.key.as_str() {
            "down" => self.light(lit.map_or(0, |lit| (lit + 1) % count), typed, cx),
            "up" => self.light(
                lit.map_or(count - 1, |lit| (lit + count - 1) % count),
                typed,
                cx,
            ),
            "enter" => match lit {
                Some(lit) => self.take(shown[lit], window, cx),
                // Nothing lit: Enter is the field's, with the words as typed.
                None => return false,
            },
            "escape" => self.away(cx),
            _ => return false,
        }
        true
    }
}

impl RenderOnce for Combobox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let combo = Combo {
            state: window.use_keyed_state(self.id.clone(), cx, |_, _| ComboState::default()),
            field: self.state.clone(),
            options: Rc::new(self.options),
            pick: self.pick,
            usable: !self.disabled,
        };
        let answering = combo.clone();
        intercept_keys(
            (self.id.clone(), "keys"),
            window,
            cx,
            move |keystroke, window, cx| answering.key(keystroke, window, cx),
        );
        let open = combo.open(window, cx);
        let at = combo.state.read(cx).at;
        let expanded = open.is_some();

        let spots = Spots::keyed((self.id.clone(), "spots"), window, cx);
        let sheet_view = open.map(|(_, shown, lit)| {
            let palette = Palette::of(cx).on_card();
            let entries: Vec<MenuItem> = shown
                .iter()
                .map(|&index| MenuItem::new(combo.options[index].clone()))
                .collect();
            let light = {
                let combo = combo.clone();
                Rc::new(move |at: usize, cx: &mut App| {
                    if combo.state.read(cx).lit != Some(at) {
                        let typed = combo.field.read(cx).value();
                        combo.light(at, typed, cx);
                    }
                })
            };
            let taken = {
                let (combo, shown) = (combo.clone(), shown.clone());
                Rc::new(move |at: usize, window: &mut Window, cx: &mut App| {
                    combo.take(shown[at], window, cx);
                })
            };
            let list = items(
                &entries,
                lit.unwrap_or(0),
                None,
                &spots,
                &palette,
                light,
                taken,
            );
            // The first of the list is the marker under the light: without a light, it would sit on the first option
            // as if that were chosen.
            let list = list.into_iter().skip(usize::from(lit.is_none()));
            let outside = combo.clone();
            deferred(interface(
                anchored()
                    .position(point(at.left(), at.bottom() + px(HANG)))
                    .snap_to_window_with_margin(px(WINDOW_ROOM))
                    .child(
                        sheet(&palette)
                            .id((self.id.clone(), "sheet"))
                            .role(Role::ListBox)
                            .occlude()
                            .w(at.size.width)
                            .h(grown(menu_height(entries.len())))
                            .px(grown(SHEET_INSET))
                            .flex()
                            .flex_col()
                            .relative()
                            .children(list)
                            // A press beside the list puts it away; one on the field leaves it.
                            .on_mouse_down_out(move |event, _, cx| {
                                if !at.contains(&event.position) {
                                    outside.away(cx);
                                }
                            }),
                    ),
            ))
            .with_priority(1)
        });

        let (measured, hangs) = (combo.state.clone(), sheet_view.is_some());
        div()
            .id(self.id.clone())
            .role(Role::ComboBox)
            .aria_label(self.name.clone())
            .aria_expanded(expanded)
            .relative()
            .w_full()
            .child(
                TextField::new(&self.state)
                    .name(self.name)
                    .disabled(self.disabled),
            )
            .child(
                canvas(
                    move |bounds, window, cx| {
                        // An open list hangs from where the field stands now: a field that moved draws it anew.
                        if measured.read(cx).at != bounds {
                            measured.update(cx, |combo, _| combo.at = bounds);
                            if hangs {
                                draw_again(&measured, window, cx);
                            }
                        }
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .children(sheet_view)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::SharedString;

    use super::{MOST_SHOWN, suiting};

    fn options(words: &[&'static str]) -> Vec<SharedString> {
        words.iter().map(|word| SharedString::from(*word)).collect()
    }

    #[test]
    fn options_beginning_with_the_words_come_before_those_holding_them() {
        let cities = options(&["Hamburg", "Bamberg", "Berlin", "Augsburg", "Bern"]);
        assert_eq!(suiting(&cities, "ber"), vec![2, 4, 1]);
        assert_eq!(suiting(&cities, "BURG"), vec![0, 3]);
    }

    #[test]
    fn nothing_typed_or_an_option_typed_whole_suits_nothing() {
        let cities = options(&["Berlin", "Bern"]);
        assert!(suiting(&cities, "  ").is_empty());
        assert!(suiting(&cities, "bern").is_empty());
    }

    #[test]
    fn the_list_shows_a_few_at_most() {
        let many: Vec<SharedString> = (0..20)
            .map(|n| SharedString::from(format!("a{n}")))
            .collect();
        assert_eq!(suiting(&many, "a").len(), MOST_SHOWN);
    }
}
