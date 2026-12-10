//! An editor through GPUI's test windows: it tells its size and its focus, offers the keys to the app and types
//! what it leaves, tells the mouse over the text and a drag past it, a click in the gutter and the wheel, and says
//! where a cell lies.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, MouseButton, ParentElement as _,
    Render, ScrollDelta, ScrollEvent, Styled as _, TestAppContext, VisualTestContext, Window,
    WindowOptions, div, point, px,
};

use super::{
    CodeCard, EditorCursor, EditorFrame, EditorRow, EditorScreen, EditorView, FoldMark, InkRun,
    Minimap, Problem, Severity, Stretch, Suggestion, SuggestionList,
};
use crate::parts::Token;
use crate::testing::Opened as _;

/// A window showing one editor, keeping what it told.
struct Shown {
    screen: Entity<EditorScreen>,
    told: Rc<RefCell<Vec<String>>>,
    compose: bool,
}

impl Render for Shown {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let told = self.told.clone();
        let say = move |what: String| told.borrow_mut().push(what);
        let (key, text, mouse, gutter, scroll) = (
            say.clone(),
            say.clone(),
            say.clone(),
            say.clone(),
            say.clone(),
        );
        let (resize, focus, pill, sticky, minimap) =
            (say.clone(), say.clone(), say.clone(), say.clone(), say);
        div().size_full().child(
            EditorView::new("editor", "main.rs", &self.screen)
                .compose(self.compose)
                .on_key(move |keystroke, _, _| {
                    key(format!("key {}", keystroke.key));
                    // The core takes what types nothing.
                    keystroke.key_char.is_none() || keystroke.modifiers.control
                })
                .on_text(move |said, _, _| text(format!("{said:?}")))
                .on_mouse(move |said, _, _| {
                    mouse(format!(
                        "{:?} {} {}",
                        said.kind,
                        said.row,
                        said.cell.floor()
                    ))
                })
                .on_gutter(move |row, hit, _, _, _, _| gutter(format!("gutter {row} {hit:?}")))
                .on_scroll(move |delta, precise, _, _| {
                    scroll(format!("scroll {} {precise}", f32::from(delta.y)))
                })
                .on_resize(move |metrics, _, _| resize(format!("{metrics:?}")))
                .on_focus(move |focused, _, _| focus(format!("focus {focused}")))
                .on_fold_pill(move |row, _, _| pill(format!("pill {row}")))
                .on_sticky(move |index, _, _| sticky(format!("sticky {index}")))
                .on_minimap(move |said, _, _| minimap(format!("minimap {:?}", said.kind))),
        )
    }
}

fn frame() -> EditorFrame {
    let row = |number: usize, text: &str, current: bool| EditorRow {
        stretches: Arc::from([Stretch::new(0, text.to_owned())]),
        gutter: Some(number.to_string().into()),
        current,
        ..EditorRow::default()
    };
    EditorFrame {
        first_row: 10,
        total_rows: 200,
        rows: Arc::from([
            row(11, "fn main() {", false),
            row(12, "    go();", true),
            row(13, "}", false),
        ]),
        gutter_cells: 3,
        cursors: Arc::from([EditorCursor {
            row: 11,
            cell: 4,
            ..EditorCursor::default()
        }]),
        status: "Zeile 12, Spalte 5".into(),
        ..EditorFrame::default()
    }
}

