//! A terminal through GPUI's test windows: it tells its size and its focus, gives the program the keys the window
//! binds (Enter, Tab, Esc, ⌃C) and the text typed, keeps the app's keys, copies what is chosen and pastes, scrolls
//! back into the history and asks for it, and opens a link or a path ⌘-clicked.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, IntoElement, Modifiers, MouseButton,
    ParentElement as _, Render, ScrollDelta, ScrollEvent, Styled as _, TestAppContext,
    VisualTestContext, Window, WindowOptions, div, point, px,
};

use super::{HistoryAsk, TermCell, TermUpdate, TerminalScreen, TerminalView};
use crate::testing::Opened as _;

/// A window showing one terminal, keeping what it told.
struct Shown {
    screen: Entity<TerminalScreen>,
    told: Rc<RefCell<Vec<String>>>,
}

impl Render for Shown {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (told, asked) = (self.told.clone(), self.told.clone());
        div().size_full().child(
            TerminalView::new("terminal", "Terminal", &self.screen)
                .on_input(move |input, _, _| told.borrow_mut().push(format!("{input:?}")))
                .on_history(move |ask: HistoryAsk, _, _| {
                    asked.borrow_mut().push(format!("ask {:?}", ask.lines))
                }),
        )
    }
}

fn row(text: &str) -> Vec<TermCell> {
    text.chars().map(TermCell::new).collect()
}

#[gpui_kit::test]
fn a_terminal_tells_its_size_focus_keys_and_text_and_keeps_the_apps_keys(cx: &mut TestAppContext) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let screen = cx.new(TerminalScreen::new);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            let (told, screen) = (told.clone(), screen.clone());
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Shown { screen, told })
            })
        })
        .opened(cx)
        .0;
    let mut visual = VisualTestContext::from_window(window, cx);
    visual.update(|_, cx| {
        screen.update(cx, |screen, cx| {
            let link = TermCell::new('x').link(1);
            let mut linked = row("see ");
            linked.push(link);
            screen.apply(
                TermUpdate {
                    whole: true,
                    rows: vec![Some(row("hello world")), Some(linked)],
                    scrollback: 50,
                    new_links: vec!["https://example.org".into()],
                    ..TermUpdate::default()
                },
                cx,
            );
        });
    });
    visual.run_until_parked();
    let has = |told: &Rc<RefCell<Vec<String>>>, what: &str| {
        told.borrow().iter().any(|said| said.contains(what))
    };
    assert!(
        has(&told, "Resize"),
        "the size is told once laid out: {:?}",
        told.borrow()
    );

    let focus = visual.update(|_, cx| screen.read(cx).focus.clone());
    visual.update(|window, cx| {
        window.activate_window();
        window.focus(&focus, cx);
    });
    visual.run_until_parked();
    assert!(has(&told, "Focus(true)"));

    told.borrow_mut().clear();
    visual.simulate_keystrokes("enter tab escape ctrl-c up");
    let keys: Vec<String> = told.borrow().clone();
    for key in ["\"enter\"", "\"tab\"", "\"escape\"", "\"c\"", "\"up\""] {
        assert!(
            keys.iter().any(|said| said.contains(key)),
            "{key} reaches the program: {keys:?}"
        );
    }
    assert!(
        focus_still(&mut visual, &focus),
        "Tab stays in the terminal"
    );

    told.borrow_mut().clear();
    visual.simulate_input("aé");
    assert_eq!(
        *told.borrow(),
        vec!["Text(\"a\")".to_owned(), "Text(\"é\")".to_owned()]
    );

    told.borrow_mut().clear();
    visual.simulate_keystrokes("cmd-t");
    assert!(told.borrow().is_empty(), "a key with ⌘ is the app's");

    visual
        .update(|_, cx| screen.update(cx, |screen, cx| screen.choose(Some(((0, 0), (0, 4))), cx)));
    let (copy, paste) = if cfg!(target_os = "macos") {
        ("cmd-c", "cmd-v")
    } else {
        ("ctrl-shift-c", "ctrl-shift-v")
    };
    visual.simulate_keystrokes(copy);
    let copied = visual.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("hello"));
    visual.simulate_keystrokes(paste);
    assert!(has(&told, "Paste(\"hello\")"), "{:?}", told.borrow());

    visual.deactivate_window();
    visual.run_until_parked();
    assert!(
        has(&told, "Focus(false)"),
        "a window gone to the back takes the focus from the program"
    );
}

