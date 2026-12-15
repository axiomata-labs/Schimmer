//! The parts' keyboard, through GPUI's test windows: the Tab key reaches a group once, the arrows step along it and
//! choose, Enter never chooses twice; a slider's thumbs are stops of their own, moved by the keys; a split's seam,
//! a link and a code field are stops too, and answer their keys; a field with suggestions, a field of chips and a
//! shortcut field take what is typed and pressed; a media player's timeline goes where it is pressed and dragged; a
//! rating takes its stars from the keys; a crop's frame is dragged by its corner and its middle, and moved by the
//! keys; a diff steps from row to row and change to change, tells its clicks and copies the text dragged over;
//! a graph goes from node to node by the arrows.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::base::slider::{SliderState, SliderValue};
use gpui_kit::component::input::TextareaState;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Context, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, Modifiers, MouseButton, ParentElement as _, Render,
    Styled as _, TestAppContext, Window, WindowOptions, div, point, px,
};

use crate::testing::Opened as _;

use super::{Choice, Column, Dialog, Picker, Radio, Radios, Slider, Table, Tabs};

/// A window with tabs and a choice, each keeping what it was asked for.
struct Board {
    tab: usize,
    option: usize,
    picks: Rc<RefCell<Vec<(&'static str, usize)>>>,
}

impl Render for Board {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (tabs, choice) = (cx.entity().downgrade(), cx.entity().downgrade());
        div()
            .child(
                Tabs::new("tabs", ["Eins", "Zwei", "Drei"])
                    .chosen(self.tab)
                    .on_pick(move |tab, _, cx| {
                        tabs.update(cx, |board, cx| {
                            board.picks.borrow_mut().push(("tab", tab));
                            board.tab = tab;
                            cx.notify();
                        })
                        .ok();
                    }),
            )
            .child(
                Choice::new("choice", ["Tag", "Woche"])
                    .chosen(self.option)
                    .on_pick(move |option, _, cx| {
                        choice
                            .update(cx, |board, cx| {
                                board.picks.borrow_mut().push(("choice", option));
                                board.option = option;
                                cx.notify();
                            })
                            .ok();
                    }),
            )
    }
}

#[gpui_kit::test]
fn the_tab_key_reaches_each_group_once_and_the_arrows_step_along_it(cx: &mut TestAppContext) {
    let picks = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&picks);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Board {
                    tab: 1,
                    option: 0,
                    picks: kept,
                })
            })
        })
        .opened(cx)
        .0;
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    // The Tab key stops at the chosen tab; the arrows step along and choose, and stop at the last.
    cx.simulate_keystrokes(window, "right");
    cx.simulate_keystrokes(window, "right");
    assert_eq!(*picks.borrow(), vec![("tab", 2)]);
    // Enter on the focused tab, which the arrows chose already, asks for nothing more: never twice.
    cx.simulate_keystrokes(window, "enter");
    assert!(picks.borrow().len() <= 2 && picks.borrow().iter().all(|pick| *pick == ("tab", 2)));
    // The next stop is the choice, not another tab.
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "right");
    assert_eq!(picks.borrow().last(), Some(&("choice", 1)));
    cx.simulate_keystrokes(window, "cmd-left");
    assert_eq!(
        picks.borrow().last(),
        Some(&("choice", 1)),
        "a key with a modifier is the app's"
    );
    // Back with the Tab key: the choice is one stop, so the focus goes to the tabs, not to the choice's first option.
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.focus_prev(cx))
        .unwrap();
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "left");
    assert_eq!(picks.borrow().last(), Some(&("tab", 1)));
}

/// A window with radios one under the other, the third chosen.
struct Group {
    picks: Rc<RefCell<Vec<usize>>>,
}

impl Render for Group {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let picks = Rc::clone(&self.picks);
        Radios::new("radios", "Ton", ["Leise", "Mittel", "Laut"].map(Radio::new))
            .chosen(2)
            .on_pick(move |index, _, _| picks.borrow_mut().push(index))
    }
}

#[gpui_kit::test]
fn the_arrows_stop_at_the_last_radio_and_choose_on_the_way_back(cx: &mut TestAppContext) {
    let picks = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&picks);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Group { picks: kept })
            })
        })
        .opened(cx)
        .0;
    // A second frame: the radios' focuses are made in the first, and only a frame drawn with them knows their stops.
    cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))
        .unwrap();
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    // The Tab key stops at the chosen radio, the last: down and the cross arrows go nowhere, never round to the first.
    cx.simulate_keystrokes(window, "down right left");
    assert!(
        picks.borrow().is_empty(),
        "nothing past the end: {:?}",
        picks.borrow()
    );
    cx.simulate_keystrokes(window, "up");
    assert_eq!(*picks.borrow(), vec![1]);
}

/// A window with a range slider, its state kept outside to read back.
struct Span {
    state: Entity<SliderState>,
}

impl Render for Span {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(400.))
            .child(Slider::new("span", &self.state, "Ruhezeit").ends("Von", "Bis"))
    }
}

#[gpui_kit::test]
fn each_thumb_of_a_span_is_a_stop_and_the_keys_move_it_but_never_past_the_other(
    cx: &mut TestAppContext,
) {
    let (opened, state) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::parts::words_at_own_size(cx);
        crate::theme::install(cx);
        let state = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(24.)
                .step(1.)
                .default_value((8., 18.))
        });
        let shown = state.clone();
        let task = gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
            cx.new(|_| Span { state: shown })
        });
        (task, state)
    });
    let window = opened.opened(cx).0;
    let value = |cx: &mut TestAppContext| cx.read(|cx| state.read(cx).value());
    let next = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| window.focus_next(cx))
            .unwrap();
        cx.run_until_parked();
    };
    next(cx);
    cx.simulate_keystrokes(window, "right");
    assert_eq!(
        value(cx),
        SliderValue::Range(9., 18.),
        "the first stop is the start's thumb"
    );
    cx.simulate_keystrokes(window, "end");
    assert_eq!(
        value(cx),
        SliderValue::Range(18., 18.),
        "it stops at the end's thumb"
    );
    next(cx);
    cx.simulate_keystrokes(window, "pageup");
    assert_eq!(
        value(cx),
        SliderValue::Range(18., 24.),
        "then the end's thumb, ten steps at most to the end"
    );
    cx.simulate_keystrokes(window, "home");
    assert_eq!(value(cx), SliderValue::Range(18., 18.));
}

/// A window with a table whose rows can be chosen.
struct Rows {
    chosen: Option<usize>,
    picks: Rc<RefCell<Vec<usize>>>,
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let mut table = Table::new("table", "Stimmen", [Column::new("Name")])
            .chosen(self.chosen)
            .on_pick(move |row, _, cx| {
                this.update(cx, |rows, cx| {
                    rows.picks.borrow_mut().push(row);
                    rows.chosen = Some(row);
                    cx.notify();
                })
                .ok();
            });
        for name in ["Aurora", "Ben", "Clara", "Dario"] {
            table = table.row([name]);
        }
        div().w(px(400.)).child(table)
    }
}

#[gpui_kit::test]
fn the_tab_key_reaches_the_chosen_row_and_the_arrows_choose_along_the_table(
    cx: &mut TestAppContext,
) {
    let picks = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&picks);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Rows {
                    chosen: Some(1),
                    picks: kept,
                })
            })
        })
        .opened(cx)
        .0;
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "down");
    assert_eq!(*picks.borrow(), vec![2], "the stop was the chosen row");
    cx.simulate_keystrokes(window, "end");
    cx.simulate_keystrokes(window, "down");
    assert_eq!(
        *picks.borrow(),
        vec![2, 3],
        "End goes to the last row, and no further"
    );
    cx.simulate_keystrokes(window, "home");
    assert_eq!(picks.borrow().last(), Some(&0));
}

/// A window with a picker and a dialog, each keeping what it was asked for.
struct Layers {
    chosen: Option<usize>,
    dialog: bool,
    picks: Rc<RefCell<Vec<(&'static str, usize)>>>,
}

impl Render for Layers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (pick, close) = (cx.entity().downgrade(), cx.entity().downgrade());
        div()
            .size_full()
            .child(
                Picker::new("picker", "Stimme", ["Aurora", "Ben", "Clara"])
                    .chosen(self.chosen)
                    .on_pick(move |option, _, cx| {
                        pick.update(cx, |layers, cx| {
                            layers.picks.borrow_mut().push(("picker", option));
                            layers.chosen = Some(option);
                            cx.notify();
                        })
                        .ok();
                    }),
            )
            .child(
                Dialog::new("dialog", "Löschen?")
                    .open(self.dialog)
                    .on_close(move |_, cx| {
                        close
                            .update(cx, |layers, cx| {
                                layers.picks.borrow_mut().push(("closed", 0));
                                layers.dialog = false;
                                cx.notify();
                            })
                            .ok();
                    }),
            )
    }
}

#[gpui_kit::test]
fn a_picker_opens_on_an_arrow_and_takes_the_lit_option_on_enter(cx: &mut TestAppContext) {
    let picks = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&picks);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Layers {
                    chosen: Some(0),
                    dialog: false,
                    picks: kept,
                })
            })
        })
        .opened(cx)
        .0;
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "down");
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "down");
    cx.simulate_keystrokes(window, "down");
    cx.simulate_keystrokes(window, "enter");
    cx.run_until_parked();
    assert_eq!(
        *picks.borrow(),
        vec![("picker", 2)],
        "opened on the chosen one, lit two on, taken"
    );
    cx.simulate_keystrokes(window, "down");
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "escape");
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "enter");
    assert_eq!(
        picks.borrow().len(),
        1,
        "Escape closes without taking anything: {:?}",
        picks.borrow()
    );
    // The focus is back on the picker: an arrow opens it again, Enter takes the chosen one.
    cx.simulate_keystrokes(window, "down");
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "enter");
    assert_eq!(
        *picks.borrow(),
        vec![("picker", 2), ("picker", 2)],
        "the focus came back to the picker"
    );
}

#[gpui_kit::test]
fn a_dialog_takes_the_focus_and_closes_on_escape(cx: &mut TestAppContext) {
    let picks = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&picks);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Layers {
                    chosen: None,
                    dialog: true,
                    picks: kept,
                })
            })
        })
        .opened(cx)
        .0;
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "escape");
    assert_eq!(*picks.borrow(), vec![("closed", 0)]);
}

/// A window with a split, a link and a code field, keeping what they report.
struct Stops {
    shares: Rc<RefCell<Vec<f32>>>,
    clicks: Rc<RefCell<usize>>,
    code: Entity<gpui_kit::base::OtpState>,
}