#[gpui_kit::test]
fn an_editor_tells_what_it_hears_and_where_its_cells_are(cx: &mut TestAppContext) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let screen = cx.new(EditorScreen::new);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            let (told, screen) = (told.clone(), screen.clone());
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Shown {
                    screen,
                    told,
                    compose: true,
                })
            })
        })
        .opened(cx)
        .0;
    let mut visual = VisualTestContext::from_window(window, cx);
    visual.update(|_, cx| screen.update(cx, |screen, cx| screen.show(frame(), cx)));
    visual.run_until_parked();
    let has = |what: &str| told.borrow().iter().any(|said| said.contains(what));
    assert!(
        has("EditorMetrics"),
        "the size is told once laid out: {:?}",
        told.borrow()
    );

    let focus = visual.update(|_, cx| screen.read(cx).focus.clone());
    visual.update(|window, cx| {
        window.activate_window();
        window.focus(&focus, cx);
    });
    visual.run_until_parked();
    assert!(has("focus true"));

    told.borrow_mut().clear();
    visual.simulate_keystrokes("enter ctrl-a");
    visual.simulate_input("aé");
    visual.run_until_parked();
    assert!(has("key enter") && has("key a"), "{:?}", told.borrow());
    assert!(
        has("text: \"a\"") && has("text: \"é\""),
        "text not taken goes on as text: {:?}",
        told.borrow()
    );

    let geometry = visual
        .update(|_, cx| screen.read(cx).geometry)
        .expect("laid out");
    let bounds = visual
        .update(|_, cx| screen.read(cx).cell_bounds(11, 4))
        .expect("the cursor's cell is in view");
    assert!(bounds.left() > geometry.text_left);
    assert!(
        visual
            .update(|_, cx| screen.read(cx).cell_bounds(400, 0))
            .is_none()
    );

    told.borrow_mut().clear();
    let middle = bounds.center();
    visual.simulate_mouse_down(middle, MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(
        point(middle.x, px(-40.)),
        Some(MouseButton::Left),
        Modifiers::none(),
    );
    visual.simulate_mouse_up(
        point(px(-40.), px(-40.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.run_until_parked();
    let said = told.borrow().join(" | ");
    assert!(said.contains("Down 11 4"), "{said}");
    assert!(said.contains("Drag"), "a drag past the top goes on: {said}");
    assert!(
        said.contains("Up"),
        "and its button comes up outside: {said}"
    );

    told.borrow_mut().clear();
    let gutter = point(geometry.inner.left() + px(2.), middle.y);
    visual.simulate_click(gutter, Modifiers::none());
    visual.simulate_event(ScrollEvent {
        position: middle,
        delta: ScrollDelta::Lines(point(0., -2.)),
        ..Default::default()
    });
    visual.run_until_parked();
    assert!(has("gutter 11"), "{:?}", told.borrow());
    assert!(has("scroll") && has("false"), "{:?}", told.borrow());

    visual.deactivate_window();
    visual.run_until_parked();
    assert!(
        has("focus false"),
        "a window gone to the back takes the focus"
    );
}

/// A window with an editor showing `frame`, and what it told.
fn opened(
    cx: &mut TestAppContext,
    frame: EditorFrame,
) -> (
    VisualTestContext,
    Entity<EditorScreen>,
    Rc<RefCell<Vec<String>>>,
) {
    opened_composing(cx, frame, true)
}

/// A window with an editor showing `frame`, composing or not, and what it told.
fn opened_composing(
    cx: &mut TestAppContext,
    frame: EditorFrame,
    compose: bool,
) -> (
    VisualTestContext,
    Entity<EditorScreen>,
    Rc<RefCell<Vec<String>>>,
) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let screen = cx.new(EditorScreen::new);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            let (told, screen) = (told.clone(), screen.clone());
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Shown {
                    screen,
                    told,
                    compose,
                })
            })
        })
        .opened(cx)
        .0;
    let mut visual = VisualTestContext::from_window(window, cx);
    visual.update(|_, cx| screen.update(cx, |screen, cx| screen.show(frame, cx)));
    visual.run_until_parked();
    (visual, screen, told)
}

