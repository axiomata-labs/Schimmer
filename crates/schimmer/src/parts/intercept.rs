//! Keys a part must answer before anything bound to them: GPUI runs an element's bound actions before its key
//! listeners, so gpui-kit's input would take Enter and Esc — and send them on to a dialog or a form around it — before
//! a part could. A keystroke interceptor runs before all of that; a part that answers a key stops it there.
//!
//! The interceptor lives as long as the part is drawn (it is kept in the part's keyed state); each frame hands it the
//! part's answer anew, so the answer always reads the part as it stands.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::*;

/// What a part answers to a key: whether it took it.
type Answer = Rc<dyn Fn(&Keystroke, &mut Window, &mut App) -> bool>;

/// A part's interceptor and the answer it asks.
struct Interceptor {
    answer: Rc<RefCell<Option<Answer>>>,
    _subscription: Subscription,
}

/// Lets the part `id` answer keys before anything else does: `answer` is asked for every key pressed in any window
/// while the part is drawn, and a key it took goes no further. It must check itself that its part has the focus.
pub(super) fn intercept_keys(
    id: impl Into<ElementId>,
    window: &mut Window,
    cx: &mut App,
    answer: impl Fn(&Keystroke, &mut Window, &mut App) -> bool + 'static,
) {
    let interceptor = window.use_keyed_state(id, cx, |_, cx| {
        let answer: Rc<RefCell<Option<Answer>>> = Rc::new(RefCell::new(None));
        let asked = Rc::clone(&answer);
        let subscription = cx.intercept_keystrokes(move |event, window, cx| {
            let answer = asked.borrow().clone();
            if let Some(answer) = answer
                && answer(&event.keystroke, window, cx)
            {
                window.prevent_default();
                cx.stop_propagation();
            }
        });
        Interceptor {
            answer,
            _subscription: subscription,
        }
    });
    *interceptor.read(cx).answer.borrow_mut() = Some(Rc::new(answer));
}