impl Render for Stops {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (shares, clicks) = (Rc::clone(&self.shares), Rc::clone(&self.clicks));
        div()
            .w(px(800.))
            .h(px(600.))
            .child(
                div().h(px(300.)).child(
                    super::Split::new("split", "Breite", div(), div())
                        .min(100., 100.)
                        .on_change(move |share, _, _| shares.borrow_mut().push(share)),
                ),
            )
            .child(
                super::Link::new("link", "Weiter")
                    .on_click(move |_, _, _| *clicks.borrow_mut() += 1),
            )
            .child(super::OtpField::new("code", &self.code, "Code"))
    }
}

#[gpui_kit::test]
fn a_seam_a_link_and_a_code_field_are_stops_and_answer_their_keys(cx: &mut TestAppContext) {
    let shares = Rc::new(RefCell::new(Vec::new()));
    let clicks = Rc::new(RefCell::new(0));
    let (kept_shares, kept_clicks) = (Rc::clone(&shares), Rc::clone(&clicks));
    let (opened, code) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::parts::words_at_own_size(cx);
        crate::theme::install(cx);
        let code = Rc::new(RefCell::new(None));
        let made_code = Rc::clone(&code);
        let task = gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            let state = cx.new(|cx| gpui_kit::base::OtpState::new(4, window, cx));
            *made_code.borrow_mut() = Some(state.clone());
            cx.new(|_| Stops {
                shares: kept_shares,
                clicks: kept_clicks,
                code: state,
            })
        });
        (task, code)
    });
    let window = opened.opened(cx).0;
    let code = code.take().expect("the code's state is made");
    let next = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| window.focus_next(cx))
            .unwrap();
        cx.run_until_parked();
    };
    // The seam: → moves it toward the second area, Home to the first area's least.
    next(cx);
    cx.simulate_keystrokes(window, "right");
    cx.simulate_keystrokes(window, "home");
    {
        let shares = shares.borrow();
        assert_eq!(
            shares.len(),
            2,
            "each key that moves the seam reports once: {shares:?}"
        );
        assert!(shares[0] > 0.5, "→ widens the first area");
        assert!(
            shares[1] < shares[0],
            "Home takes it to the first area's least"
        );
    }
    // The link: Enter follows it — on its release, as gpui-base activates a link; a real key is pressed and let go.
    next(cx);
    press(cx, window, "enter");
    cx.run_until_parked();
    assert_eq!(*clicks.borrow(), 1);
    // The code field: Tab reaches it, digits fill it, ⌫ empties the last.
    next(cx);
    cx.simulate_keystrokes(window, "4 2 7 backspace 9");
    assert_eq!(cx.read(|cx| code.read(cx).value().to_string()), "429");
}

/// A window with a field with suggestions, a field of chips and a shortcut field, keeping what they report.
struct Typing {
    city: Entity<gpui_kit::component::input::InputState>,
    tag: Entity<gpui_kit::component::input::InputState>,
    tags: Rc<RefCell<Vec<String>>>,
    picks: Rc<RefCell<Vec<usize>>>,
    keys: Rc<RefCell<Vec<Option<String>>>>,
}

impl Render for Typing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (picks, keys) = (Rc::clone(&self.picks), Rc::clone(&self.keys));
        let (added, removed) = (Rc::clone(&self.tags), Rc::clone(&self.tags));
        let shown: Vec<String> = self.tags.borrow().clone();
        div()
            .w(px(600.))
            .child(
                super::Combobox::new("city", &self.city, "Stadt", ["Hamburg", "Berlin", "Bern"])
                    .on_pick(move |index, _, _| picks.borrow_mut().push(index)),
            )
            .child(
                super::Tags::new("tags", &self.tag, "Schlagwörter", "Entfernen", shown)
                    .on_add(move |word, _, _| added.borrow_mut().push(word.to_string()))
                    .on_remove(move |index, _, _| {
                        removed.borrow_mut().remove(index);
                    }),
            )
            .child(
                super::ShortcutField::new("shortcut", "Kurzbefehl", None, "Keiner", "Drücken")
                    .on_change(move |pressed, _, _| {
                        keys.borrow_mut().push(pressed.map(|keys| keys.to_string()))
                    }),
            )
    }
}

#[gpui_kit::test]
fn suggestions_chips_and_a_shortcut_take_what_is_typed_and_pressed(cx: &mut TestAppContext) {
    let (tags, picks, keys) = (
        Rc::new(RefCell::new(Vec::new())),
        Rc::new(RefCell::new(Vec::new())),
        Rc::new(RefCell::new(Vec::new())),
    );
    let (kept_tags, kept_picks, kept_keys) =
        (Rc::clone(&tags), Rc::clone(&picks), Rc::clone(&keys));
    let (opened, city) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::parts::words_at_own_size(cx);
        crate::theme::install(cx);
        let city = Rc::new(RefCell::new(None));
        let made_city = Rc::clone(&city);
        let task = gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            let field = cx.new(|cx| gpui_kit::component::input::InputState::new(window, cx));
            let tag = cx.new(|cx| gpui_kit::component::input::InputState::new(window, cx));
            *made_city.borrow_mut() = Some(field.clone());
            cx.new(|_| Typing {
                city: field,
                tag,
                tags: kept_tags,
                picks: kept_picks,
                keys: kept_keys,
            })
        });
        (task, city)
    });
    let window = opened.opened(cx).0;
    let city = city.take().expect("the city's state is made");
    // What reaches the field's own Enter: taking an option must not also send it, as to a form around the field.
    let entered = Rc::new(RefCell::new(0));
    let counted = Rc::clone(&entered);
    let _listening = cx.update(|cx| {
        cx.subscribe(
            &city,
            move |_, event: &gpui_kit::component::input::InputEvent, _| {
                if matches!(
                    event,
                    gpui_kit::component::input::InputEvent::PressEnter { .. }
                ) {
                    *counted.borrow_mut() += 1;
                }
            },
        )
    });
    let next = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| window.focus_next(cx))
            .unwrap();
        cx.run_until_parked();
    };
    // The field with suggestions: "ber" suggests Berlin, then Bern; nothing is lit until ↓, twice lights Bern, Enter
    // takes it.
    next(cx);
    cx.simulate_input(window, "ber");
    cx.simulate_keystrokes(window, "down down enter");
    assert_eq!(*picks.borrow(), vec![2]);
    assert_eq!(cx.read(|cx| city.read(cx).value().to_string()), "Bern");
    assert_eq!(*entered.borrow(), 0, "the list's Enter is not the field's");
    // With nothing lit, Enter is the field's: what was typed stays, and goes on as the field's Enter.
    cx.simulate_input(window, "x");
    cx.simulate_keystrokes(window, "backspace backspace");
    cx.simulate_keystrokes(window, "enter");
    assert_eq!(cx.read(|cx| city.read(cx).value().to_string()), "Ber");
    assert_eq!(*picks.borrow(), vec![2], "nothing was taken");
    assert_eq!(*entered.borrow(), 1);
    // The field of chips: a word and Enter add it, a comma too; ⌫ in the empty field takes the last away.
    next(cx);
    cx.simulate_input(window, "Jazz");
    cx.simulate_keystrokes(window, "enter");
    cx.simulate_input(window, "Soul,");
    assert_eq!(*tags.borrow(), vec!["Jazz".to_string(), "Soul".to_string()]);
    cx.simulate_keystrokes(window, "backspace");
    assert_eq!(*tags.borrow(), vec!["Jazz".to_string()]);
    // The shortcut field: a letter alone is no shortcut, ⌘K (Ctrl+K elsewhere) is, ⌫ empties it.
    next(cx);
    cx.simulate_keystrokes(window, "k secondary-k backspace");
    let taken = if cfg!(target_os = "macos") {
        "cmd-k"
    } else {
        "ctrl-k"
    };
    assert_eq!(*keys.borrow(), vec![Some(taken.to_string()), None]);
}

/// A window with a toggle group and a command palette, keeping what they report.
struct Commands {
    field: Entity<gpui_kit::component::input::InputState>,
    open: bool,
    on: Vec<bool>,
    log: Rc<RefCell<Vec<String>>>,
}

impl Render for Commands {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (toggled, ran, closed) = (
            cx.entity().downgrade(),
            Rc::clone(&self.log),
            cx.entity().downgrade(),
        );
        div()
            .w(px(800.))
            .h(px(600.))
            .child(
                super::ToggleGroup::new(
                    "marks",
                    "Auszeichnung",
                    ["F", "K", "U"].map(super::ToggleItem::word),
                )
                .on(self.on.clone())
                .on_toggle(move |index, on, _, cx| {
                    toggled
                        .update(cx, |board, cx| {
                            board.on[index] = on;
                            board.log.borrow_mut().push(format!("toggle {index} {on}"));
                            cx.notify();
                        })
                        .ok();
                }),
            )
            .child(
                super::CommandPalette::new(
                    "palette",
                    &self.field,
                    "Befehle",
                    [
                        super::Command::new("Neue Stimme").group("Stimmen"),
                        super::Command::new("Stimme löschen").group("Stimmen"),
                        super::Command::new("Export als WAV").group("Datei"),
                    ],
                    "Nichts",
                )
                .open(self.open)
                .on_run(move |index, _, _| ran.borrow_mut().push(format!("run {index}")))
                .on_close(move |_, cx| {
                    closed
                        .update(cx, |board, cx| {
                            board.open = false;
                            board.log.borrow_mut().push("close".into());
                            cx.notify();
                        })
                        .ok();
                }),
            )
    }
}

#[gpui_kit::test]
fn a_toggle_group_is_one_stop_and_the_palette_does_what_fits(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&log);
    let (opened, board) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::parts::words_at_own_size(cx);
        crate::theme::install(cx);
        let board = Rc::new(RefCell::new(None));
        let made_board = Rc::clone(&board);
        let task = gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            let field = cx.new(|cx| gpui_kit::component::input::InputState::new(window, cx));
            let made = cx.new(|_| Commands {
                field,
                open: false,
                on: vec![false; 3],
                log: kept,
            });
            *made_board.borrow_mut() = Some(made.clone());
            made
        });
        (task, board)
    });
    let window = opened.opened(cx).0;
    let board = board.take().expect("the board is made");
    // The toggle group: one stop; → moves the focus without turning anything, Enter turns the key with the focus.
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "right");
    assert!(log.borrow().is_empty(), "an arrow turns nothing");
    press(cx, window, "enter");
    assert_eq!(*log.borrow(), vec!["toggle 1 true".to_string()]);
    // The palette: opened, its field has the focus; "lösch" leaves one command, Enter does it after asking to close.
    cx.update(|cx| {
        board.update(cx, |board, cx| {
            board.open = true;
            cx.notify();
        })
    });
    cx.run_until_parked();
    cx.simulate_input(window, "lösch");
    cx.simulate_keystrokes(window, "enter");
    assert_eq!(
        log.borrow()[1..].to_vec(),
        vec!["close".to_string(), "run 1".to_string()]
    );
    // Opened again, it starts empty; ↓ goes from the first to the second, Escape closes without doing anything.
    cx.update(|cx| {
        board.update(cx, |board, cx| {
            board.open = true;
            cx.notify();
        })
    });
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "down escape");
    assert_eq!(log.borrow().last().map(String::as_str), Some("close"));
    assert_eq!(log.borrow().len(), 4, "Escape did nothing else");
    // The focus is back on the key it was on: Enter turns it off again.
    press(cx, window, "enter");
    assert_eq!(
        log.borrow().last().map(String::as_str),
        Some("toggle 1 false")
    );
}

