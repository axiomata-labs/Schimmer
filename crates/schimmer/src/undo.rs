//! The app's steps back and forward: one history for the whole app. An app records a [`Step`] for each change the
//! owner may take back — with a name for "Rückgängig: …" and what undoes and redoes it —; ⌘Z and ⇧⌘Z (Ctrl+Z and
//! Ctrl+Y elsewhere) go back and forward through it, as do [`undo`] and [`redo`] — a toast's key ("Rückgängig") among
//! them.
//!
//! What has its own history keeps it: a text field, and later the editor, bind these keys in their own key context.
//! The app's binding is the shell's — a binding without a context would count as the deepest and win —, so while a
//! field has the focus ⌘Z is the field's, also where it has nothing left to take back; elsewhere it is the app's. A
//! part with a history of its own does the same. The shell's context is on the way only where the focus is inside
//! the shell: an app gives the shell its focus ([`crate::shell::Shell::track_focus`]), so the keys answer also before
//! anything was clicked. Ctrl+Shift+Z is not bound outside macOS: a text field there knows only Ctrl+Y.
//!
//! A step's `undo` and `redo` set the state they lead to — not a change by so much —: steps joined into one undo as the
//! first did and redo as the last does. What they do is not recorded again, so they may call the app's own setters.
//!
//! Steps typed one after the other — the same [`Step::merges`] key within [`MERGE_WITHIN`] — become one step, as a
//! word typed is taken back at once. The history keeps the last [`LIMIT`] steps; a new step clears the steps forward.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::*;

actions!(schimmer_undo, [Undo, Redo]);

/// How long after a step another with the same merge key joins it.
pub const MERGE_WITHIN: Duration = Duration::from_millis(1000);
/// How many steps back the history keeps, unless the app sets another limit ([`set_limit`]).
pub const LIMIT: usize = 200;

type Act = Rc<dyn Fn(&mut App)>;

/// A change the owner may take back.
#[derive(Clone)]
pub struct Step {
    name: SharedString,
    undo: Act,
    redo: Act,
    merges: Option<SharedString>,
}

impl Step {
    /// A step named `name` ("Umbenennen"): `undo` takes the change back, `redo` makes it again.
    pub fn new(
        name: impl Into<SharedString>,
        undo: impl Fn(&mut App) + 'static,
        redo: impl Fn(&mut App) + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            undo: Rc::new(undo),
            redo: Rc::new(redo),
            merges: None,
        }
    }

    /// It joins the step before it where that has the same `key` and came within [`MERGE_WITHIN`]: the joined step
    /// undoes as the first did and redoes as the last does.
    pub fn merges(mut self, key: impl Into<SharedString>) -> Self {
        self.merges = Some(key.into());
        self
    }
}

/// A step back: when it came, and whether a step after it may still join it — one made again never takes another.
struct Back {
    step: Step,
    at: Instant,
    open: bool,
}

/// The history: the steps back, the newest last; and the steps forward, the next last.
struct History {
    back: Vec<Back>,
    forward: Vec<Step>,
    limit: usize,
    /// A step is being taken back or made again: what its closures record is part of it, not a step of its own.
    replaying: bool,
}

impl Default for History {
    fn default() -> Self {
        Self {
            back: Vec::new(),
            forward: Vec::new(),
            limit: LIMIT,
            replaying: false,
        }
    }
}

impl Global for History {}

impl History {
    fn record(&mut self, step: Step, now: Instant) {
        if self.replaying {
            return;
        }
        self.forward.clear();
        if let Some(last) = self.back.last_mut()
            && last.open
            && step.merges.is_some()
            && step.merges == last.step.merges
            && now.saturating_duration_since(last.at) < MERGE_WITHIN
        {
            last.step.redo = step.redo;
            last.at = now;
            return;
        }
        self.back.push(Back {
            step,
            at: now,
            open: true,
        });
        self.trim();
    }

    /// Keeps the last `limit` steps back and forward.
    fn trim(&mut self) {
        let over = self.back.len().saturating_sub(self.limit);
        self.back.drain(..over);
        let over = self.forward.len().saturating_sub(self.limit);
        self.forward.drain(..over);
    }

    fn back(&mut self) -> Option<Act> {
        let Back { step, .. } = self.back.pop()?;
        let undo = Rc::clone(&step.undo);
        self.forward.push(step);
        Some(undo)
    }

