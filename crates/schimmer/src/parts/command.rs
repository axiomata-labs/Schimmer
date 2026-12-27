//! The command palette: everything an app can do, found by typing. It stands in the upper middle of the window over a
//! dimmed page — a field above, the commands that fit what was typed under it, each with its keys ([`Kbd`]) and in
//! its group. ↓ ↑ light one, Enter does it, Escape or a press on the dimmed page closes it; the focus stays in the
//! field the whole time, and comes back where it was when it closes. The app opens it — usually on ⌘K, bound by the
//! app — and keeps whether it is open.
//!
//! Its keys are taken before the field's own ([`super::intercept`]): Enter does the command, and reaches no form.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::back::Back;
use super::intercept::intercept_keys;
use super::marker::{Spots, Way};
use super::overlay::{
    ITEM_CORNER, ITEM_GAP, ITEM_HEIGHT, ITEM_PAD, SHEET_INSET, WINDOW_ROOM, roomed, sheet,
};
use super::reading::interface;
use super::{DISABLED, Kbd, grown, line, words};
use crate::motion::{RISE, Turning};
use crate::shell::{MARGIN, OnCard, Palette, SLAB_RADIUS};

/// The palette's width, px.
const PALETTE_WIDTH: f32 = 560.;
/// Where it stands: this share of the window's height above it.
const PALETTE_TOP: f32 = 0.16;
/// The room round its field, px.
const FIELD_PAD: f32 = 12.;
/// The room over and under the quiet line at its foot, px.
const FOOT_PAD: f32 = 8.;
/// The tallest its list grows before it scrolls, px.
const LIST_MOST: f32 = 340.;
/// The height of a group's name over its commands, px.
const GROUP_HEIGHT: f32 = 26.;

type Run = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type Closed = Rc<dyn Fn(&mut Window, &mut App)>;

/// A command the palette offers.
#[derive(Clone, Debug)]
pub struct Command {
    label: SharedString,
    group: Option<SharedString>,
    keys: Option<SharedString>,
    icon: Option<IconName>,
    disabled: bool,
}

impl Command {
    /// A command that says `label` ("Neue Stimme").
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            group: None,
            keys: None,
            icon: None,
            disabled: false,
        }
    }

    /// The group it stands in ("Stimmen"): commands of a group stand together, under its name, in their order.
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// The keys that do it too, as a key binding is written ("cmd-n").
    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.keys = Some(keys.into());
        self
    }

    /// A sign before its words.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Whether it cannot be done now: it is shown, fainter, and the light passes it by.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The commands that fit `typed`, as indices into `commands`: every word typed is in its words or its group's,
/// ignoring case. Those whose words begin with what was typed come first, then those with a word beginning so, then
/// the rest, each in their order; groups then stand together in the order they first come.
pub(crate) fn fitting(commands: &[Command], typed: &str) -> Vec<usize> {
    let typed = typed.trim().to_lowercase();
    let words: Vec<&str> = typed.split_whitespace().collect();
    let mut ranked: Vec<(usize, usize)> = commands
        .iter()
        .enumerate()
        .filter_map(|(index, command)| {
            let label = command.label.to_lowercase();
            let group = command.group.as_deref().unwrap_or_default().to_lowercase();
            let fits = words
                .iter()
                .all(|word| label.contains(word) || group.contains(word));
            if !fits {
                return None;
            }
            let rank = if typed.is_empty() || label.starts_with(&typed) {
                0
            } else if label
                .split_whitespace()
                .any(|part| part.starts_with(&typed))
            {
                1
            } else {
                2
            };
            Some((rank, index))
        })
        .collect();
    ranked.sort_by_key(|&(rank, index)| (rank, index));
    // The groups stand together, in the order the ranking first shows them.
    let mut groups: Vec<Option<&SharedString>> = Vec::new();
    for &(_, index) in &ranked {
        let group = commands[index].group.as_ref();
        if !groups.contains(&group) {
            groups.push(group);
        }
    }
    ranked.sort_by_key(|&(rank, index)| {
        let group = commands[index].group.as_ref();
        (groups.iter().position(|seen| *seen == group), rank, index)
    });
    ranked.into_iter().map(|(_, index)| index).collect()
}