/// A window with a finder over a few files, which it finds itself as an app does, keeping what it is told.
struct Finding {
    field: Entity<gpui_kit::component::input::InputState>,
    open: bool,
    starting: &'static str,
    query: String,
    log: Rc<RefCell<Vec<String>>>,
}

const FILES: [&str; 4] = ["main.rs", "mod.rs", "Cargo.toml", "make.sh"];

impl Render for Finding {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (asked, ran, closed) = (
            cx.entity().downgrade(),
            Rc::clone(&self.log),
            cx.entity().downgrade(),
        );
        let found = FILES
            .iter()
            .filter(|file| file.starts_with(self.query.as_str()))
            .map(|file| {
                super::Found::new(*file)
                    .matched(0..self.query.chars().count())
                    .place("src")
            });
        div().w(px(800.)).h(px(600.)).child(
            super::Finder::new("finder", &self.field, "Datei öffnen", found, "Keine Datei")
                .open(self.open)
                .starting(self.starting)
                .on_query(move |typed, _, cx| {
                    asked
                        .update(cx, |board, cx| {
                            board.query = typed.to_string();
                            board.log.borrow_mut().push(format!("query {typed:?}"));
                            cx.notify();
                        })
                        .ok();
                })
                .on_run(move |at, _, _| ran.borrow_mut().push(format!("run {at}")))
                .on_close(move |_, cx| {
                    closed
                        .update(cx, |board, cx| {
                            board.open = false;
                            board.log.borrow_mut().push("close".into());
                            cx.notify();
                        })
                        .ok();
                }),
        )
    }
}

#[gpui_kit::test]
fn the_finder_asks_the_app_for_what_is_typed_and_opens_the_row_lit(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&log);
    let (opened, board) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::parts::words_at_own_size(cx);
        crate::theme::install(cx);
        let board = Rc::new(RefCell::new(None));
        let made_board = Rc::clone(&board);
        let task = gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            let field = cx.new(|cx| gpui_kit::component::input::InputState::new(window, cx));
            let made = cx.new(|_| Finding {
                field,
                open: false,
                starting: "",
                query: String::new(),
                log: kept,
            });
            *made_board.borrow_mut() = Some(made.clone());
            made
        });
        (task, board)
    });
    let window = opened.opened(cx).0;
    let board = board.take().expect("the board is made");
    let open = |cx: &mut TestAppContext, starting: &'static str| {
        cx.update(|cx| {
            board.update(cx, |board, cx| {
                board.open = true;
                board.starting = starting;
                cx.notify();
            })
        });
        cx.run_until_parked();
    };
    // Opened, the app is asked for its empty field; "m" asks again, and its rows come: main, mod, make.
    open(cx, "");
    assert_eq!(*log.borrow(), vec![r#"query """#.to_string()]);
    cx.simulate_input(window, "m");
    assert_eq!(
        log.borrow().last().map(String::as_str),
        Some(r#"query "m""#)
    );
    // ↓ lights the second; "a" brings new rows — main, make — and the light goes back to the first.
    cx.simulate_keystrokes(window, "down");
    cx.simulate_input(window, "a");
    cx.simulate_keystrokes(window, "down enter");
    assert_eq!(
        log.borrow()[2..].to_vec(),
        vec![r#"query "ma""#.to_string(), "close".into(), "run 1".into()],
        "the second of the new rows: make.sh"
    );
    // Opened again with words of its own, the app is asked for them; Escape closes and opens nothing.
    let before = log.borrow().len();
    open(cx, "@");
    assert_eq!(
        log.borrow()[before..].to_vec(),
        vec![r#"query "@""#.to_string()],
        "asked for its own words only, not again for what was typed last time"
    );
    cx.simulate_keystrokes(window, "escape");
    assert_eq!(log.borrow().last().map(String::as_str), Some("close"));
    assert!(
        !log.borrow().iter().any(|line| line == "run 0"),
        "Escape opened nothing"
    );
}

/// A window with a search's hits, whose groups the app sets as they come, keeping what is opened.
struct Searching {
    groups: Rc<RefCell<Vec<super::HitGroup>>>,
    log: Rc<RefCell<Vec<String>>>,
}

impl Render for Searching {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let log = Rc::clone(&self.log);
        div().w(px(600.)).child(
            super::SearchHits::new("hits", "Treffer", self.groups.borrow().clone())
                .height(300.)
                .on_pick(move |group, hit, _, _| {
                    log.borrow_mut().push(format!("pick {group} {hit:?}"))
                }),
        )
    }
}

#[gpui_kit::test]
fn search_hits_open_by_keys_and_keep_their_place_as_groups_come(cx: &mut TestAppContext) {
    let file = |key: &'static str| {
        super::HitGroup::new(key, key).hits([
            super::Hit::new(1, "let x", 4..5),
            super::Hit::new(2, "x", 0..1),
        ])
    };
    let groups = Rc::new(RefCell::new(vec![file("a.rs"), file("b.rs")]));
    let log = Rc::new(RefCell::new(Vec::new()));
    let (kept, logged) = (Rc::clone(&groups), Rc::clone(&log));
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Searching {
                    groups: kept,
                    log: logged,
                })
            })
        })
        .opened(cx)
        .0;
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    let last = || log.borrow().last().cloned().unwrap_or_default();
    // ↓ to a.rs's head, Enter opens the file; two more down to its second hit.
    cx.simulate_keystrokes(window, "down enter");
    assert_eq!(last(), "pick 0 None");
    cx.simulate_keystrokes(window, "down down space");
    assert_eq!(last(), "pick 0 Some(1)");
    // A group comes before it: the ring stays on the same hit, now in the second group.
    groups.borrow_mut().insert(0, file("0.rs"));
    cx.update_window(window, |_, window, _| window.refresh())
        .unwrap();
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "enter");
    assert_eq!(last(), "pick 1 Some(1)");
    // ← to its head, ← shuts it: ↓ goes on to b.rs's head.
    cx.simulate_keystrokes(window, "left left down enter");
    assert_eq!(last(), "pick 2 None");
    // → on a shut group opens it again: ↓ goes into its hits.
    cx.simulate_keystrokes(window, "up right down enter");
    assert_eq!(last(), "pick 1 Some(0)");
}

/// Presses `key` down and lets it go: a key — a button, a link — answers when the key comes up.
fn press(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, key: &'static str) {
    let keystroke = gpui_kit::Keystroke::parse(key).expect("a key");
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(
            gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            }),
            cx,
        );
        window.dispatch_event(
            gpui_kit::PlatformInput::KeyUp(gpui_kit::KeyUpEvent { keystroke }),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
}

/// A window with a calendar, a tree and a long list, keeping what they report.
struct Ways {
    log: Rc<RefCell<Vec<String>>>,
}

impl Render for Ways {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let steps = Rc::clone(&self.log);
        let (days, folders, rows) = (
            Rc::clone(&self.log),
            Rc::clone(&self.log),
            Rc::clone(&self.log),
        );
        let names = super::CalendarNames::new(
            ["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"],
            ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
            "Zurück",
            "Weiter",
        );
        let today = super::NaiveDate::from_ymd_opt(2026, 11, 21).expect("a day");
        div()
            .w(px(800.))
            .child(
                super::Calendar::new("calendar", &names)
                    .today(today)
                    .on_pick(move |day, _, _| days.borrow_mut().push(format!("day {day}"))),
            )
            .child(
                super::Tree::new(
                    "tree",
                    "Ordner",
                    [
                        super::TreeItem::new("A").children([super::TreeItem::new("A1")]),
                        super::TreeItem::new("B"),
                    ],
                )
                .on_pick(move |path, _, _| folders.borrow_mut().push(format!("path {path:?}"))),
            )
            .child(
                super::Stepper::new("steps", "Schritte", ["Eins", "Zwei", "Drei"])
                    .at(2)
                    .on_pick(move |index, _, _| steps.borrow_mut().push(format!("step {index}"))),
            )
            .child(
                super::LongList::new("list", "Zeilen", 1000, |index, _, _| {
                    div().child(index.to_string()).into_any_element()
                })
                .on_pick(move |index, _, _| rows.borrow_mut().push(format!("row {index}"))),
            )
    }
}

#[gpui_kit::test]
fn a_calendar_a_tree_and_a_long_list_answer_their_keys(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&log);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Ways { log: kept })
            })
        })
        .opened(cx)
        .0;
    let next = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| window.focus_next(cx))
            .unwrap();
        cx.run_until_parked();
    };
    // The calendar: its month keys come first, then the days, one stop; the ring starts on today.
    next(cx);
    next(cx);
    next(cx);
    cx.simulate_keystrokes(window, "right down pagedown enter");
    assert_eq!(
        log.borrow().last().map(String::as_str),
        Some("day 2026-12-29")
    );
    // The tree: → opens the first row, ↓ goes into it, Enter chooses.
    next(cx);
    cx.simulate_keystrokes(window, "right down enter");
    assert_eq!(log.borrow().last().map(String::as_str), Some("path [0, 0]"));
    // The stepper: the two steps done are stops, Enter goes back to one.
    next(cx);
    next(cx);
    cx.simulate_keystrokes(window, "enter");
    assert_eq!(log.borrow().last().map(String::as_str), Some("step 1"));
    // The long list, nothing chosen in it: ↓ chooses the first row, End the last.
    next(cx);
    cx.simulate_keystrokes(window, "down");
    assert_eq!(log.borrow().last().map(String::as_str), Some("row 0"));
    cx.simulate_keystrokes(window, "end");
    assert_eq!(log.borrow().last().map(String::as_str), Some("row 999"));
}

/// A window with a colour picker, keeping the colours it reports.
struct Colours {
    told: Rc<RefCell<Vec<String>>>,
}

impl Render for Colours {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let told = Rc::clone(&self.told);
        let names = super::ColorNames::new("Fläche", "Farbton", "Deckkraft", "Hex", "Vorgaben");
        div().w(px(400.)).child(
            super::ColorPicker::new("picker", &names, gpui_kit::hsla(0., 0., 0.5, 1.))
                .swatches([gpui_kit::hsla(0., 1., 0.5, 1.)])
                .on_change(move |colour, _, _| {
                    told.borrow_mut()
                        .push(super::color::hex_of(colour).to_string())
                }),
        )
    }
}

