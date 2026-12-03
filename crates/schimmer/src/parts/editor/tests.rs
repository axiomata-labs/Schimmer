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

use super::{EditorCursor, EditorFrame, EditorRow, EditorScreen, EditorView, Stretch};

/// A window showing one editor, keeping what it told.
struct Shown {
    screen: Entity<EditorScreen>,
    told: Rc<RefCell<Vec<String>>>,
}

impl Render for Shown {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let told = self.told.clone();
        let say = move |what: String| told.borrow_mut().push(what);
        let (key, text, mouse, gutter, scroll, resize, focus) = (
            say.clone(),
            say.clone(),
            say.clone(),
            say.clone(),
            say.clone(),
            say.clone(),
            say,
        );
        div().size_full().child(
            EditorView::new("editor", "main.rs", &self.screen)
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
                .on_gutter(move |row, _, _, _, _| gutter(format!("gutter {row}")))
                .on_scroll(move |delta, precise, _, _| {
                    scroll(format!("scroll {} {precise}", f32::from(delta.y)))
                })
                .on_resize(move |metrics, _, _| resize(format!("{metrics:?}")))
                .on_focus(move |focused, _, _| focus(format!("focus {focused}"))),
        )
    }
}

fn frame() -> EditorFrame {
    let row = |number: usize, text: &str, current: bool| EditorRow {
        stretches: Arc::from([Stretch::new(0, text.to_owned())]),
        gutter: Some(number.to_string().into()),
        current,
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
    let window = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::install(cx);
        let (told, screen) = (told.clone(), screen.clone());
        gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
            cx.new(|_| Shown { screen, told })
        })
        .expect("a test window opens")
        .0
    });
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