/// Whether `focus` still has the focus.
fn focus_still(visual: &mut VisualTestContext, focus: &FocusHandle) -> bool {
    visual.update(|window, _| focus.is_focused(window))
}

#[gpui_kit::test]
fn the_wheel_scrolls_into_the_history_and_a_link_opens_by_its_click(cx: &mut TestAppContext) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let screen = cx.new(TerminalScreen::new);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            let (told, screen) = (told.clone(), screen.clone());
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Shown { screen, told })
            })
        })
        .opened(cx)
        .0;
    let mut visual = VisualTestContext::from_window(window, cx);
    visual.update(|_, cx| {
        screen.update(cx, |screen, cx| {
            let mut linked = row("see ");
            linked.push(TermCell::new('x').link(1));
            screen.apply(
                TermUpdate {
                    whole: true,
                    rows: vec![Some(linked), Some(row("two"))],
                    scrollback: 50,
                    new_links: vec!["https://example.org".into()],
                    ..TermUpdate::default()
                },
                cx,
            );
        });
    });
    visual.run_until_parked();
    let geometry = visual
        .update(|_, cx| screen.read(cx).geometry)
        .expect("laid out");
    let at = |row: f32, col: f32| {
        point(
            geometry.origin.x + geometry.cell.width * (col + 0.5),
            geometry.origin.y + geometry.cell.height * (row + 0.5),
        )
    };

    visual.simulate_event(ScrollEvent {
        position: at(0., 0.),
        delta: ScrollDelta::Lines(point(0., 2.)),
        ..Default::default()
    });
    assert_eq!(visual.update(|_, cx| screen.read(cx).scrolled), 2);
    assert!(
        told.borrow().iter().any(|said| said == "ask 1..3"),
        "{:?}",
        told.borrow()
    );

    visual.simulate_event(ScrollEvent {
        position: at(0., 0.),
        delta: ScrollDelta::Lines(point(0., -2.)),
        ..Default::default()
    });
    told.borrow_mut().clear();
    let secondary = visual.update(|_, cx| Modifiers::secondary_key(cx));
    visual.simulate_click(at(0., 4.), secondary);
    assert!(
        told.borrow()
            .iter()
            .any(|said| said.contains("OpenLink(\"https://example.org\")")),
        "{:?}",
        told.borrow()
    );

    // A program that reads clicks hears the release of its press even when the button comes up outside.
    visual.update(|_, cx| {
        screen.update(cx, |screen, cx| {
            screen.apply(
                TermUpdate {
                    rows: vec![],
                    scrollback: 50,
                    mouse: super::MouseMode::Clicks,
                    ..TermUpdate::default()
                },
                cx,
            );
        });
    });
    told.borrow_mut().clear();
    visual.simulate_mouse_down(at(1., 1.), MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_up(
        point(px(-40.), px(-40.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.run_until_parked();
    let said = told.borrow().join(" ");
    assert!(said.contains("Press") && said.contains("Release"), "{said}");
}

#[gpui_kit::test]
fn a_path_in_plain_text_opens_by_its_click_and_shows_while_cmd_is_held(cx: &mut TestAppContext) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let screen = cx.new(TerminalScreen::new);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            let (told, screen) = (told.clone(), screen.clone());
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Shown { screen, told })
            })
        })
        .opened(cx)
        .0;
    let mut visual = VisualTestContext::from_window(window, cx);
    visual.update(|_, cx| {
        screen.update(cx, |screen, cx| {
            // A path the program marked as a link opens as its link.
            let mut linked = row("see ");
            linked.extend(row("b.rs").into_iter().map(|cell| cell.link(1)));
            linked.push(TermCell::new(' '));
            // A name as macOS may write it: `o` and a combining diaeresis.
            let mut decomposed = row("doc/Gr");
            decomposed.push(TermCell {
                combining: Some('\u{308}'),
                ..TermCell::new('o')
            });
            decomposed.extend(row("ße.md "));
            screen.apply(
                TermUpdate {
                    whole: true,
                    rows: vec![
                        Some(row("  --> src/a.rs:12:5 ")),
                        Some(linked),
                        Some(decomposed),
                    ],
                    new_links: vec!["https://example.org".into()],
                    ..TermUpdate::default()
                },
                cx,
            );
        });
    });
    visual.run_until_parked();
    let focus = visual.update(|_, cx| screen.read(cx).focus.clone());
    visual.update(|window, cx| {
        window.activate_window();
        window.focus(&focus, cx);
    });
    visual.run_until_parked();
    let geometry = visual
        .update(|_, cx| screen.read(cx).geometry)
        .expect("laid out");
    let at = |row: f32, col: f32| {
        point(
            geometry.origin.x + geometry.cell.width * (col + 0.5),
            geometry.origin.y + geometry.cell.height * (row + 0.5),
        )
    };
    let secondary = visual.update(|_, cx| Modifiers::secondary_key(cx));
    let marked = |visual: &mut VisualTestContext| {
        visual.update(|_, cx| {
            let screen = screen.read(cx);
            (
                screen.pointed.map(|(first, last)| (first.col, last.col)),
                screen.pointing,
            )
        })
    };

    visual.simulate_mouse_move(at(0., 8.), None, Modifiers::none());
    assert_eq!(
        marked(&mut visual),
        (None, false),
        "nothing shows without ⌘"
    );
    visual.simulate_modifiers_change(secondary);
    assert_eq!(
        marked(&mut visual),
        (Some((6, 18)), true),
        "⌘ marks the path and its place"
    );
    visual.simulate_mouse_move(at(0., 2.), None, secondary);
    assert_eq!(marked(&mut visual), (None, false), "the arrow is no path");
    visual.simulate_mouse_move(at(1., 5.), None, secondary);
    assert_eq!(
        marked(&mut visual),
        (None, true),
        "a marked link opens and shows as itself"
    );
    visual.simulate_modifiers_change(Modifiers::none());
    assert_eq!(marked(&mut visual), (None, false), "⌘ let go");

    told.borrow_mut().clear();
    visual.simulate_click(at(0., 8.), secondary);
    visual.simulate_click(at(1., 5.), secondary);
    visual.simulate_click(at(0., 10.), Modifiers::none());
    visual.simulate_click(at(2., 1.), secondary);
    let opened: Vec<String> = told
        .borrow()
        .iter()
        .filter(|said| said.starts_with("Open"))
        .cloned()
        .collect();
    assert_eq!(
        opened,
        vec![
            "OpenPath { path: \"src/a.rs\", line: Some(12), column: Some(5) }".to_owned(),
            "OpenLink(\"https://example.org\")".to_owned(),
            "OpenPath { path: \"doc/Gro\\u{308}ße.md\", line: None, column: None }".to_owned(),
        ],
        "a click without ⌘ opens nothing; a path is told with its marks"
    );

    // A program that reads the mouse hears Ctrl, so a Ctrl-click is its own; ⌘ it never hears.
    visual.update(|_, cx| {
        screen.update(cx, |screen, cx| {
            screen.apply(
                TermUpdate {
                    mouse: super::MouseMode::Clicks,
                    links_from: 1,
                    ..TermUpdate::default()
                },
                cx,
            );
            assert!(!screen.plain_opens(Modifiers::control()));
            assert!(screen.plain_opens(Modifiers::command()));
            assert!(
                screen.target_under(1, 5, false).is_some(),
                "a link the program marked still opens"
            );
        });
    });
}