/// The child of the list to bring into view for the `at`th of `shown`: a group's name stands before its first command.
/// For the very first it is the list's top, with its group's name.
fn child_of(commands: &[Command], shown: &[usize], at: usize) -> usize {
    if shown.is_empty() || at == 0 {
        return 1;
    }
    let names = (0..=at.min(shown.len().saturating_sub(1)))
        .filter(|&place| {
            let group = commands[shown[place]].group.as_ref();
            group.is_some() && (place == 0 || commands[shown[place - 1]].group.as_ref() != group)
        })
        .count();
    // The marker is the list's first child.
    1 + at + names
}

/// The `at`th of `shown` that the light goes to from `lit` by `key`: round, passing by what cannot be done.
fn walked(commands: &[Command], shown: &[usize], lit: usize, forward: bool) -> Option<usize> {
    let count = shown.len();
    (1..=count)
        .map(|step| {
            if forward {
                (lit + step) % count
            } else {
                (lit + count * 2 - step) % count
            }
        })
        .find(|&at| !commands[shown[at]].disabled)
}

/// What a palette keeps from frame to frame.
#[derive(Default)]
struct PaletteState {
    turning: Turning,
    /// The place in the list under the light, and the words it belongs to: when they change, it goes to the first.
    lit: usize,
    lit_for: Option<SharedString>,
    /// Where the focus was before it opened: it goes back there.
    before: Back,
    scroll: ScrollHandle,
}

/// Everything a palette needs to answer a key or a click, read as it stands at that moment.
#[derive(Clone)]
struct Palettes {
    state: Entity<PaletteState>,
    field: Entity<InputState>,
    commands: Rc<Vec<Command>>,
    run: Option<Run>,
    close: Option<Closed>,
}

impl Palettes {
    /// What is shown for the words in the field, and the place lit among them.
    fn shown(&self, cx: &App) -> (SharedString, Vec<usize>, usize) {
        let typed = self.field.read(cx).value();
        let shown = fitting(&self.commands, &typed);
        let state = self.state.read(cx);
        let first =
            walked(&self.commands, &shown, shown.len().saturating_sub(1), true).unwrap_or(0);
        let lit = if state.lit_for.as_ref() == Some(&typed) {
            state.lit.min(shown.len().saturating_sub(1))
        } else {
            first
        };
        (typed, shown, lit)
    }

    fn light(&self, at: usize, typed: SharedString, shown: &[usize], cx: &mut App) {
        let child = child_of(&self.commands, shown, at);
        self.state.update(cx, |state, cx| {
            state.lit = at;
            state.lit_for = Some(typed);
            state.scroll.scroll_to_item(child);
            cx.notify();
        });
    }

    fn close(&self, window: &mut Window, cx: &mut App) {
        if let Some(close) = &self.close {
            close(window, cx);
        }
    }

    /// Does the command `index` (among the commands): the palette asks to close first.
    fn run(&self, index: usize, window: &mut Window, cx: &mut App) {
        // A palette on its way out does nothing more: a second click while it fades is not a second command.
        if self.commands[index].disabled || !self.state.read(cx).turning.open {
            return;
        }
        self.close(window, cx);
        if let Some(run) = &self.run {
            run(index, window, cx);
        }
    }

    /// Answers `keystroke` while the palette is open: whether it was the palette's.
    fn key(&self, keystroke: &Keystroke, window: &mut Window, cx: &mut App) -> bool {
        if !self.state.read(cx).turning.open || !self.field.focus_handle(cx).is_focused(window) {
            return false;
        }
        // The Tab key stays in it, also backwards, and Escape closes it whatever is held: the page behind is out of
        // reach while it stands.
        match keystroke.key.as_str() {
            "tab" => return true,
            "escape" => {
                self.close(window, cx);
                return true;
            }
            _ if keystroke.modifiers.modified() => return false,
            _ => {}
        }
        let (typed, shown, lit) = self.shown(cx);
        match keystroke.key.as_str() {
            "down" | "up" => {
                if let Some(at) = walked(&self.commands, &shown, lit, keystroke.key == "down") {
                    self.light(at, typed, &shown, cx);
                }
            }
            "enter" => {
                if let Some(&index) = shown.get(lit) {
                    self.run(index, window, cx);
                }
            }
            _ => return false,
        }
        true
    }
}

