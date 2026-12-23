//! A number field in the region's writing. The region holds for the whole process, so it has a test program of its own.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Subscription,
    TestAppContext, VisualTestContext, Window, WindowOptions, div,
};
use schimmer::formats::{self, Formats};
use schimmer::parts::NumberField;

struct Page {
    state: Entity<InputState>,
    heard: Rc<RefCell<Vec<String>>>,
    _listens: Subscription,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().child(NumberField::new(&self.state, "Gewicht").regional(0.5, Some(0.), Some(3.)))
    }
}

#[gpui_kit::test]
fn a_number_is_typed_and_stepped_as_the_region_writes_it(cx: &mut TestAppContext) {
    let (heard, slot) = (
        Rc::new(RefCell::new(Vec::new())),
        Rc::new(RefCell::new(None)),
    );
    let (hears, made) = (Rc::clone(&heard), Rc::clone(&slot));
    let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        schimmer::theme::install(cx);
        formats::set(Some(Formats::of_locale("de-DE")));
        gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            let state = cx.new(|cx| InputState::new(window, cx));
            *made.borrow_mut() = Some(state.clone());
            cx.new(|cx| Page {
                _listens: cx.subscribe(&state, |page: &mut Page, state, event, cx| {
                    if matches!(event, InputEvent::Change) {
                        let text = state.read(cx).value().to_string();
                        page.heard.borrow_mut().push(text);
                    }
                }),
                state,
                heard: hears,
            })
        })
    });
    let window = cx
        .foreground_executor()
        .block_test(opening)
        .expect("the window opens")
        .0;
    let mut visual = VisualTestContext::from_window(window, cx);
    visual.run_until_parked();
    let state: Entity<InputState> = slot.take().expect("the field's state is made");
    visual.update(|window, cx| state.update(cx, |state, cx| state.focus(window, cx)));
    visual.run_until_parked();
    let says = |visual: &mut VisualTestContext| {
        visual.run_until_parked();
        visual.read(|cx| state.read(cx).value().to_string())
    };

    visual.simulate_input("1,x5");
    assert_eq!(
        says(&mut visual),
        "1,5",
        "the comma stays, a letter does not"
    );
    assert_eq!(formats::current().parse_number("1,5"), Some(1.5));
    visual.simulate_keystrokes("up");
    assert_eq!(says(&mut visual), "2,0");
    visual.simulate_keystrokes("up up up");
    assert_eq!(says(&mut visual), "3,0", "no further than the most");
    assert_eq!(
        heard.borrow().last().map(String::as_str),
        Some("3,0"),
        "the app hears a step"
    );
    visual.simulate_keystrokes("down");
    assert_eq!(says(&mut visual), "2,5");

    // A fraction just begun counts as what stands before it; what is no number is left as it was typed.
    visual.simulate_keystrokes("secondary-a");
    visual.simulate_input("2,");
    visual.simulate_keystrokes("up");
    assert_eq!(says(&mut visual), "2,5");
    visual.simulate_keystrokes("secondary-a");
    visual.simulate_input("1.5");
    visual.simulate_keystrokes("up");
    assert_eq!(says(&mut visual), "1.5", "a group mark in the wrong place");
}