#[gpui_kit::test]
fn the_colour_field_the_hue_and_a_swatch_answer_their_keys(cx: &mut TestAppContext) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&told);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Colours { told: kept })
            })
        })
        .opened(cx)
        .0;
    let next = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| window.focus_next(cx))
            .unwrap();
        cx.run_until_parked();
    };
    // The field: grey at half light; ↑ brightens it a step.
    next(cx);
    cx.simulate_keystrokes(window, "up");
    assert_eq!(told.borrow().last().map(String::as_str), Some("#828282"));
    // Past the hue track and the hex field, the swatch: Enter takes it.
    next(cx);
    next(cx);
    next(cx);
    cx.simulate_keystrokes(window, "enter");
    assert_eq!(told.borrow().last().map(String::as_str), Some("#FF0000"));
}

/// A window with a data grid, keeping what it reports.
struct Grid {
    chosen: Rc<std::collections::BTreeSet<usize>>,
    log: Rc<RefCell<Vec<String>>>,
}

impl Render for Grid {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let (sorts, edits, lays) = (
            Rc::clone(&self.log),
            Rc::clone(&self.log),
            Rc::clone(&self.log),
        );
        let selects = Rc::clone(&self.log);
        div().w(px(600.)).child(
            super::DataGrid::new(
                "grid",
                "Stimmen",
                [
                    super::GridColumn::new("name", "Name").sortable().editable(),
                    super::GridColumn::new("language", "Sprache"),
                ],
                1000,
                |row, key| format!("{key} {row}").into(),
            )
            .selected(&self.chosen)
            .on_select(move |rows, _, cx| {
                selects.borrow_mut().push(format!("select {rows:?}"));
                this.update(cx, |grid, cx| {
                    grid.chosen = Rc::new(rows);
                    cx.notify();
                })
                .ok();
            })
            .on_sort(move |key, order, _, _| {
                sorts.borrow_mut().push(format!("sort {key} {order:?}"))
            })
            .on_edit(move |row, key, words, _, _| {
                edits.borrow_mut().push(format!("edit {row} {key} {words}"))
            })
            .on_layout(move |layout, _, _| {
                let columns: Vec<String> = layout
                    .iter()
                    .map(|column| format!("{} {}", column.key, column.width))
                    .collect();
                lays.borrow_mut()
                    .push(format!("layout {}", columns.join(", ")));
            }),
        )
    }
}

#[gpui_kit::test]
fn a_data_grid_chooses_runs_writes_a_cell_and_sizes_moves_and_sorts_its_columns(
    cx: &mut TestAppContext,
) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&log);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Grid {
                    chosen: Rc::default(),
                    log: kept,
                })
            })
        })
        .opened(cx)
        .0;
    let next = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| window.focus_next(cx))
            .unwrap();
        cx.run_until_parked();
    };
    let last = |log: &Rc<RefCell<Vec<String>>>| log.borrow().last().cloned().unwrap_or_default();
    // The grid is one stop: ↓ puts the cursor on the first row and chooses it, ⇧↓ grows the run, Space lets one go.
    next(cx);
    cx.simulate_keystrokes(window, "down");
    assert_eq!(last(&log), "select {0}");
    cx.simulate_keystrokes(window, "shift-down shift-down");
    assert_eq!(last(&log), "select {0, 1, 2}");
    cx.simulate_keystrokes(window, "space");
    assert_eq!(last(&log), "select {0, 1}");
    // Enter opens the cursor's cell — the name column is first — and Enter again keeps what is written there.
    cx.simulate_keystrokes(window, "enter");
    cx.run_until_parked();
    cx.simulate_input(window, "!");
    cx.simulate_keystrokes(window, "enter");
    assert_eq!(last(&log), "edit 2 name name 2!");
    // Esc leaves a cell as it was.
    cx.simulate_keystrokes(window, "enter");
    cx.run_until_parked();
    cx.simulate_input(window, "?");
    cx.simulate_keystrokes(window, "escape");
    assert_eq!(last(&log), "edit 2 name name 2!", "nothing new was kept");
    // The first head: Enter sorts by it, ⌥→ makes it wider, ⌥⌘→ moves it after the next.
    next(cx);
    press(cx, window, "enter");
    assert_eq!(last(&log), "sort name Rising");
    cx.simulate_keystrokes(window, "alt-right");
    assert_eq!(last(&log), "layout name 176, language 160");
    // ⌥⌘ on macOS, Alt+Ctrl elsewhere: the system's own second modifier.
    cx.simulate_keystrokes(window, "alt-secondary-right");
    assert_eq!(last(&log), "layout language 160, name 176");
}

/// A window with a board of two lanes, keeping what moved where.
struct Lanes {
    lanes: Vec<(&'static str, Vec<&'static str>)>,
    log: Rc<RefCell<Vec<String>>>,
}

impl Render for Lanes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let lanes = self.lanes.iter().map(|(key, names)| {
            let (this, log) = (cx.entity().downgrade(), Rc::clone(&self.log));
            let items = names
                .iter()
                .map(|name| super::SortItem::new(*name, *name, div().child(*name)));
            super::SortLane::new("board", *key, *key, items)
                .disabled(*key == "held")
                .on_move(move |to, _, cx| {
                    log.borrow_mut()
                        .push(format!("{} {} → {} {}", to.key, to.from, to.to, to.index));
                    this.update(cx, |lanes, cx| {
                        let from = lanes
                            .lanes
                            .iter()
                            .position(|(key, _)| *key == to.from.as_ref());
                        let item = from.and_then(|from| {
                            let at = lanes.lanes[from]
                                .1
                                .iter()
                                .position(|name| *name == to.key.as_ref())?;
                            Some(lanes.lanes[from].1.remove(at))
                        });
                        if let (Some(item), Some((_, names))) = (
                            item,
                            lanes
                                .lanes
                                .iter_mut()
                                .find(|(key, _)| *key == to.to.as_ref()),
                        ) {
                            names.insert(to.index.min(names.len()), item);
                        }
                        cx.notify();
                    })
                    .ok();
                })
        });
        div().w(px(600.)).child(super::SortBoard::new(lanes))
    }
}

#[gpui_kit::test]
fn an_item_is_taken_up_moved_along_its_lane_and_to_the_next_and_put_down_or_back(
    cx: &mut TestAppContext,
) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&log);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Lanes {
                    lanes: vec![
                        ("todo", vec!["a", "b", "c"]),
                        ("done", vec!["d"]),
                        ("held", vec!["e"]),
                    ],
                    log: kept,
                })
            })
        })
        .opened(cx)
        .0;
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    let last = |log: &Rc<RefCell<Vec<String>>>| log.borrow().last().cloned().unwrap_or_default();
    // Within its lane: ↓ to b, Space takes it, ↓ past c, Space puts it down at the end.
    cx.simulate_keystrokes(window, "down space down space");
    assert_eq!(last(&log), "b todo → todo 2");
    // To the lane beside: a taken up, → to done, where it stands at the end; ↑ before d; Space.
    cx.simulate_keystrokes(window, "home space right up space");
    assert_eq!(last(&log), "a todo → done 0");
    // Esc puts an item back: nothing moved.
    let moves = log.borrow().len();
    cx.simulate_keystrokes(window, "space down escape");
    assert_eq!(log.borrow().len(), moves, "Esc moved nothing");
    // A disabled lane takes nothing: in done, a is taken up, → to the disabled lane is refused, and Space puts it
    // down where it was — no move. Then ↓ and Space move it after d.
    cx.simulate_keystrokes(window, "space right space");
    assert_eq!(
        log.borrow().len(),
        moves,
        "nothing carried into the disabled lane"
    );
    cx.simulate_keystrokes(window, "space down space");
    assert_eq!(last(&log), "a done → done 1");
}

/// A window with a tree whose rows can be moved, keeping what moved where.
struct Rows2 {
    log: Rc<RefCell<Vec<String>>>,
}

impl Render for Rows2 {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let log = Rc::clone(&self.log);
        div().w(px(400.)).child(
            super::Tree::new(
                "tree",
                "Ordner",
                [
                    super::TreeItem::new("A").children([super::TreeItem::new("A1")]),
                    super::TreeItem::new("B"),
                ],
            )
            .on_move(move |to, _, _| {
                log.borrow_mut()
                    .push(format!("{:?} → {:?}", to.from, to.to))
            }),
        )
    }
}

#[gpui_kit::test]
fn option_and_the_arrows_move_a_row_of_a_tree(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&log);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Rows2 { log: kept })
            })
        })
        .opened(cx)
        .0;
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    let last = |log: &Rc<RefCell<Vec<String>>>| log.borrow().last().cloned().unwrap_or_default();
    // The ring is on A: ⌥↓ moves it after B. The app here keeps its rows, so the ring then stands on B.
    cx.simulate_keystrokes(window, "alt-down");
    assert_eq!(last(&log), "[0] → [1]");
    // ⌥→ moves B into A, as its last.
    cx.simulate_keystrokes(window, "alt-right");
    assert_eq!(last(&log), "[1] → [0, 1]");
    // Without ⌥ the arrows only move the ring.
    let moves = log.borrow().len();
    cx.simulate_keystrokes(window, "up down");
    assert_eq!(log.borrow().len(), moves);
}

/// A window with a tree of folders read as they open: what opened and closed and what was chosen is kept, and a
/// folder's entries come once it was opened.
struct Folders {
    log: Rc<RefCell<Vec<String>>>,
    read: Rc<RefCell<bool>>,
    chosen: Rc<RefCell<Option<Vec<usize>>>>,
}

impl Render for Folders {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (opened, picked) = (Rc::clone(&self.log), Rc::clone(&self.log));
        let read = Rc::clone(&self.read);
        let src = super::TreeItem::new("src").branch();
        let src = if *self.read.borrow() {
            src.children([super::TreeItem::new("main.rs").leaf()])
        } else {
            src
        };
        div().w(px(400.)).child(
            super::Tree::new(
                "folders",
                "Ordner",
                [
                    src,
                    super::TreeItem::new("docs").children([super::TreeItem::new("a.md")]),
                    super::TreeItem::new("target").faint().branch(),
                ],
            )
            .chosen(self.chosen.borrow().clone())
            .on_open(move |path, open, _, _| {
                opened.borrow_mut().push(format!("{path:?} {open}"));
                *read.borrow_mut() = true;
            })
            .on_pick(move |path, _, _| picked.borrow_mut().push(format!("pick {path:?}"))),
        )
    }
}