/// A command palette.
#[derive(IntoElement)]
pub struct CommandPalette {
    id: ElementId,
    field: Entity<InputState>,
    name: SharedString,
    commands: Vec<Command>,
    empty: SharedString,
    open: bool,
    run: Option<Run>,
    close: Option<Closed>,
}

impl CommandPalette {
    /// A palette of `commands`, typed into `field`, named `name` for a screen reader ("Befehle"); `empty` stands in
    /// it when nothing fits ("Kein Befehl passt").
    pub fn new(
        id: impl Into<ElementId>,
        field: &Entity<InputState>,
        name: impl Into<SharedString>,
        commands: impl IntoIterator<Item = Command>,
        empty: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            field: field.clone(),
            name: name.into(),
            commands: commands.into_iter().collect(),
            empty: empty.into(),
            open: false,
            run: None,
            close: None,
        }
    }

    /// Whether it is open. Each time it opens, its field is emptied.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called with the index of the command a click or Enter does, after it asked to close.
    pub fn on_run(mut self, run: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.run = Some(Rc::new(run));
        self
    }

    /// Called when it asks to close: Escape, a press on the dimmed page, a command done.
    pub fn on_close(mut self, close: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.close = Some(Rc::new(close));
        self
    }
}

impl RenderOnce for CommandPalette {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state = window.use_keyed_state((self.id.clone(), "palette"), cx, |_, _| {
            PaletteState::default()
        });
        let open = self.open;
        if state.read(cx).turning.open != open {
            let before = state.update(cx, |state, _| {
                state.turning.turn(open);
                if open {
                    state.lit_for = None;
                    state.lit = 0;
                }
                state.before.clone()
            });
            focus_turned(
                &self.field,
                open,
                SharedString::default(),
                &before,
                window,
                cx,
            );
        }
        let (shown, moving) = state.read(cx).turning.shown(cx.reduce_motion());
        if moving {
            window.request_animation_frame();
        }
        let palettes = Palettes {
            state: state.clone(),
            field: self.field.clone(),
            commands: Rc::new(self.commands),
            run: self.run,
            close: self.close,
        };
        let answering = palettes.clone();
        intercept_keys(
            (self.id.clone(), "keys"),
            window,
            cx,
            move |keystroke, window, cx| answering.key(keystroke, window, cx),
        );
        let shows = open || shown > 0.;
        // The window's room inside the frame an app's window may wear (Linux): the overlay covers that, not the frame.
        let room = crate::shell::room(window);
        let spots = Spots::keyed((self.id.clone(), "spots"), window, cx);
        // In the page's flow it takes no room.
        div().absolute().size_0().children(shows.then(|| {
            let on_card = palette.on_card();
            let (typed, fit, lit) = palettes.shown(cx);
            // New words — or the palette just opened —: the light goes to the first that can be done, and the list
            // shows it.
            if state.read(cx).lit_for.as_ref() != Some(&typed) {
                let child = child_of(&palettes.commands, &fit, lit);
                state.update(cx, |state, _| {
                    state.lit = lit;
                    state.lit_for = Some(typed);
                    state.scroll.scroll_to_item(child);
                });
            }
            let scroll = state.read(cx).scroll.clone();
            let commands = Rc::clone(&palettes.commands);
            let marker = spots.marker(lit, Way::Down, on_card.well, grown(ITEM_CORNER));
            let mut list: Vec<AnyElement> = Vec::new();
            for (at, &index) in fit.iter().enumerate() {
                let command = &commands[index];
                let starts_group = command.group.is_some()
                    && (at == 0 || commands[fit[at - 1]].group != command.group);
                if let Some(group) = command.group.clone().filter(|_| starts_group) {
                    list.push(
                        div()
                            .flex()
                            .flex_none()
                            .items_end()
                            .h(grown(GROUP_HEIGHT))
                            .px(grown(ITEM_PAD))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(on_card.quiet)
                            .child(group)
                            .into_any_element(),
                    );
                }
                let (over, taken) = (palettes.clone(), palettes.clone());
                let fitting_now = fit.clone();
                list.push(
                    div()
                        .id(("command", index))
                        .debug_selector(move || format!("command:{index}"))
                        .role(Role::ListBoxOption)
                        .aria_label(command.label.clone())
                        .aria_selected(at == lit)
                        .relative()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(grown(ITEM_GAP))
                        .h(grown(ITEM_HEIGHT))
                        .px(grown(ITEM_PAD))
                        .rounded(grown(ITEM_CORNER))
                        .text_sm()
                        .child(spots.note(at))
                        .children(command.icon.map(|icon| Icon::new(icon).small()))
                        .child(div().flex_1().truncate().child(command.label.clone()))
                        .children(command.keys.clone().map(Kbd::new))
                        .when(command.disabled, |row| {
                            row.opacity(DISABLED).cursor_not_allowed()
                        })
                        .when(!command.disabled, |row| {
                            row.cursor_pointer()
                                .on_hover(move |hovered, _, cx| {
                                    if *hovered {
                                        let typed = over.field.read(cx).value();
                                        over.light(at, typed, &fitting_now, cx);
                                    }
                                })
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    taken.run(index, window, cx);
                                })
                        })
                        .into_any_element(),
                );
            }
            let nothing = fit.is_empty();
            let on_scrim = palettes.clone();
            if nothing {
                list.push(
                    div()
                        .p(grown(FIELD_PAD))
                        .text_sm()
                        .text_color(on_card.quiet)
                        .child(self.empty)
                        .into_any_element(),
                );
            }
            let body = div()
                .when(!nothing, |body| body.child(marker))
                .children(roomed(list));
            let framing = Framing {
                id: self.id.clone(),
                name: self.name,
                field: &self.field,
                scroll: &scroll,
                room,
                shown,
                open,
                foot: None,
            };
            framed(framing, &palette, body, move |window, cx| {
                on_scrim.close(window, cx)
            })
        }))
    }
}