#[gpui_kit::test]
fn folds_pinned_heads_and_the_minimap_tell_their_clicks(cx: &mut TestAppContext) {
    let mut frame = frame();
    let mut rows: Vec<EditorRow> = frame.rows.to_vec();
    rows[1].fold = Some(FoldMark::Closed);
    rows[2].folded = Some(4);
    frame.rows = rows.into();
    frame.folding = true;
    frame.sticky = Arc::from([EditorRow {
        stretches: Arc::from([Stretch::new(0, "impl Editor {")]),
        gutter: Some("3".into()),
        ..EditorRow::default()
    }]);
    frame.minimap = Some(Minimap {
        rows: Arc::from([Arc::from([InkRun {
            from: 0,
            to: 8,
            token: Token::Keyword,
        }])]),
        row_px: px(2.),
        cell_px: px(1.),
        slider_height: px(40.),
        ..Minimap::default()
    });
    let (mut visual, screen, told) = opened(cx, frame);
    let has = |what: &str| told.borrow().iter().any(|said| said.contains(what));
    let geometry = visual
        .update(|_, cx| screen.read(cx).geometry)
        .expect("laid out");
    let (folds, minimap) = (
        geometry.folds.expect("a column of folds"),
        geometry.minimap.expect("a minimap"),
    );
    assert!(geometry.text_right <= minimap.left());
    assert!(has("minimap_height"), "{:?}", told.borrow());

    let row_11 = visual
        .update(|_, cx| screen.read(cx).cell_bounds(11, 0))
        .expect("in view");
    visual.simulate_click(
        point(folds.center().x, row_11.center().y),
        Modifiers::none(),
    );
    let pill = visual.update(|_, cx| {
        let screen = screen.read(cx);
        let row = &screen.frame.rows[2];
        geometry.pill(&screen.frame, 12, row)
    });
    visual.simulate_click(pill.expect("a pill").center(), Modifiers::none());
    visual.simulate_click(
        point(geometry.text_left + px(20.), geometry.inner.top() + px(2.)),
        Modifiers::none(),
    );
    visual.simulate_mouse_down(minimap.center(), MouseButton::Left, Modifiers::none());
    visual.simulate_mouse_move(
        point(px(-30.), px(-30.)),
        Some(MouseButton::Left),
        Modifiers::none(),
    );
    visual.simulate_mouse_up(
        point(px(-30.), px(-30.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    visual.run_until_parked();
    let said = told.borrow().join(" | ");
    assert!(said.contains("gutter 11 Fold"), "{said}");
    assert!(said.contains("pill 12"), "{said}");
    assert!(said.contains("sticky 0"), "{said}");
    for kind in ["Down", "Drag", "Up"] {
        assert!(said.contains(&format!("minimap {kind}")), "{kind}: {said}");
    }
    assert!(
        !said.contains("Down 1"),
        "no press reached the text: {said}"
    );
}

#[gpui_kit::test]
fn the_pointer_leaving_the_text_is_told_once(cx: &mut TestAppContext) {
    let (mut visual, screen, told) = opened(cx, frame());
    let geometry = visual
        .update(|_, cx| screen.read(cx).geometry)
        .expect("laid out");
    let on_text = visual
        .update(|_, cx| screen.read(cx).cell_bounds(11, 2))
        .expect("in view")
        .center();
    visual.simulate_mouse_move(on_text, None, Modifiers::none());
    let gutter = point(geometry.inner.left() + px(2.), on_text.y);
    visual.simulate_mouse_move(gutter, None, Modifiers::none());
    visual.simulate_mouse_move(point(gutter.x, gutter.y + px(1.)), None, Modifiers::none());
    visual.run_until_parked();
    let said = told.borrow().join(" | ");
    assert!(said.contains("Move 11 2"), "{said}");
    assert_eq!(said.matches("Exit 11 2").count(), 1, "{said}");
}

/// A window with an editor and a list of suggestions over its text, keeping what was picked.
struct Listed {
    screen: Entity<EditorScreen>,
    picked: Rc<RefCell<Vec<usize>>>,
}

impl Render for Listed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let picked = self.picked.clone();
        let items = [
            Suggestion::new("get"),
            Suggestion::new("get_mut"),
            Suggestion::new("entry").disabled("not here"),
        ];
        let list = SuggestionList::new("list", "Vorschläge", items)
            .lit(Some(0))
            .on_pick(move |index, _, _| picked.borrow_mut().push(index));
        div()
            .size_full()
            .child(EditorView::new("editor", "main.rs", &self.screen).overlay(11, 0, list))
    }
}

#[gpui_kit::test]
fn a_click_on_a_suggestion_is_told_and_the_editor_keeps_the_focus(cx: &mut TestAppContext) {
    let picked = Rc::new(RefCell::new(Vec::new()));
    let screen = cx.new(EditorScreen::new);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            let (picked, screen) = (picked.clone(), screen.clone());
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Listed { screen, picked })
            })
        })
        .opened(cx)
        .0;
    let mut visual = VisualTestContext::from_window(window, cx);
    visual.update(|_, cx| screen.update(cx, |screen, cx| screen.show(frame(), cx)));
    visual.run_until_parked();
    let focus = visual.update(|_, cx| screen.read(cx).focus.clone());
    visual.update(|window, cx| {
        window.activate_window();
        window.focus(&focus, cx);
    });
    visual.run_until_parked();
    let below = visual
        .update(|_, cx| screen.read(cx).cell_bounds(11, 0))
        .expect("in view");
    // The second item, and the disabled third: an item is 24 px high, the list 5 px inside its sheet.
    let second = point(below.left() + px(40.), below.bottom() + px(6. + 24. * 1.5));
    let third = point(second.x, second.y + px(24.));
    visual.simulate_click(second, Modifiers::none());
    visual.simulate_click(third, Modifiers::none());
    visual.run_until_parked();
    assert_eq!(*picked.borrow(), [1], "the disabled item is not told");
    assert!(
        visual.update(|window, _| focus.is_focused(window)),
        "the editor keeps the focus"
    );
}