#[gpui_kit::test]
fn a_folder_without_entries_yet_opens_tells_the_app_and_keeps_its_place_when_they_come(
    cx: &mut TestAppContext,
) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let chosen = Rc::new(RefCell::new(None));
    let (kept, chose) = (Rc::clone(&log), Rc::clone(&chosen));
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Folders {
                    log: kept,
                    read: Rc::new(RefCell::new(false)),
                    chosen: chose,
                })
            })
        })
        .opened(cx)
        .0;
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    let last = |log: &Rc<RefCell<Vec<String>>>| log.borrow().last().cloned().unwrap_or_default();
    // The ring is on src, which holds nothing yet: → opens it, and the app is told.
    cx.simulate_keystrokes(window, "right");
    assert_eq!(last(&log), "[0] true");
    // Its entries came: it stays open, and the ring goes on into them.
    cx.update_window(window, |_, window, _| window.refresh())
        .unwrap();
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "down enter");
    assert_eq!(last(&log), "pick [0, 0]");
    // ← goes up to src, ← again closes it.
    cx.simulate_keystrokes(window, "left left");
    assert_eq!(last(&log), "[0] false");
    // The app chooses a row inside docs: docs opens, and the app hears it after the frame.
    *chosen.borrow_mut() = Some(vec![1, 0]);
    cx.update_window(window, |_, window, _| window.refresh())
        .unwrap();
    cx.run_until_parked();
    assert_eq!(last(&log), "[1] true");
}

/// A window with folders named by their keys, as a project's files are read again: the app sets which there are, and
/// keeps the last row chosen.
struct Keyed {
    names: Rc<RefCell<Vec<&'static str>>>,
    log: Rc<RefCell<Vec<String>>>,
}

impl Render for Keyed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let rows: Vec<super::TreeItem> = self
            .names
            .borrow()
            .iter()
            .map(|name| {
                super::TreeItem::new(*name)
                    .key(*name)
                    .children([super::TreeItem::new("inner").key("inner")])
            })
            .collect();
        let log = Rc::clone(&self.log);
        div().w(px(400.)).child(
            super::Tree::new("keyed", "Ordner", rows)
                .on_pick(move |path, _, _| log.borrow_mut().push(format!("{path:?}"))),
        )
    }
}

#[gpui_kit::test]
fn an_open_folder_stays_open_when_rows_come_before_it_and_closes_when_its_key_is_gone(
    cx: &mut TestAppContext,
) {
    let names = Rc::new(RefCell::new(vec!["src", "docs"]));
    let log = Rc::new(RefCell::new(Vec::new()));
    let (kept, logged) = (Rc::clone(&names), Rc::clone(&log));
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Keyed {
                    names: kept,
                    log: logged,
                })
            })
        })
        .opened(cx)
        .0;
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    // The last row shown, chosen with End and Enter, after the app drew the folders again.
    let last = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, _| window.refresh())
            .unwrap();
        cx.run_until_parked();
        cx.simulate_keystrokes(window, "end enter");
        log.borrow().last().cloned().unwrap_or_default()
    };
    // docs opens: down to it, → opens it; its row inside is last.
    cx.simulate_keystrokes(window, "down right");
    assert_eq!(last(cx), "[1, 0]");
    // .git comes before both: docs stays open, not src in its place.
    names.borrow_mut().insert(0, ".git");
    assert_eq!(last(cx), "[2, 0]");
    // docs is gone: nothing is open.
    names.borrow_mut().retain(|name| *name != "docs");
    assert_eq!(last(cx), "[1]");
    // docs comes back closed.
    names.borrow_mut().push("docs");
    assert_eq!(last(cx), "[2]");
}

/// A window with a text field and a key, to see where ⌘Z goes.
struct Typed {
    field: Entity<gpui_kit::component::input::InputState>,
}

impl Render for Typed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The shell's context, as round an app: the app's ⌘Z is bound there.
        div()
            .key_context(crate::shell::CONTEXT)
            .w(px(300.))
            .child(super::TextField::new(&self.field))
            .child(super::Key::new("key", "Taste"))
    }
}

#[gpui_kit::test]
fn command_z_takes_back_the_app_s_step_unless_a_field_with_the_focus_takes_it(
    cx: &mut TestAppContext,
) {
    let value = Rc::new(RefCell::new(1));
    let made = Rc::new(RefCell::new(None));
    let kept = Rc::clone(&made);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            crate::undo::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                let field = cx.new(|cx| gpui_kit::component::input::InputState::new(window, cx));
                *kept.borrow_mut() = Some(field.clone());
                cx.new(|_| Typed { field })
            })
        })
        .opened(cx)
        .0;
    let (back, again) = (Rc::clone(&value), Rc::clone(&value));
    cx.update(|cx| {
        crate::undo::record(
            crate::undo::Step::new(
                "Eins",
                move |_| *back.borrow_mut() = 0,
                move |_| *again.borrow_mut() = 1,
            ),
            cx,
        );
    });
    // The field has the focus and something typed: ⌘Z is the field's, the app's step stays.
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    cx.simulate_input(window, "ab");
    let field = made.borrow().clone().expect("the field");
    let (back_key, again_key) = if cfg!(target_os = "macos") {
        ("cmd-z", "cmd-shift-z")
    } else {
        ("ctrl-z", "ctrl-y")
    };
    cx.simulate_keystrokes(window, back_key);
    assert_eq!(*value.borrow(), 1, "the field took ⌘Z");
    assert_eq!(
        cx.update(|cx| field.read(cx).value()).as_ref(),
        "",
        "and took back its typing"
    );
    // The key has the focus: ⌘Z takes back the app's step, ⇧⌘Z makes it again.
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    cx.simulate_keystrokes(window, back_key);
    assert_eq!(*value.borrow(), 0);
    cx.simulate_keystrokes(window, again_key);
    assert_eq!(*value.borrow(), 1);
}

/// What a window with a sheet over a page counted: presses on the page, the sheet's asks to close, and the Escapes
/// that reached the field in it.
#[derive(Default)]
struct Counted {
    presses: RefCell<usize>,
    closes: RefCell<usize>,
    escapes: RefCell<usize>,
}

/// A window with a page that counts its presses, and a sheet over it holding a field — one that closes as a sheet does
/// unless told (`terminal`), or one as a terminal wants: Escape left to it, a press beside the way out.
struct Sheeted {
    open: bool,
    terminal: bool,
    field: FocusHandle,
    counted: Rc<Counted>,
}

impl Render for Sheeted {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (pressed, escaped) = (Rc::clone(&self.counted), Rc::clone(&self.counted));
        let close = cx.entity().downgrade();
        div()
            .size_full()
            .on_mouse_down(MouseButton::Left, move |_, _, _| {
                *pressed.presses.borrow_mut() += 1
            })
            .child(
                super::Sheet::new("sheet", "Neues Projekt")
                    .open(self.open)
                    .content(
                        div()
                            .id("field")
                            .debug_selector(|| "sheet-field".into())
                            .track_focus(&self.field)
                            .on_key_down(move |event, _, _| {
                                if event.keystroke.key == "escape" {
                                    *escaped.escapes.borrow_mut() += 1;
                                }
                            })
                            .child("Name"),
                    )
                    .focus_into(self.field.clone())
                    .escape_closes(!self.terminal)
                    .close_on_press_beside(self.terminal)
                    .on_close(move |_, cx| {
                        close
                            .update(cx, |sheeted, cx| {
                                *sheeted.counted.closes.borrow_mut() += 1;
                                sheeted.open = false;
                                cx.notify();
                            })
                            .ok();
                    }),
            )
    }
}

/// Opens a window with a sheet standing open over a page, as `Sheeted` with `terminal`: the window, the field in it,
/// and what was counted.
fn sheeted(terminal: bool, cx: &mut TestAppContext) -> (AnyWindowHandle, FocusHandle, Rc<Counted>) {
    let counted = Rc::new(Counted::default());
    let kept = Rc::clone(&counted);
    let field = Rc::new(RefCell::new(None));
    let kept_field = Rc::clone(&field);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|cx| {
                    let handle = cx.focus_handle();
                    *kept_field.borrow_mut() = Some(handle.clone());
                    Sheeted {
                        open: true,
                        terminal,
                        field: handle,
                        counted: kept,
                    }
                })
            })
        })
        .opened(cx)
        .0;
    cx.run_until_parked();
    let field = field.borrow().clone().expect("the view was built");
    (window, field, counted)
}

/// A press low on the dimmed page, far under the sheet.
fn press_beside(window: AnyWindowHandle, cx: &mut TestAppContext) {
    let mut visual = gpui_kit::VisualTestContext::from_window(window, cx);
    let viewport = visual.update(|window, _| window.viewport_size());
    visual.simulate_click(point(px(40.), viewport.height - px(40.)), Modifiers::none());
    visual.run_until_parked();
}

/// A press on the field inside the sheet.
fn press_inside(window: AnyWindowHandle, cx: &mut TestAppContext) {
    let mut visual = gpui_kit::VisualTestContext::from_window(window, cx);
    let field = visual
        .debug_bounds("sheet-field")
        .expect("the field was drawn");
    visual.simulate_click(field.center(), Modifiers::none());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn a_sheet_takes_the_focus_keeps_the_page_from_presses_and_closes_only_on_escape(
    cx: &mut TestAppContext,
) {
    let (window, field, counted) = sheeted(false, cx);
    let focused = cx
        .update_window(window, |_, window, _| field.is_focused(window))
        .unwrap();
    assert!(focused, "the field the owner named has the focus");

    press_beside(window, cx);
    assert_eq!(
        *counted.presses.borrow(),
        0,
        "the page behind is out of reach"
    );
    assert_eq!(
        *counted.closes.borrow(),
        0,
        "a press beside a sheet does not throw its work away"
    );

    cx.simulate_keystrokes(window, "escape");
    cx.run_until_parked();
    assert_eq!(*counted.closes.borrow(), 1);
}

#[gpui_kit::test]
fn a_sheet_holding_a_terminal_leaves_escape_to_it_and_closes_on_a_press_beside(
    cx: &mut TestAppContext,
) {
    let (window, _, counted) = sheeted(true, cx);
    cx.simulate_keystrokes(window, "escape");
    cx.run_until_parked();
    assert_eq!(
        *counted.escapes.borrow(),
        1,
        "Escape reaches what the sheet holds"
    );
    assert_eq!(*counted.closes.borrow(), 0, "and does not close it");

    press_inside(window, cx);
    assert_eq!(
        *counted.closes.borrow(),
        0,
        "a press inside the sheet is not beside it"
    );

    press_beside(window, cx);
    assert_eq!(
        *counted.closes.borrow(),
        1,
        "a press beside it asks it to close"
    );
    assert_eq!(
        *counted.presses.borrow(),
        0,
        "and does not reach the page behind"
    );
}

/// A window with a plane at its top left, 400 by 300, keeping each view and each frame it is told of.
struct Drawing {
    views: Rc<RefCell<Vec<super::PlaneView>>>,
    frames: Rc<RefCell<Vec<gpui_kit::Bounds<f32>>>>,
}

impl Render for Drawing {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (views, frames) = (Rc::clone(&self.views), Rc::clone(&self.frames));
        div().w(px(400.)).h(px(300.)).child(
            super::Plane::new("plane", "Zeichenfläche", |_, _, _| {
                div().into_any_element()
            })
            .grid(10.)
            .on_view(move |view, _, _| views.borrow_mut().push(view))
            .on_select(move |frame, _, _, _| frames.borrow_mut().push(frame)),
        )
    }
}