/// Moves the focus as a palette over the page turns `open`, once this frame is drawn — the field is in the window by
/// then: opening, into its `field`, which holds `start`; going, back to where it was `before`, which this keeps, only
/// if it is still the field's.
pub(super) fn focus_turned(
    field: &Entity<InputState>,
    open: bool,
    start: SharedString,
    before: &Back,
    window: &mut Window,
    cx: &mut App,
) {
    let field = field.clone();
    let focus = field.focus_handle(cx);
    let before = if open {
        before.opens(window, cx);
        before.clone()
    } else {
        before.closes(&focus, window, cx)
    };
    window.defer(cx, move |window, cx| {
        if open {
            field.update(cx, |field, cx| field.set_value(start, window, cx));
            window.focus(&focus, cx);
        } else if focus.is_focused(window) || window.focused(cx).is_none() {
            match before.place() {
                Some(before) => window.focus(&before, cx),
                None => window.blur(cx),
            }
        }
    });
}

/// What a palette over the page is framed by.
pub(super) struct Framing<'a> {
    pub id: ElementId,
    /// Its name for a screen reader, the dialog's and the field's.
    pub name: SharedString,
    pub field: &'a Entity<InputState>,
    pub scroll: &'a ScrollHandle,
    /// The window's room inside the frame it may wear.
    pub room: Bounds<Pixels>,
    /// How far it has come in, 0 to 1.
    pub shown: f32,
    pub open: bool,
    /// A quiet line that stays under the list.
    pub foot: Option<SharedString>,
}