#[gpui_kit::test]
fn a_dead_key_is_told_at_once_while_composing_is_off_and_the_command_row_is_kept(
    cx: &mut TestAppContext,
) {
    let mut kept = frame();
    kept.command_row = true;
    kept.command_line = Some(super::CommandLine {
        prompt: ":".into(),
        text: "w".into(),
        cursor: 1,
        waiting_register: false,
    });
    let (mut visual, screen, told) = opened_composing(cx, kept, false);
    let geometry = visual
        .update(|_, cx| screen.read(cx).geometry)
        .expect("laid out");
    let row = geometry.command.expect("a bottom row");
    assert!(
        row.top() >= geometry.inner.bottom(),
        "the rows end above it"
    );
    let shown = told
        .borrow()
        .iter()
        .rev()
        .find(|said| said.contains("EditorMetrics"))
        .cloned();
    let without = frame();
    visual.update(|_, cx| screen.update(cx, |screen, cx| screen.show(without, cx)));
    visual.run_until_parked();
    let unkept = told
        .borrow()
        .iter()
        .rev()
        .find(|said| said.contains("EditorMetrics"))
        .cloned();
    assert_ne!(shown, unkept, "a row fewer while the bottom row is kept");

    let focus = visual.update(|_, cx| screen.read(cx).focus.clone());
    visual.update(|window, cx| {
        window.activate_window();
        window.focus(&focus, cx);
    });
    told.borrow_mut().clear();
    visual.update(|window, cx| {
        screen.update(cx, |screen, cx| {
            gpui_kit::EntityInputHandler::replace_and_mark_text_in_range(
                screen, None, "^", None, window, cx,
            );
            screen.after_dead = Some("e".into());
            gpui_kit::EntityInputHandler::replace_text_in_range(screen, None, "ê", window, cx);
        })
    });
    visual.run_until_parked();
    let said = told.borrow().join(" | ");
    assert!(said.contains("text: \"^\""), "{said}");
    assert!(
        said.contains("text: \"e\""),
        "the next key as its own character: {said}"
    );
    assert!(visual.update(|_, cx| screen.read(cx).marked.is_none()));
}

/// An editor with a card at its top left whose foot holds an action.
struct Carded {
    screen: Entity<EditorScreen>,
    acted: Rc<RefCell<usize>>,
}

impl Render for Carded {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let acted = self.acted.clone();
        let card = CodeCard::new("card", "Dokumentation")
            .problems([Problem::new(Severity::Error, "mismatched types").source("rustc E0308")])
            .action("Fix", None, move |_, _| *acted.borrow_mut() += 1);
        div()
            .size_full()
            .relative()
            .child(EditorView::new("editor", "main.rs", &self.screen))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w(px(CARD_WIDTH))
                    .child(card),
            )
    }
}

/// The width of the card in [`Carded`], px.
const CARD_WIDTH: f32 = 300.;

#[gpui_kit::test]
fn a_click_on_a_cards_action_is_told_and_the_editor_keeps_the_focus(cx: &mut TestAppContext) {
    let acted = Rc::new(RefCell::new(0));
    let screen = cx.new(EditorScreen::new);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            let (acted, screen) = (acted.clone(), screen.clone());
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Carded { screen, acted })
            })
        })
        .opened(cx)
        .0;
    let mut visual = VisualTestContext::from_window(window, cx);
    visual.update(|_, cx| screen.update(cx, |screen, cx| screen.show(frame(), cx)));
    visual.run_until_parked();
    let focus = visual.update(|_, cx| screen.read(cx).focus.clone());
    visual.update(|window, cx| {
        window.activate_window();
        window.focus(&focus, cx);
    });
    visual.run_until_parked();
    // The action stands at the foot's right end, under the card's sections: the column there is clicked from the top,
    // down the card, until it answers — every click above it falls on the card and is the card's.
    let hit = (1..400)
        .map(|y| point(px(CARD_WIDTH - 20.), px(y as f32)))
        .find(|at| {
            visual.simulate_click(*at, Modifiers::none());
            visual.run_until_parked();
            *acted.borrow() > 0
        });
    assert!(hit.is_some(), "the action is told");
    assert_eq!(*acted.borrow(), 1);
    assert!(
        visual.update(|window, _| focus.is_focused(window)),
        "the editor keeps the focus"
    );
}
