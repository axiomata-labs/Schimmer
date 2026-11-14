//! A menu of one choice among many: a pill that shows what is chosen, and under it — on a click, Enter, Space or an
//! arrow key — a sheet of glass with the options. The sheet grows out of the pill, unrolling downwards, and rolls
//! back into it; a light follows the pointer and the arrow keys from option to option, gliding like the marker of
//! the navigation, and an option out of sight is scrolled to. Enter takes the lit one, Escape or a click beside it
//! closes the sheet, and the focus goes back to the pill.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::{Icon, Sizable as _, ThemeStyled as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::marker::{Spots, Way};
use super::surface::{CONTROL_HEIGHT, Tone};

/// How long the sheet takes to come, and to go: it comes at ease and leaves quickly.
const COMES: Duration = Duration::from_millis(170);
const GOES: Duration = Duration::from_millis(110);
/// The pill's width: the sheet is at least as wide.
const PILL_WIDTH: f32 = 200.;
/// An option's height.
const OPTION_HEIGHT: f32 = 30.;
/// The room inside the sheet around its options.
const SHEET_INSET: f32 = 5.;
/// The corner of the sheet and of an option in it.
const SHEET_CORNER: f32 = 14.;
const OPTION_CORNER: f32 = 9.;
/// The room between the pill and its sheet, and between the sheet and the window's edge.
const GAP: f32 = 6.;
const MARGIN: f32 = 8.;
/// The tallest the sheet grows before it scrolls.
const SHEET_MAX: f32 = 320.;

/// What is called with the index of the option taken.
type Pick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// What a menu keeps from frame to frame.
struct MenuState {
    open: bool,
    /// When it was last opened or closed: the sheet comes or goes from then on.
    turned: Option<Instant>,
    /// The option the light is on.
    lit: usize,
    /// Where the pill stood when it was last laid out.
    pill: Rc<Cell<Bounds<Pixels>>>,
    /// The sheet's focus: the arrow keys reach it while it is open.
    focus: FocusHandle,
    /// The pill's focus: it comes back here when the sheet closes.
    pill_focus: FocusHandle,
    /// Where the sheet is scrolled to: the lit option is kept in sight.
    scroll: ScrollHandle,
}

impl MenuState {
    fn turn(&mut self, open: bool, lit: usize) {
        if self.open != open {
            self.open = open;
            self.turned = Some(Instant::now());
        }
        if open {
            self.lit = lit;
        }
    }

    /// How far the sheet has come, 0–1, and whether it is still on its way.
    fn shown(&self, still: bool) -> (f32, bool) {
        let rest = if self.open { 1.0 } else { 0.0 };
        let Some(turned) = self.turned.filter(|_| !still) else {
            return (rest, false);
        };
        let lasts = if self.open { COMES } else { GOES };
        let gone = turned.elapsed().as_secs_f32() / lasts.as_secs_f32();
        if gone >= 1.0 {
            return (rest, false);
        }
        let eased = ease_out_quint()(gone);
        (if self.open { eased } else { 1.0 - eased }, true)
    }
}

/// The option the light moves to from `lit` on the arrow `key`, among `count`; `None` for any other key.
fn stepped(lit: usize, key: &str, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    match key {
        "down" => Some((lit + 1) % count),
        "up" => Some((lit + count - 1) % count),
        "home" => Some(0),
        "end" => Some(count - 1),
        _ => None,
    }
}

/// How tall the sheet stands with `count` options, fully come: all of them, or [`SHEET_MAX`] and a scroll.
fn sheet_height(count: usize) -> f32 {
    // Its options, the room around them, and its edge above and below.
    (count as f32 * OPTION_HEIGHT + 2.0 * SHEET_INSET + 2.0).min(SHEET_MAX)
}

/// A menu of one choice among many. See the module.
#[derive(IntoElement)]
pub struct Picker {
    id: ElementId,
    options: Vec<SharedString>,
    chosen: Option<usize>,
    placeholder: SharedString,
    disabled: bool,
    posed_open: bool,
    pick: Pick,
}