#[gpui_kit::test]
fn the_plane_zooms_and_moves_by_its_keys_and_a_drag_draws_a_frame_that_chooses(
    cx: &mut TestAppContext,
) {
    let views = Rc::new(RefCell::new(Vec::new()));
    let frames = Rc::new(RefCell::new(Vec::new()));
    let (seen, framed) = (Rc::clone(&views), Rc::clone(&frames));
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Drawing {
                    views: seen,
                    frames: framed,
                })
            })
        })
        .opened(cx)
        .0;
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    let last = |views: &Rc<RefCell<Vec<super::PlaneView>>>| {
        *views.borrow().last().expect("a view was told")
    };
    // + zooms round the middle: the plane's point there stays.
    cx.simulate_keystrokes(window, "=");
    let near = last(&views);
    assert_eq!(near.zoom, 1.25);
    assert_eq!(near.to_plane(point(px(200.), px(150.))), point(200., 150.));
    // 0 shows the plane at its own size again; → looks further right: what is seen moves left.
    cx.simulate_keystrokes(window, "0 right");
    let moved = last(&views);
    assert_eq!(moved.zoom, 1.);
    assert_eq!(moved.to_screen(point(40., 0.)).x, px(0.));
    let told = views.borrow().len();
    cx.simulate_keystrokes(window, "cmd-=");
    assert_eq!(views.borrow().len(), told, "a key with ⌘ is the app's");

    // A drag over the bare ground draws a frame; it tells the part of the plane it covers.
    let mut visual = gpui_kit::VisualTestContext::from_window(window, cx);
    visual.simulate_mouse_down(
        point(px(100.), px(100.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.simulate_mouse_move(
        point(px(160.), px(130.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.simulate_mouse_up(
        point(px(160.), px(130.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.run_until_parked();
    let frame = *frames.borrow().last().expect("the frame was told");
    assert_eq!(frame.origin, point(140., 100.));
    assert_eq!(frame.size, gpui_kit::size(60., 30.));
    // The middle button drags the plane.
    visual.simulate_mouse_down(
        point(px(100.), px(100.)),
        MouseButton::Middle,
        Modifiers::none(),
    );
    visual.simulate_mouse_move(
        point(px(120.), px(90.)),
        MouseButton::Middle,
        Modifiers::none(),
    );
    visual.simulate_mouse_up(
        point(px(120.), px(90.)),
        MouseButton::Middle,
        Modifiers::none(),
    );
    visual.run_until_parked();
    assert_eq!(
        last(&views).to_screen(point(40., 0.)),
        point(px(20.), px(-10.))
    );
    assert_eq!(
        frames.borrow().len(),
        1,
        "a drag of the plane draws no frame"
    );
}

/// A conversation: lines in an area that follows its end, and a field that sends.
struct Talk {
    lines: usize,
    busy: bool,
    input: Entity<TextareaState>,
    sent: Rc<RefCell<Vec<String>>>,
}

impl Render for Talk {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let sent = Rc::clone(&self.sent);
        let lines = div()
            .flex()
            .flex_col()
            .children((0..self.lines).map(|line| {
                div()
                    .h(px(20.))
                    .debug_selector(move || format!("line-{line}"))
                    .child(format!("Zeile {line}"))
            }));
        div()
            .w(px(400.))
            .h(px(400.))
            .flex()
            .flex_col()
            .child(
                div().h(px(100.)).child(
                    super::ScrollArea::new("log", "Verlauf", lines).follow_end("Zum Neuesten"),
                ),
            )
            .child(
                super::ChatInput::new("input", &self.input, "Nachricht", "Senden", "Anhalten")
                    .busy(self.busy)
                    .on_send(move |words, _, _| sent.borrow_mut().push(words.to_string())),
            )
    }
}

#[gpui_kit::test]
fn the_log_follows_its_end_until_scrolled_away_and_enter_sends_what_is_written(
    cx: &mut TestAppContext,
) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&sent);
    let (opened, talk) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::parts::words_at_own_size(cx);
        crate::theme::install(cx);
        let talk = Rc::new(RefCell::new(None));
        let made_talk = Rc::clone(&talk);
        let task = gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            let input = cx.new(|cx| super::ChatInput::state("Nachricht schreiben", window, cx));
            let made = cx.new(|_| Talk {
                lines: 10,
                busy: false,
                input,
                sent: kept,
            });
            *made_talk.borrow_mut() = Some(made.clone());
            made
        });
        (task, talk)
    });
    let window = opened.opened(cx).0;
    let talk = talk.take().expect("the talk is made");
    let mut visual = gpui_kit::VisualTestContext::from_window(window, cx);
    visual.run_until_parked();
    let bottom = |visual: &mut gpui_kit::VisualTestContext, line: &'static str| {
        visual
            .debug_bounds(line)
            .expect("the line is drawn")
            .bottom()
    };
    // It opens at its end, and what is added comes into view while the reader stands there.
    assert_eq!(bottom(&mut visual, "line-9"), px(100.));
    let more = |visual: &mut gpui_kit::VisualTestContext| {
        visual.update(|_, cx| {
            talk.update(cx, |talk, cx| {
                talk.lines += 5;
                cx.notify();
            })
        });
        visual.run_until_parked();
    };
    more(&mut visual);
    assert_eq!(bottom(&mut visual, "line-14"), px(100.));
    // Scrolled away, the reader stays where they are.
    visual.simulate_event(gpui_kit::ScrollEvent {
        position: point(px(50.), px(50.)),
        delta: gpui_kit::ScrollDelta::Pixels(point(px(0.), px(60.))),
        ..Default::default()
    });
    visual.run_until_parked();
    assert_eq!(bottom(&mut visual, "line-14"), px(160.));
    more(&mut visual);
    assert_eq!(bottom(&mut visual, "line-14"), px(160.), "not taken along");

    // Enter sends what is written, without the room round it, and empties the field; ⇧Enter breaks the line.
    let input = visual.update(|_, cx| talk.read(cx).input.clone());
    visual.update(|window, cx| input.focus_handle(cx).focus(window, cx));
    visual.simulate_input("Hallo");
    visual.simulate_keystrokes("shift-enter");
    visual.simulate_input("Welt ");
    visual.simulate_keystrokes("enter");
    assert_eq!(*sent.borrow(), vec!["Hallo\nWelt".to_owned()]);
    assert_eq!(
        visual.update(|_, cx| input.read(cx).value().to_string()),
        ""
    );
    // Only room is never sent; while an answer is being written, Enter keeps what is written.
    visual.simulate_input("  ");
    visual.simulate_keystrokes("enter");
    assert_eq!(sent.borrow().len(), 1);
    visual.update(|_, cx| {
        talk.update(cx, |talk, cx| {
            talk.busy = true;
            cx.notify();
        })
    });
    visual.run_until_parked();
    visual.simulate_input("Noch");
    visual.simulate_keystrokes("enter");
    assert_eq!(sent.borrow().len(), 1);
    assert_eq!(
        visual.update(|_, cx| input.read(cx).value().trim().to_owned()),
        "Noch"
    );
}

/// A player of something 100 seconds long that keeps where it was asked to stand — or, while it does not `follow`,
/// only notes it, as a player whose decoder answers late — and whether to play; and under it a second player of the
/// same id elsewhere, which notes what it is asked.
struct Tune {
    at: f32,
    follow: bool,
    playing: bool,
    asked: Rc<RefCell<Vec<f32>>>,
    other: Rc<RefCell<Vec<f32>>>,
}

impl Render for Tune {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (seek, play) = (cx.entity().downgrade(), cx.entity().downgrade());
        let other = Rc::clone(&self.other);
        let names = super::MediaNames::new(
            "Abspielen",
            "Pause",
            "Position",
            "Lautstärke",
            "Stumm",
            "Ton an",
            "Tempo",
        );
        let first = div().id("first").child(
            super::MediaPlayer::new("player", "Aufnahme", &names)
                .time(self.at, 100.)
                .playing(self.playing)
                .on_seek(move |at, _, cx| {
                    seek.update(cx, |tune, cx| {
                        tune.asked.borrow_mut().push(at);
                        if tune.follow {
                            tune.at = at;
                            cx.notify();
                        }
                    })
                    .ok();
                })
                .on_play(move |playing, _, cx| {
                    play.update(cx, |tune, cx| {
                        tune.playing = playing;
                        cx.notify();
                    })
                    .ok();
                }),
        );
        let second = div().id("second").child(
            super::MediaPlayer::new("player", "Zweite Aufnahme", &names)
                .time(0., 100.)
                .on_seek(move |at, _, _| other.borrow_mut().push(at)),
        );
        div().w(px(400.)).child(first).child(second)
    }
}