/// A palette over the page — the command palette, the finder —: in the upper middle of the window over a dimmed
/// page, its field with a lens above, `body` under it in a list that scrolls, its rows [`roomed`]. A press on the
/// dimmed page calls `closed` while it is open.
pub(super) fn framed(
    framing: Framing,
    palette: &Palette,
    body: Div,
    closed: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let on_card = palette.on_card();
    let Framing {
        id,
        name,
        field,
        scroll,
        room,
        shown,
        open,
        foot,
    } = framing;
    let viewport = room.size;
    deferred(interface(
        anchored().position(room.origin).child(
            div()
                .id((id.clone(), "scrim"))
                .occlude()
                .w(viewport.width)
                .h(viewport.height)
                .relative()
                .flex()
                .flex_col()
                .items_center()
                .pt(viewport.height * PALETTE_TOP)
                // The dimming lies inside the window's margin, as a dialog's does.
                .child(
                    div()
                        .absolute()
                        .inset(px(MARGIN))
                        .rounded(px(SLAB_RADIUS))
                        .bg(palette.scrim.opacity(shown))
                        .child(crate::shell::floats_dimmed(palette.scrim.opacity(shown))),
                )
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    if open {
                        closed(window, cx);
                    }
                })
                .child(
                    sheet(palette)
                        .id((id.clone(), "sheet"))
                        .role(Role::Dialog)
                        .aria_label(name.clone())
                        .flex()
                        .flex_col()
                        .w(grown(PALETTE_WIDTH))
                        .max_w(viewport.width - px(2. * (MARGIN + WINDOW_ROOM)))
                        .opacity(shown)
                        .mt(grown(RISE * (1. - shown)))
                        .overflow_hidden()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(OnCard::new(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(grown(ITEM_GAP))
                                        .p(grown(FIELD_PAD))
                                        .border_b_1()
                                        .border_color(line(&on_card))
                                        .child(
                                            Icon::new(IconName::Search)
                                                .small()
                                                .text_color(on_card.quiet),
                                        )
                                        .child(div().flex_1().child(
                                            Input::new(field).appearance(false).aria_label(name),
                                        )),
                                )
                                .child(
                                    body.id((id.clone(), "list"))
                                        .role(Role::ListBox)
                                        .relative()
                                        .flex()
                                        .flex_col()
                                        .max_h(grown(LIST_MOST))
                                        .px(grown(SHEET_INSET))
                                        .overflow_y_scroll()
                                        .track_scroll(scroll),
                                )
                                .children(foot.map(|foot| {
                                    div()
                                        .debug_selector(|| "palette-foot".into())
                                        .px(grown(SHEET_INSET + ITEM_PAD))
                                        .py(grown(FOOT_PAD))
                                        .border_t_1()
                                        .border_color(line(&on_card))
                                        .text_xs()
                                        .text_color(on_card.quiet)
                                        .child(words((id, "foot"), foot))
                                })),
                        )),
                ),
        ),
    ))
    .with_priority(2)
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Command, child_of, fitting, walked};

    fn commands() -> Vec<Command> {
        vec![
            Command::new("Neue Stimme").group("Stimmen"),
            Command::new("Stimme löschen").group("Stimmen"),
            Command::new("Export als WAV").group("Datei"),
            Command::new("Neues Projekt").group("Datei").disabled(true),
        ]
    }

    #[test]
    fn every_word_typed_must_fit_and_groups_stand_together() {
        let all = commands();
        assert_eq!(fitting(&all, ""), vec![0, 1, 2, 3]);
        assert_eq!(
            fitting(&all, "stimme"),
            vec![1, 0],
            "what begins with it first"
        );
        assert_eq!(fitting(&all, "datei wav"), vec![2]);
        assert_eq!(fitting(&all, "neu"), vec![0, 3]);
        assert!(fitting(&all, "xyz").is_empty());
    }

    #[test]
    fn what_begins_with_the_words_comes_first_within_its_group() {
        let all = vec![
            Command::new("Stimme löschen"),
            Command::new("Alle löschen"),
            Command::new("Löschen rückgängig"),
        ];
        assert_eq!(fitting(&all, "lösch"), vec![2, 0, 1]);
    }

    #[test]
    fn a_groups_name_stands_before_its_first_command() {
        let all = commands();
        let shown = fitting(&all, "");
        assert_eq!(
            child_of(&all, &shown, 0),
            1,
            "the group's name, after the marker"
        );
        assert_eq!(child_of(&all, &shown, 1), 3);
        assert_eq!(
            child_of(&all, &shown, 2),
            5,
            "a second group's name before it"
        );
    }

    #[test]
    fn the_light_goes_round_and_passes_by_what_cannot_be_done() {
        let all = commands();
        let shown = fitting(&all, "");
        assert_eq!(walked(&all, &shown, 2, true), Some(0));
        assert_eq!(walked(&all, &shown, 0, false), Some(2));
    }
}