    fn forward(&mut self, now: Instant) -> Option<Act> {
        let step = self.forward.pop()?;
        let redo = Rc::clone(&step.redo);
        self.back.push(Back {
            step,
            at: now,
            open: false,
        });
        self.trim();
        Some(redo)
    }
}

/// Binds ⌘Z and ⇧⌘Z (Ctrl+Z and Ctrl+Y elsewhere) to the app's history inside its [`crate::shell`]: once, as the
/// app starts.
pub fn init(cx: &mut App) {
    let shell = Some(crate::shell::CONTEXT);
    if cfg!(target_os = "macos") {
        cx.bind_keys([
            KeyBinding::new("cmd-z", Undo, shell),
            KeyBinding::new("cmd-shift-z", Redo, shell),
        ]);
    } else {
        cx.bind_keys([
            KeyBinding::new("ctrl-z", Undo, shell),
            KeyBinding::new("ctrl-y", Redo, shell),
        ]);
    }
    cx.on_action(|_: &Undo, cx| {
        undo(cx);
    });
    cx.on_action(|_: &Redo, cx| {
        redo(cx);
    });
}

/// Records `step`: the newest step back; the steps forward are gone.
pub fn record(step: Step, cx: &mut App) {
    cx.default_global::<History>().record(step, Instant::now());
    // What shows the step's name ("Rückgängig: …") is drawn anew.
    cx.refresh_windows();
}

/// Runs `act` — a step's undo or redo — with recording held: what it records belongs to the step.
fn replay(act: &Act, cx: &mut App) {
    cx.default_global::<History>().replaying = true;
    act(cx);
    cx.default_global::<History>().replaying = false;
    cx.refresh_windows();
}

/// Takes the newest step back; `false` where there is none.
pub fn undo(cx: &mut App) -> bool {
    let Some(undo) = cx.default_global::<History>().back() else {
        return false;
    };
    replay(&undo, cx);
    true
}

/// Makes the step last taken back again; `false` where there is none.
pub fn redo(cx: &mut App) -> bool {
    let Some(redo) = cx.default_global::<History>().forward(Instant::now()) else {
        return false;
    };
    replay(&redo, cx);
    true
}

/// The name of the step [`undo`] would take back: for "Rückgängig: …" in a menu, or nothing to show.
pub fn undo_name(cx: &mut App) -> Option<SharedString> {
    cx.default_global::<History>()
        .back
        .last()
        .map(|back| back.step.name.clone())
}

/// The name of the step [`redo`] would make again.
pub fn redo_name(cx: &mut App) -> Option<SharedString> {
    cx.default_global::<History>()
        .forward
        .last()
        .map(|step| step.name.clone())
}

/// How many steps back the history keeps from now on; the oldest beyond go.
pub fn set_limit(limit: usize, cx: &mut App) {
    let history = cx.default_global::<History>();
    history.limit = limit;
    history.trim();
}