#[gpui_kit::test]
fn the_timeline_goes_where_it_is_pressed_and_dragged_and_its_keys_step_it(cx: &mut TestAppContext) {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let other = Rc::new(RefCell::new(Vec::new()));
    let (kept, kept_other) = (Rc::clone(&asked), Rc::clone(&other));
    let (opened, tune) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::parts::words_at_own_size(cx);
        crate::theme::install(cx);
        let tune = Rc::new(RefCell::new(None));
        let made_tune = Rc::clone(&tune);
        let task = gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
            let made = cx.new(|_| Tune {
                at: 20.,
                follow: true,
                playing: false,
                asked: kept,
                other: kept_other,
            });
            *made_tune.borrow_mut() = Some(made.clone());
            made
        });
        (task, tune)
    });
    let window = opened.opened(cx).0;
    let tune = tune.take().expect("the tune is made");
    let mut visual = gpui_kit::VisualTestContext::from_window(window, cx);
    visual.run_until_parked();
    // The timeline runs between the two times, 44 px and a gap of 8 each; its thumb keeps 10 px free at both ends:
    // its 0 stands at x 62, its end at 338, along the middle of its first row.
    let (start, end, row) = (62., 338., px(16.));
    let at = |share: f32| px(start + (end - start) * share);
    visual.simulate_mouse_down(point(at(0.5), row), MouseButton::Left, Modifiers::none());
    assert_eq!(
        asked.borrow().last().copied(),
        Some(50.),
        "a press goes there at once"
    );
    visual.simulate_mouse_move(point(at(0.6), row), MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(point(at(0.75), row), MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(point(px(390.), row), MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_up(point(px(390.), row), MouseButton::Left, Modifiers::none());
    visual.run_until_parked();
    assert!(
        asked.borrow().contains(&75.),
        "a drag goes on from there: {:?}",
        asked.borrow()
    );
    assert_eq!(
        asked.borrow().last().copied(),
        Some(100.),
        "past the end, it stands at the end"
    );

    // The press gave it the focus: the arrows step it five seconds, Home and End go to the ends.
    visual.simulate_keystrokes("left left");
    assert_eq!(visual.update(|_, cx| tune.read(cx).at), 90.);
    visual.simulate_keystrokes("home");
    assert_eq!(visual.update(|_, cx| tune.read(cx).at), 0.);
    let told = asked.borrow().len();
    visual.simulate_keystrokes("cmd-right");
    assert_eq!(asked.borrow().len(), told, "a key with ⌘ is the app's");
    visual.simulate_keystrokes("left");
    assert_eq!(
        asked.borrow().len(),
        told,
        "at its start, ← asks for nothing"
    );
    // Keys faster than the app answers step on from what they asked for.
    visual.update(|_, cx| tune.update(cx, |tune, _| tune.follow = false));
    visual.simulate_keystrokes("right right right");
    assert_eq!(asked.borrow()[told..], [5., 10., 15.]);

    // The key under it plays, and pauses again.
    let key = point(px(16.), px(32. + 8. + 16.));
    visual.simulate_click(key, Modifiers::none());
    assert!(visual.update(|_, cx| tune.read(cx).playing));
    visual.simulate_click(key, Modifiers::none());
    assert!(!visual.update(|_, cx| tune.read(cx).playing));
}

/// A rating that keeps the stars it is given — or, while it does not `follow`, only notes them, as an app that
/// answers late.
struct Stars {
    stars: u8,
    follow: bool,
    asked: Vec<u8>,
}

impl Render for Stars {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rate = cx.entity().downgrade();
        div().child(
            super::Rating::new("rating", "Bewertung", f32::from(self.stars)).on_rate(
                move |stars, _, cx| {
                    rate.update(cx, |rating, cx| {
                        rating.asked.push(stars);
                        if rating.follow {
                            rating.stars = stars;
                            cx.notify();
                        }
                    })
                    .ok();
                },
            ),
        )
    }
}

#[gpui_kit::test]
fn a_rating_is_a_stop_whose_keys_give_take_and_set_stars(cx: &mut TestAppContext) {
    let (opened, stars) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::parts::words_at_own_size(cx);
        crate::theme::install(cx);
        let stars = Rc::new(RefCell::new(None));
        let made_stars = Rc::clone(&stars);
        let task = gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
            let made = cx.new(|_| Stars {
                stars: 3,
                follow: true,
                asked: Vec::new(),
            });
            *made_stars.borrow_mut() = Some(made.clone());
            made
        });
        (task, stars)
    });
    let window = opened.opened(cx).0;
    let stars = stars.take().expect("the rating is made");
    let mut visual = gpui_kit::VisualTestContext::from_window(window, cx);
    visual.run_until_parked();
    let now =
        |visual: &mut gpui_kit::VisualTestContext| visual.update(|_, cx| stars.read(cx).stars);
    visual.simulate_keystrokes("tab right");
    assert_eq!(now(&mut visual), 4);
    visual.simulate_keystrokes("end right");
    assert_eq!(now(&mut visual), 5, "never past the most");
    visual.simulate_keystrokes("2");
    assert_eq!(now(&mut visual), 2);
    visual.simulate_keystrokes("home");
    assert_eq!(now(&mut visual), 0);
    visual.simulate_keystrokes("9");
    assert_eq!(
        now(&mut visual),
        0,
        "more stars than it has are no key of its"
    );
    // Keys faster than the app answers go on from what they asked for.
    visual.update(|_, cx| stars.update(cx, |rating, _| rating.follow = false));
    visual.simulate_keystrokes("right right");
    let asked = visual.update(|_, cx| stars.read(cx).asked.clone());
    assert!(asked.ends_with(&[1, 2]), "{asked:?}");
}

/// A picture twice as wide as high to crop, keeping the frames it is given.
struct Cut {
    frames: Rc<RefCell<Vec<gpui_kit::Bounds<f32>>>>,
    frame: gpui_kit::Bounds<f32>,
}

impl Render for Cut {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cut = cx.entity().downgrade();
        let picture = std::path::PathBuf::from("missing.png");
        div().w(px(400.)).child(
            super::ImageCrop::new("crop", "Ausschnitt", picture, 2., self.frame).on_change(
                move |frame, _, cx| {
                    cut.update(cx, |cut, cx| {
                        cut.frames.borrow_mut().push(frame);
                        cut.frame = frame;
                        cx.notify();
                    })
                    .ok();
                },
            ),
        )
    }
}

#[gpui_kit::test]
fn a_crops_frame_grows_by_its_corner_moves_by_its_middle_and_by_the_keys(cx: &mut TestAppContext) {
    let frames = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&frames);
    let start = gpui_kit::Bounds {
        origin: point(0.25, 0.25),
        size: gpui_kit::size(0.5, 0.5),
    };
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Cut {
                    frames: kept,
                    frame: start,
                })
            })
        })
        .opened(cx)
        .0;
    let mut visual = gpui_kit::VisualTestContext::from_window(window, cx);
    visual.run_until_parked();
    let near = |frame: gpui_kit::Bounds<f32>, x: f32, y: f32, width: f32, height: f32| {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        close(frame.origin.x, x)
            && close(frame.origin.y, y)
            && close(frame.size.width, width)
            && close(frame.size.height, height)
    };
    let last = |frames: &Rc<RefCell<Vec<gpui_kit::Bounds<f32>>>>| {
        *frames.borrow().last().expect("a frame was told")
    };
    // The picture stands 14 px in from the crop's edge — room for half a handle —, 372 × 186: a place on it is told
    // as shares of it. The frame stands from a quarter to three quarters either way.
    let (inset, width, height) = (14., 372., 186.);
    let on = |x: f32, y: f32| point(px(inset + width * x), px(inset + height * y));
    let drag = |visual: &mut gpui_kit::VisualTestContext, from: (f32, f32), to: (f32, f32)| {
        let (from, to) = (on(from.0, from.1), on(to.0, to.1));
        visual.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        visual.simulate_mouse_move(
            from + point(px(5.), px(0.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        visual.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        visual.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        visual.run_until_parked();
    };
    // Its lower right corner is taken.
    drag(&mut visual, (0.75, 0.75), (0.85, 0.85));
    assert!(
        near(last(&frames), 0.25, 0.25, 0.6, 0.6),
        "{:?}",
        last(&frames)
    );
    // Its middle moves it; the picture's border stops it.
    drag(&mut visual, (0.5, 0.5), (1.1, 0.5));
    assert!(
        near(last(&frames), 0.4, 0.25, 0.6, 0.6),
        "{:?}",
        last(&frames)
    );
    // The press gave it the focus: the arrows move it, with ⌥ it shrinks.
    visual.simulate_keystrokes("left alt-up");
    assert!(
        near(last(&frames), 0.39, 0.25, 0.6, 0.59),
        "{:?}",
        last(&frames)
    );
}

/// A diff of four lines, one change, keeping what it was told.
struct Changes {
    rows: std::sync::Arc<[super::DiffRow]>,
    current: Option<usize>,
    told: Rc<RefCell<Vec<String>>>,
}

impl Render for Changes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use super::{DiffView, HunkAction};
        let moved = cx.entity().downgrade();
        let (opened, acted, numbered) = (self.told.clone(), self.told.clone(), self.told.clone());
        div().size_full().child(
            DiffView::new("diff", "Änderungen", self.rows.clone())
                .current(self.current)
                .hunk_actions([HunkAction::Discard])
                .on_current(move |row, _, cx| {
                    moved
                        .update(cx, |changes, cx| {
                            changes.told.borrow_mut().push(format!("current {row}"));
                            changes.current = Some(row);
                            cx.notify();
                        })
                        .ok();
                })
                .on_open(move |side, line, _, _| {
                    opened.borrow_mut().push(format!("open {side:?} {line}"))
                })
                .on_hunk(move |hunk, action, _, _| {
                    acted.borrow_mut().push(format!("{action:?} {hunk}"))
                })
                .on_number(move |side, line, _, _| {
                    numbered
                        .borrow_mut()
                        .push(format!("number {side:?} {line}"))
                }),
        )
    }
}

#[gpui_kit::test]
fn a_diff_steps_by_its_keys_tells_its_clicks_and_copies_what_is_chosen(cx: &mut TestAppContext) {
    use super::{Change, DiffLine, DiffRow};
    let rows: std::sync::Arc<[DiffRow]> = std::sync::Arc::new([
        DiffRow::Line(DiffLine::new(Change::Same, Some(1), Some(1), "alpha")),
        DiffRow::Line(
            DiffLine::new(Change::Removed, Some(2), None, "beta")
                .hunk(0)
                .head("@@ −2 +2 @@"),
        ),
        DiffRow::Line(DiffLine::new(Change::Added, None, Some(2), "BETA").hunk(0)),
        DiffRow::Line(DiffLine::new(Change::Same, Some(3), Some(3), "gamma")),
    ]);
    let told = Rc::new(RefCell::new(Vec::new()));
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            let told = told.clone();
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Changes {
                    rows,
                    current: None,
                    told,
                })
            })
        })
        .opened(cx)
        .0;
    let mut visual = gpui_kit::VisualTestContext::from_window(window, cx);
    visual.run_until_parked();
    let last = |told: &Rc<RefCell<Vec<String>>>| told.borrow().last().cloned().unwrap_or_default();

    visual.simulate_keystrokes("tab down down");
    assert_eq!(last(&told), "current 1");
    visual.simulate_keystrokes("down enter");
    assert_eq!(last(&told), "open New 2");
    visual.simulate_keystrokes("alt-up");
    assert_eq!(last(&told), "current 1", "back to the head of its change");
    let discard = if cfg!(target_os = "macos") {
        "cmd-backspace"
    } else {
        "ctrl-shift-backspace"
    };
    visual.simulate_keystrokes(discard);
    assert_eq!(last(&told), "Discard 0");

    // The first line stands at the top: its old number at the left.
    visual.simulate_click(point(px(10.), px(10.)), Modifiers::none());
    assert_eq!(last(&told), "number Old 1");

    // A click chooses nothing: ⌘C leaves the clipboard alone.
    let copy = if cfg!(target_os = "macos") {
        "cmd-c"
    } else {
        "ctrl-c"
    };
    visual.simulate_click(point(px(400.), px(10.)), Modifiers::none());
    visual.simulate_keystrokes(copy);
    let copied = visual.update(|_, cx| cx.read_from_clipboard());
    assert!(copied.is_none(), "a click copies nothing");

    // A drag from past the end of the first line to the end of the last chooses the lines between; ⌘C copies them.
    let (from, to) = (point(px(400.), px(10.)), point(px(400.), px(102.)));
    visual.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    visual.run_until_parked();
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-c"
    } else {
        "ctrl-c"
    });
    let copied = visual.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("beta\nBETA\ngamma"));
}