/// A menu showing `options[chosen]` (or `placeholder` without a choice). `pick` gets the index of the one taken.
pub fn picker(
    id: impl Into<ElementId>,
    options: impl IntoIterator<Item = SharedString>,
    chosen: Option<usize>,
    placeholder: impl Into<SharedString>,
    pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Picker {
    Picker {
        id: id.into(),
        options: options.into_iter().collect(),
        chosen,
        placeholder: placeholder.into(),
        disabled: false,
        posed_open: false,
        pick: Rc::new(pick),
    }
}

impl Picker {
    /// Whether the choice can be changed: while it cannot, the pill shows what is chosen, fainter.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the sheet stands open from the first frame on: for a picture of it, where nothing can click.
    pub fn posed_open(mut self, open: bool) -> Self {
        self.posed_open = open;
        self
    }
}

impl RenderOnce for Picker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tone = Tone::of(cx);
        let posed = self.posed_open;
        let state = window.use_keyed_state((self.id.clone(), "menu"), cx, |_, cx| MenuState {
            open: posed,
            turned: None,
            lit: self.chosen.unwrap_or(0),
            pill: Rc::default(),
            focus: cx.focus_handle(),
            pill_focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
        });
        let spots = Spots::keyed((self.id.clone(), "spots"), window, cx);
        let (open, lit, pill, focus, pill_focus, scroll) = {
            let state = state.read(cx);
            (
                state.open,
                state.lit,
                Rc::clone(&state.pill),
                state.focus.clone(),
                state.pill_focus.clone(),
                state.scroll.clone(),
            )
        };
        let (shown, moving) = state.read(cx).shown(cx.reduce_motion());
        if moving {
            window.request_animation_frame();
        }
        let count = self.options.len();
        let chosen = self.chosen.filter(|chosen| *chosen < count);
        let usable = !self.disabled && count > 0;

        let label = match chosen {
            Some(chosen) => div()
                .text_color(tone.ink)
                .child(self.options[chosen].clone()),
            None => div().text_color(tone.quiet).child(self.placeholder),
        };
        // Opens the sheet with the light on the chosen option, or closes it.
        let turn = {
            let (state, focus, pill_focus) = (state.clone(), focus.clone(), pill_focus.clone());
            Rc::new(move |opens: bool, window: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.turn(opens, chosen.unwrap_or(0));
                    if opens {
                        // The chosen option in sight from the start; the light's canvas is the list's first child.
                        state.scroll.scroll_to_item(chosen.unwrap_or(0) + 1);
                    }
                    cx.notify();
                });
                window.focus(if opens { &focus } else { &pill_focus }, cx);
            })
        };
        let toggle = {
            let (state, turn) = (state.clone(), Rc::clone(&turn));
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                // The pill's click is its own: nothing under the menu gets it too.
                cx.stop_propagation();
                let opens = !state.read(cx).open;
                turn(opens, window, cx);
            }
        };
        // An arrow key on the pill opens the sheet, as it does on a menu of macOS.
        let arrow = {
            let turn = Rc::clone(&turn);
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if matches!(event.keystroke.key.as_str(), "down" | "up") {
                    turn(true, window, cx);
                    cx.stop_propagation();
                }
            }
        };
        let noted = Rc::clone(&pill);
        let pill_element = tone
            .well()
            .on(BaseButton::new(self.id.clone())
                .disabled(!usable)
                .track_focus(&pill_focus)
                .on_click(toggle)
                .when(usable && !open, |pill| pill.on_key_down(arrow))
                .relative()
                .w(px(PILL_WIDTH))
                .h(px(CONTROL_HEIGHT))
                .pl(px(13.))
                .pr(px(9.))
                .gap_2()
                .justify_between()
                .rounded_full()
                .text_sm()
                .when(usable, |pill| {
                    pill.cursor_pointer()
                        .hover(|style| style.border_color(tone.ink.opacity(0.22)))
                })
                .when(!usable, |pill| pill.cursor_not_allowed().opacity(0.55)))
            .when(pill_focus.is_focused(window), |pill| {
                pill.focus_ring_style(window, cx)
            })
            .child(
                canvas(move |bounds, _, _| noted.set(bounds), |_, (), _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(label.min_w_0().truncate())
            .child(
                Icon::new(IconName::ChevronDown)
                    .small()
                    .text_color(tone.quiet)
                    .rotate(radians(std::f32::consts::PI * shown)),
            );

        // The sheet is there while it is open or still going.
        let sheet = (usable && (open || shown > 0.0)).then(|| {
            let close = {
                let turn = Rc::clone(&turn);
                Rc::new(move |window: &mut Window, cx: &mut App| turn(false, window, cx))
            };
            let pick = Rc::clone(&self.pick);
            let options: Vec<AnyElement> = self
                .options
                .iter()
                .enumerate()
                .map(|(index, option)| {
                    let (state, close, pick) = (state.clone(), Rc::clone(&close), Rc::clone(&pick));
                    div()
                        .id(("option", index))
                        .relative()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .h(px(OPTION_HEIGHT))
                        .px(px(10.))
                        .rounded(px(OPTION_CORNER))
                        .cursor_pointer()
                        .text_sm()
                        .text_color(tone.ink)
                        .child(spots.note(index))
                        .child(div().truncate().child(option.clone()))
                        .when(chosen == Some(index), |row| {
                            row.child(Icon::new(IconName::Check).small().text_color(tone.ink))
                        })
                        .on_hover(move |over, _, cx| {
                            if *over {
                                state.update(cx, |state, cx| {
                                    if state.lit != index {
                                        state.lit = index;
                                        cx.notify();
                                    }
                                });
                            }
                        })
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            close(window, cx);
                            pick(index, window, cx);
                        })
                        .into_any_element()
                })
                .collect();
            let on_key = {
                let (state, close, pick) = (state.clone(), Rc::clone(&close), Rc::clone(&pick));
                let scroll = scroll.clone();
                move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                    let key = event.keystroke.key.as_str();
                    let lit = state.read(cx).lit;
                    if let Some(next) = stepped(lit, key, count) {
                        state.update(cx, |state, cx| {
                            state.lit = next;
                            cx.notify();
                        });
                        // The light's canvas is the list's first child: the options follow it.
                        scroll.scroll_to_item(next + 1);
                    } else if matches!(key, "enter" | "space") {
                        close(window, cx);
                        // The options may have become fewer while the sheet stood open.
                        if lit < count {
                            pick(lit, window, cx);
                        }
                    } else if matches!(key, "escape" | "tab") {
                        close(window, cx);
                    } else {
                        return;
                    }
                    cx.stop_propagation();
                }
            };
            let out = Rc::clone(&close);
            let at = pill.get();
            // Open before the pill was ever laid out (posed open): where it stands is known a frame later.
            if at.size.width <= px(0.) {
                window.request_animation_frame();
            }
            // It unrolls from the pill: its upper edge stays, its height comes.
            let height = sheet_height(count) * shown;
            deferred(
                anchored()
                    .position(point(at.left(), at.bottom() + px(GAP)))
                    .snap_to_window_with_margin(px(MARGIN))
                    .child(
                        tone.sheet()
                            .on(div()
                                .id((self.id.clone(), "sheet"))
                                .track_focus(&focus)
                                .occlude()
                                .flex()
                                .flex_col()
                                .min_w(at.size.width)
                                .h(px(height))
                                .overflow_hidden()
                                .rounded(px(SHEET_CORNER))
                                .opacity((shown * 2.0).min(1.0)))
                            // A click on the pill is the pill's to answer: it closes the sheet itself.
                            .on_mouse_down_out(move |event, window, cx| {
                                if !at.contains(&event.position) {
                                    out(window, cx);
                                }
                            })
                            .on_key_down(on_key)
                            .child(
                                div()
                                    .id((self.id.clone(), "options"))
                                    .relative()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_h_0()
                                    .p(px(SHEET_INSET))
                                    .overflow_y_scroll()
                                    .track_scroll(&scroll)
                                    .child(spots.marker(
                                        lit.min(count.saturating_sub(1)),
                                        Way::Down,
                                        tone.lit(),
                                        px(OPTION_CORNER),
                                    ))
                                    .children(options),
                            ),
                    ),
            )
            .with_priority(1)
        });

        div().flex_none().child(pill_element).children(sheet)
    }
}