/// Forgets every step: after something that cannot be taken back, such as opening another document.
pub fn clear(cx: &mut App) {
    let history = cx.default_global::<History>();
    history.back.clear();
    history.forward.clear();
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use gpui_kit::TestAppContext;

    use super::{
        History, MERGE_WITHIN, Step, clear, record, redo, redo_name, set_limit, undo, undo_name,
    };

    /// A step that writes `to` into `value` and takes it back to `from`.
    fn set(value: &Rc<RefCell<i32>>, from: i32, to: i32) -> Step {
        let (back, again) = (Rc::clone(value), Rc::clone(value));
        Step::new(
            format!("{from} → {to}"),
            move |_| *back.borrow_mut() = from,
            move |_| *again.borrow_mut() = to,
        )
    }

    #[gpui_kit::test]
    fn steps_go_back_and_forward_in_order_and_a_new_step_clears_the_way_forward(
        cx: &mut TestAppContext,
    ) {
        let value = Rc::new(RefCell::new(0));
        cx.update(|cx| {
            *value.borrow_mut() = 1;
            record(set(&value, 0, 1), cx);
            *value.borrow_mut() = 2;
            record(set(&value, 1, 2), cx);
            assert_eq!(undo_name(cx).as_deref(), Some("1 → 2"));
            assert!(undo(cx));
            assert_eq!(*value.borrow(), 1);
            assert!(undo(cx));
            assert_eq!(*value.borrow(), 0);
            assert!(!undo(cx), "nothing more to take back");
            assert_eq!(redo_name(cx).as_deref(), Some("0 → 1"));
            assert!(redo(cx));
            assert_eq!(*value.borrow(), 1);
            *value.borrow_mut() = 5;
            record(set(&value, 1, 5), cx);
            assert_eq!(redo_name(cx), None, "a new step clears the steps forward");
            assert!(undo(cx));
            assert_eq!(*value.borrow(), 1);
        });
    }

    #[test]
    fn steps_with_the_same_key_in_a_short_time_become_one_but_never_one_made_again() {
        let value = Rc::new(RefCell::new(0));
        let mut history = History::default();
        let now = Instant::now();
        let soon = now + Duration::from_millis(300);
        history.record(set(&value, 0, 1).merges("typing"), now);
        history.record(set(&value, 1, 2).merges("typing"), soon);
        assert_eq!(history.back.len(), 1, "typed one after the other: one step");
        assert_eq!(
            history.back[0].step.name.as_ref(),
            "0 → 1",
            "named as the first"
        );
        history.record(set(&value, 2, 3).merges("typing"), soon + MERGE_WITHIN);
        assert_eq!(history.back.len(), 2, "after a pause: a step of its own");
        history.record(set(&value, 3, 4).merges("other"), soon + MERGE_WITHIN);
        assert_eq!(history.back.len(), 3, "another key: a step of its own");
        // Taken back and made again, a step takes no other.
        let later = soon + MERGE_WITHIN;
        history.back();
        history.forward(later);
        history.record(set(&value, 4, 5).merges("other"), later);
        assert_eq!(history.back.len(), 4);
    }

    #[test]
    fn the_history_keeps_only_its_limit() {
        let value = Rc::new(RefCell::new(0));
        let mut history = History {
            limit: 3,
            ..History::default()
        };
        let now = Instant::now();
        for step in 0..5 {
            history.record(set(&value, step, step + 1), now);
        }
        assert_eq!(history.back.len(), 3);
        assert_eq!(
            history.back[0].step.name.as_ref(),
            "2 → 3",
            "the oldest went"
        );
    }

    #[gpui_kit::test]
    fn a_joined_step_undoes_to_the_first_state_and_redoes_to_the_last(cx: &mut TestAppContext) {
        let value = Rc::new(RefCell::new(0));
        cx.update(|cx| {
            for to in 1..=3 {
                *value.borrow_mut() = to;
                record(set(&value, to - 1, to).merges("typing"), cx);
            }
            assert!(undo(cx));
            assert_eq!(*value.borrow(), 0, "the first state");
            assert!(!undo(cx), "one step");
            assert!(redo(cx));
            assert_eq!(*value.borrow(), 3, "the last state");
        });
    }

    #[gpui_kit::test]
    fn what_a_step_records_as_it_is_taken_back_is_part_of_it(cx: &mut TestAppContext) {
        let value = Rc::new(RefCell::new(1));
        cx.update(|cx| {
            // The undo calls a setter of the app that records, as an app's setters do.
            let (back, again) = (Rc::clone(&value), Rc::clone(&value));
            let step = Step::new(
                "Eins",
                move |cx| {
                    *back.borrow_mut() = 0;
                    record(set(&back, 1, 0), cx);
                },
                move |_| *again.borrow_mut() = 1,
            );
            record(step, cx);
            assert!(undo(cx));
            assert_eq!(undo_name(cx), None, "nothing new was recorded");
            assert_eq!(
                redo_name(cx).as_deref(),
                Some("Eins"),
                "the way forward stays"
            );
            assert!(redo(cx));
            assert_eq!(*value.borrow(), 1);
        });
    }

    #[gpui_kit::test]
    fn a_smaller_limit_and_clearing_forget_steps(cx: &mut TestAppContext) {
        let value = Rc::new(RefCell::new(0));
        cx.update(|cx| {
            for to in 1..=5 {
                record(set(&value, to - 1, to), cx);
            }
            set_limit(2, cx);
            assert!(undo(cx) && undo(cx));
            assert!(!undo(cx), "only two kept");
            clear(cx);
            assert!(!redo(cx), "cleared");
        });
    }
}