/// A network of a middle and two nodes, keeping what it was told.
struct Known {
    told: Rc<RefCell<Vec<String>>>,
    chosen: Option<u64>,
}

impl Render for Known {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use super::{NetworkEdge, NetworkNode, NetworkView};
        let moved = cx.entity().downgrade();
        let opened = self.told.clone();
        let nodes = [
            NetworkNode::new(1, "You").middle(),
            NetworkNode::new(2, "Ada").group(1),
            NetworkNode::new(3, "Ben").group(1),
        ];
        let edges = [NetworkEdge::new(1, 2), NetworkEdge::new(1, 3)];
        div().size_full().child(
            NetworkView::new("network", "Known", nodes, edges)
                .chosen(self.chosen)
                .on_choose(move |id, _, cx| {
                    moved
                        .update(cx, |known, cx| {
                            known.told.borrow_mut().push(format!("choose {id:?}"));
                            known.chosen = id;
                            cx.notify();
                        })
                        .ok();
                })
                .on_open(move |id, _, _| opened.borrow_mut().push(format!("open {id}"))),
        )
    }
}

#[gpui_kit::test]
fn a_network_goes_from_its_middle_outward_by_its_keys_and_opens_a_node(cx: &mut TestAppContext) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            let told = told.clone();
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Known { told, chosen: None })
            })
        })
        .opened(cx)
        .0;
    let mut visual = gpui_kit::VisualTestContext::from_window(window, cx);
    visual.run_until_parked();
    let last = |told: &Rc<RefCell<Vec<String>>>| told.borrow().last().cloned().unwrap_or_default();

    visual.simulate_keystrokes("tab right");
    assert_eq!(
        last(&told),
        "choose Some(1)",
        "the first arrow chooses the middle"
    );
    visual.simulate_keystrokes("tab");
    let next = last(&told);
    assert!(
        next == "choose Some(2)" || next == "choose Some(3)",
        "Tab goes outward: {next}"
    );
    visual.simulate_keystrokes("enter");
    assert_eq!(
        last(&told),
        next.replace("choose Some(", "open ").replace(')', "")
    );
    visual.simulate_keystrokes("escape");
    assert_eq!(last(&told), "choose None");
}

/// A graph of three nodes, keeping what it was told.
struct Steps {
    told: Rc<RefCell<Vec<String>>>,
    chosen: Option<u64>,
}

impl Render for Steps {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use super::{GraphEdge, GraphNode, GraphView};
        let moved = cx.entity().downgrade();
        let opened = self.told.clone();
        let nodes = [
            GraphNode::pill(1, "Start"),
            GraphNode::card(2, "Oben"),
            GraphNode::card(3, "Unten"),
        ];
        let edges = [GraphEdge::new(1, 2), GraphEdge::new(1, 3).dashed()];
        div().size_full().child(
            GraphView::new("graph", "Plan", nodes, edges)
                .chosen(self.chosen)
                .on_choose(move |id, _, cx| {
                    moved
                        .update(cx, |steps, cx| {
                            steps.told.borrow_mut().push(format!("choose {id:?}"));
                            steps.chosen = id;
                            cx.notify();
                        })
                        .ok();
                })
                .on_open(move |id, _, _| opened.borrow_mut().push(format!("open {id}"))),
        )
    }
}

#[gpui_kit::test]
fn a_graph_goes_from_node_to_node_by_its_keys_and_opens_one(cx: &mut TestAppContext) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            let told = told.clone();
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Steps { told, chosen: None })
            })
        })
        .opened(cx)
        .0;
    let mut visual = gpui_kit::VisualTestContext::from_window(window, cx);
    visual.run_until_parked();
    let last = |told: &Rc<RefCell<Vec<String>>>| told.borrow().last().cloned().unwrap_or_default();

    visual.simulate_keystrokes("tab right");
    assert_eq!(
        last(&told),
        "choose Some(1)",
        "the first arrow chooses the first node"
    );
    visual.simulate_keystrokes("right");
    assert_eq!(
        last(&told),
        "choose Some(2)",
        "the node beside, nearest in height"
    );
    visual.simulate_keystrokes("down enter");
    assert_eq!(last(&told), "open 3");
    let before = told.borrow().len();
    visual.simulate_keystrokes("shift-left");
    assert_eq!(
        told.borrow().len(),
        before,
        "with ⇧ the arrows move the plane"
    );
    visual.simulate_keystrokes("escape");
    assert_eq!(last(&told), "choose None");
    visual.simulate_keystrokes("tab");
    assert_eq!(
        last(&told),
        "choose Some(1)",
        "Tab goes through the nodes from the first"
    );
    visual.simulate_keystrokes("tab tab");
    assert_eq!(last(&told), "choose Some(3)");
    let before = told.borrow().len();
    visual.simulate_keystrokes("tab");
    assert_eq!(
        told.borrow().len(),
        before,
        "past the last node Tab goes on and chooses nothing"
    );
    visual.simulate_keystrokes("shift-tab");
    assert_eq!(
        last(&told),
        "choose Some(2)",
        "⇧Tab goes back through the nodes"
    );
}

/// A window with a toolbar of four tools, the second disabled, a toggle group and a key after them.
struct Tools {
    log: Rc<RefCell<Vec<&'static str>>>,
    /// Whether the first tool cannot be used now.
    first_off: bool,
}

impl Render for Tools {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tool = |id: &'static str| {
            let log = Rc::clone(&self.log);
            super::Tool::new(id, id).on_run(move |_, _| log.borrow_mut().push(id))
        };
        let (after, toggled) = (Rc::clone(&self.log), Rc::clone(&self.log));
        div()
            .flex()
            .flex_col()
            .child(
                super::Toolbar::new("tools", "Werkzeuge")
                    .tool(tool("a").disabled(self.first_off))
                    .tool(tool("b").disabled(true))
                    .rule()
                    .tool(tool("c"))
                    .tool(tool("d")),
            )
            .child(
                super::ToggleGroup::new(
                    "marks",
                    "Auszeichnung",
                    [super::ToggleItem::word("F"), super::ToggleItem::word("K")],
                )
                .on_toggle(move |_, _, _, _| toggled.borrow_mut().push("toggle")),
            )
            .child(
                super::Key::new("after", "Danach")
                    .on_click(move |_, _, _| after.borrow_mut().push("after")),
            )
    }
}

#[gpui_kit::test]
fn a_toolbar_is_one_stop_its_arrows_pass_what_cannot_be_used_and_tab_comes_back_to_the_tool_reached(
    cx: &mut TestAppContext,
) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&log);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Tools {
                    log: kept,
                    first_off: false,
                })
            })
        })
        .opened(cx)
        .0;
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    press(cx, window, "enter");
    // → passes the disabled tool and the line; End and Home go to the ends.
    cx.simulate_keystrokes(window, "right");
    press(cx, window, "enter");
    cx.simulate_keystrokes(window, "end");
    press(cx, window, "enter");
    cx.simulate_keystrokes(window, "home");
    press(cx, window, "enter");
    assert_eq!(*log.borrow(), vec!["a", "c", "d", "a"]);
    // The toolbar and the toggle group are one stop each: the Tab key goes on to the key after them, and back to
    // the tool reached last.
    cx.simulate_keystrokes(window, "right");
    cx.run_until_parked();
    let tab = |cx: &mut TestAppContext, on: bool| {
        cx.update_window(window, |_, window, cx| {
            if on {
                window.focus_next(cx);
            } else {
                window.focus_prev(cx);
            }
        })
        .unwrap();
        cx.run_until_parked();
    };
    tab(cx, true);
    tab(cx, true);
    press(cx, window, "enter");
    tab(cx, false);
    tab(cx, false);
    press(cx, window, "enter");
    assert_eq!(log.borrow()[4..], ["after", "c"]);
}

#[gpui_kit::test]
fn a_tool_disabled_while_it_has_the_focus_keeps_it_and_the_arrows_go_on_from_there(
    cx: &mut TestAppContext,
) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&log);
    let tools = Rc::new(RefCell::new(None));
    let made_tools = Rc::clone(&tools);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                let made = cx.new(|_| Tools {
                    log: kept,
                    first_off: false,
                });
                *made_tools.borrow_mut() = Some(made.clone());
                made
            })
        })
        .opened(cx)
        .0;
    let tools = tools.take().expect("the window's view is made");
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    // The first tool, which has the focus, is pressed and cannot be used any more — as Undo with nothing to undo.
    cx.update(|cx| {
        tools.update(cx, |tools, cx| {
            tools.first_off = true;
            cx.notify();
        })
    });
    cx.run_until_parked();
    cx.simulate_keystrokes(window, "right");
    press(cx, window, "enter");
    assert_eq!(*log.borrow(), vec!["c"]);
}

/// A palette of three tools, one chosen, its tools' names beside their signs.
struct Palette {
    log: Rc<RefCell<Vec<&'static str>>>,
}

impl Render for Palette {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tool = |id: &'static str| {
            let log = Rc::clone(&self.log);
            super::Tool::new(id, id)
                .icon(gpui_kit::assets::IconName::Plus)
                .chosen(id == "pen")
                .on_run(move |_, _| log.borrow_mut().push(id))
        };
        div().h(px(400.)).child(
            super::Toolbar::new("palette", "Zeichnen")
                .vertical()
                .labels(super::ToolLabels::Beside)
                .tool(tool("select"))
                .tool(tool("pen"))
                .rule()
                .tool(tool("eraser")),
        )
    }
}

#[gpui_kit::test]
fn a_palette_is_reached_at_its_chosen_tool_and_goes_down_with_the_arrows_up_and_down(
    cx: &mut TestAppContext,
) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&log);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Palette { log: kept })
            })
        })
        .opened(cx)
        .0;
    cx.update_window(window, |_, window, cx| window.focus_next(cx))
        .unwrap();
    cx.run_until_parked();
    // The Tab key stops at the chosen tool; ← → are not the palette's.
    cx.simulate_keystrokes(window, "right");
    press(cx, window, "enter");
    cx.simulate_keystrokes(window, "down down");
    press(cx, window, "enter");
    cx.simulate_keystrokes(window, "up up");
    press(cx, window, "enter");
    assert_eq!(*log.borrow(), vec!["pen", "eraser", "select"]);
}