#[cfg(test)]
mod tests {
    use super::{MenuState, OPTION_HEIGHT, SHEET_MAX, sheet_height, stepped};
    use gpui_kit::TestAppContext;

    #[test]
    fn the_arrows_go_round_and_other_keys_move_nothing() {
        assert_eq!(stepped(0, "down", 3), Some(1));
        assert_eq!(stepped(2, "down", 3), Some(0));
        assert_eq!(stepped(0, "up", 3), Some(2));
        assert_eq!(stepped(1, "home", 3), Some(0));
        assert_eq!(stepped(1, "end", 3), Some(2));
        assert_eq!(stepped(1, "a", 3), None);
        assert_eq!(stepped(0, "down", 0), None);
    }

    #[gpui_kit::test]
    fn a_sheet_that_must_not_move_is_there_or_gone_at_once(cx: &mut TestAppContext) {
        let mut state = cx.update(|cx| MenuState {
            open: false,
            turned: None,
            lit: 0,
            pill: Default::default(),
            focus: cx.focus_handle(),
            pill_focus: cx.focus_handle(),
            scroll: gpui_kit::ScrollHandle::new(),
        });
        assert_eq!(state.shown(false), (0.0, false));
        state.turn(true, 2);
        assert_eq!(state.lit, 2);
        assert_eq!(state.shown(true), (1.0, false));
        let (coming, moving) = state.shown(false);
        assert!(moving && coming < 1.0, "just opened, it is on its way");
        state.turn(false, 0);
        assert_eq!(state.lit, 2, "closing keeps the light where it was");
        assert_eq!(state.shown(true), (0.0, false));
    }

    #[test]
    fn the_sheet_is_as_tall_as_its_options_until_it_scrolls() {
        assert!(sheet_height(3) > 3.0 * OPTION_HEIGHT);
        assert!(sheet_height(3) < 4.0 * OPTION_HEIGHT);
        assert_eq!(sheet_height(100), SHEET_MAX);
    }
}
