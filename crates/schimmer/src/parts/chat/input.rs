//! The field a message is written in ([`ChatInput`]).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::ThemeStyled as _;
use gpui_kit::component::input::{Enter, InputEvent, Textarea, TextareaState};
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::attachment::FILE_HEIGHT;
use super::hint::hinted;
use super::recall::Recall;
use super::suggest::{Asked, Given, Suggested, Suggestions, suggestions};
use super::{
    Act, ChatAsk, ChatAttachment, ChatFile, ChatQueued, ChatSuggestion, PIECE_GAP, files, queue,
    scrolled_to_newest,
};
use crate::motion;
use crate::parts::drop::sees_files_after_keys;
use crate::parts::field::inked;
use crate::parts::intercept::intercept_keys;
use crate::parts::space::scrolled_by;
use crate::parts::{DISABLED, Inert as _, Key, PRIMARY_HEIGHT, bounds, grown, grown_px};
use crate::shell::{Palette, hold_still};

/// The most lines the field grows to before it scrolls.
pub const INPUT_ROWS: usize = 8;
/// The field's corner, the room inside it and between its pieces, px.
const INPUT_CORNER: f32 = 20.;
const INPUT_INSET: f32 = 4.;
/// How high the files over the field stand before they scroll: at most two and a half rows — the half one says that
/// there is more —, in a low window no more than this share of it, and never less than one row.
const FILES_ROWS: f32 = 2.5;
const FILES_SHARE: f32 = 0.2;
const INPUT_GAP: f32 = 4.;
/// The keys that queue what is written while the work goes on, and those that hand it to the work, as a binding is
/// written.
const QUEUE_KEYS: &str = "tab";
const INTERJECT_KEYS: &str = "enter";

type Sent = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;

/// What the field does when Enter is pressed in it, kept from frame to frame with the subscription to its Enter; each
/// frame hands it the field's answer anew.
struct Sending {
    enter: Rc<RefCell<Option<Act>>>,
    empty: Rc<Cell<bool>>,
    _subscription: Subscription,
}

/// What is written in a field, as it is sent: without the room round it, and nothing where there is only room.
fn to_send(written: &str) -> Option<SharedString> {
    let words = written.trim();
    (!words.is_empty()).then(|| SharedString::from(words.to_owned()))
}

/// Hands what is written in `field` to `sent` and empties the field; nothing where nothing is written — unless files
/// wait (`with_files`): they go without words, too.
pub(super) fn handing(field: &Entity<TextareaState>, with_files: bool, sent: Sent) -> Act {
    let field = field.clone();
    // Once until the field is drawn again: the files are the app's to clear, and a second Enter in the same frame
    // would send a message of nothing.
    let bare = Cell::new(with_files);
    Rc::new(move |window, cx| {
        let bare = bare.replace(false);
        let written = to_send(&field.read(cx).value());
        let Some(words) = written.or_else(|| bare.then(SharedString::default)) else {
            return;
        };
        // Emptied first: an app that keeps a message back may write it into the field again.
        field.update(cx, |field, cx| field.set_value("", window, cx));
        sent(words, window, cx);
        // Sent by a key, the focus goes back to the field: the next message is written straight away.
        field.focus_handle(cx).focus(window, cx);
        // The keys that stand only while something is written go.
        window.refresh();
    })
}

/// Puts `words` that waited back into `field`, before what is written there, the cursor at their end; then `taken`
/// takes them off the queue.
fn taking_back(field: &Entity<TextareaState>, words: SharedString, taken: Act) -> Act {
    let field = field.clone();
    Rc::new(move |window, cx| {
        // A file that waited without words brings none back: the cursor stays where it is.
        if !words.is_empty() {
            field.update(cx, |field, cx| {
                let joint = if to_send(&field.value()).is_some() {
                    "\n"
                } else {
                    ""
                };
                field.set_selected_range(0..0, cx);
                field.insert(format!("{words}{joint}"), window, cx);
                field.set_selected_range(words.len()..words.len(), cx);
            });
        }
        field.focus_handle(cx).focus(window, cx);
        taken(window, cx);
        window.refresh();
    })
}

/// `act`, and the focus back to `field`: for a key that goes with what it does, and would take the focus with it.
fn and_back(field: &Entity<TextareaState>, act: Act) -> Act {
    let field = field.clone();
    Rc::new(move |window, cx| {
        act(window, cx);
        field.focus_handle(cx).focus(window, cx);
    })
}

/// The field a message is written in.
#[derive(IntoElement)]
pub struct ChatInput {
    id: ElementId,
    state: Entity<TextareaState>,
    name: SharedString,
    send_name: SharedString,
    stop_name: SharedString,
    busy: bool,
    disabled: bool,
    on_send: Option<Sent>,
    on_stop: Option<Act>,
    interject: Option<(SharedString, Sent)>,
    queue: Option<(SharedString, Sent)>,
    queued: Option<(SharedString, Vec<ChatQueued>)>,
    signs: Vec<char>,
    asked: Option<Asked>,
    suggestions: Option<(SharedString, Option<ChatAsk>, Vec<ChatSuggestion>)>,
    suggested: Option<Suggested>,
    hint: Option<SharedString>,
    attach: Option<(SharedString, Act)>,
    files: Vec<ChatAttachment>,
    given: Option<files::Given>,
    recall: Recall,
}

impl ChatInput {
    /// The state a field needs, made once by its owner and kept: it grows from one line to [`INPUT_ROWS`], and Enter
    /// sends while ⇧Enter breaks the line. `placeholder` stands in it while it is empty ("Nachricht schreiben").
    pub fn state(
        placeholder: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<TextareaState>,
    ) -> TextareaState {
        TextareaState::new(window, cx)
            .auto_grow(1, INPUT_ROWS)
            .submit_on_enter(true)
            .placeholder(placeholder)
    }

    /// A field over `state` (made by [`ChatInput::state`]), named `name` for a screen reader ("Nachricht"); its key
    /// is named `send_name` ("Senden"), and while an answer is being written `stop_name` ("Anhalten").
    pub fn new(
        id: impl Into<ElementId>,
        state: &Entity<TextareaState>,
        name: impl Into<SharedString>,
        send_name: impl Into<SharedString>,
        stop_name: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            name: name.into(),
            send_name: send_name.into(),
            stop_name: stop_name.into(),
            busy: false,
            disabled: false,
            on_send: None,
            on_stop: None,
            interject: None,
            queue: None,
            queued: None,
            signs: Vec::new(),
            asked: None,
            suggestions: None,
            suggested: None,
            hint: None,
            attach: None,
            files: Vec::new(),
            given: None,
            recall: Recall::default(),
        }
    }

    /// Whether an answer is being written: the send key becomes the stop key, and Enter keeps what is written until
    /// the answer is done — unless the app takes it then too ([`ChatInput::on_interject`]).
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// Whether it cannot be written in.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with what was written — without the room round it — when Enter or the key sends it; the field is empty by
    /// then. The words are empty only where a file goes without any ([`ChatInput::attachment`]).
    pub fn on_send(mut self, send: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_send = Some(Rc::new(send));
        self
    }

    /// Called when the stop key is pressed while an answer is being written.
    pub fn on_stop(mut self, stop: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(stop));
        self
    }

    /// Called with what was written while an answer is being written, for the work under way to take in: Enter does
    /// it, and a key named `name` ("Mitgeben") that stands before the stop key while something is written or a file
    /// waits. The field is empty by then, and the words may be, as with [`ChatInput::on_send`].
    pub fn on_interject(
        mut self,
        name: impl Into<SharedString>,
        interject: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.interject = Some((name.into(), Rc::new(interject)));
        self
    }

    /// Called with what was written while an answer is being written, to be sent once it is done: ⇥ does it, and a
    /// key named `name` ("Anstellen") before the stop key. Only while something is written or a file waits: in an
    /// empty field, and while nothing is under way, the Tab key stays what it is. The app keeps what waits and shows
    /// it with [`ChatInput::queued`]; the field is empty by then, and the words may be, as with
    /// [`ChatInput::on_send`].
    pub fn on_queue(
        mut self,
        name: impl Into<SharedString>,
        queue: impl Fn(SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.queue = Some((name.into(), Rc::new(queue)));
        self
    }

    /// The messages that wait until the work under way is done, oldest first, in a list over the field named `name`
    /// for a screen reader ("Wartet"). Without any there is no list.
    pub fn queued(
        mut self,
        name: impl Into<SharedString>,
        queued: impl IntoIterator<Item = ChatQueued>,
    ) -> Self {
        self.queued = Some((name.into(), queued.into_iter().collect()));
        self
    }

    /// Called while a word is written that begins with one of `signs` ('/', '@') — at the beginning of the text, after
    /// a space or an opening bracket —, each time what is asked for changes, and with `None` once nothing is. The app
    /// finds what fits and gives it with [`ChatInput::suggestions`]; whether a sign counts where it stands is for the
    /// app to say too ([`ChatAsk::at`]), by giving nothing.
    pub fn suggest_for(
        mut self,
        signs: impl IntoIterator<Item = char>,
        asked: impl Fn(Option<ChatAsk>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.signs = signs.into_iter().collect();
        self.asked = Some(Rc::new(asked));
        self
    }

    /// What the app found `found_for` something asked ([`ChatInput::suggest_for`]), best first, in a list over the
    /// field named `name` for a screen reader ("Vorschläge"); those of a group follow each other. ↑ ↓ light one,
    /// Enter, ⇥ or a click puts it in place of the word asked with, Esc puts the list away until something else is
    /// written. Without any there is no list, and the keys are the field's.
    ///
    /// An app that takes its time to find them gives what it found last, with what that was for: the list stays while
    /// the word is written on, and Enter and ⇥ take nothing until it was found for the word as it stands.
    pub fn suggestions(
        mut self,
        name: impl Into<SharedString>,
        found_for: Option<ChatAsk>,
        suggestions: impl IntoIterator<Item = ChatSuggestion>,
    ) -> Self {
        self.suggestions = Some((name.into(), found_for, suggestions.into_iter().collect()));
        self
    }

    /// Called with the place of a suggestion taken, among those given, once its words stand in the field.
    pub fn on_suggested(
        mut self,
        suggested: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.suggested = Some(Rc::new(suggested));
        self
    }

    /// What is written still expects this (`"<Name der Sitzung>"`): faint after the cursor, while nothing follows it.
    /// The app works it out from what is written.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// A key before the field that adds a file, named `name` ("Datei anhängen"): the app opens the system's dialog
    /// ([`crate::files`]) and shows what was chosen with [`ChatInput::attachment`].
    pub fn on_attach(
        mut self,
        name: impl Into<SharedString>,
        attach: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.attach = Some((name.into(), Rc::new(attach)));
        self
    }

    /// Called with files pasted into the field or let go over it, for the app to show with [`ChatInput::attachment`]:
    /// a copied file, a picture in the clipboard, what is dragged from another window. Words are pasted as ever.
    pub fn on_files(
        mut self,
        given: impl Fn(Vec<ChatFile>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.given = Some(Rc::new(given));
        self
    }

    /// Called as ↑ is pressed in the field's first row with what is written there: the message before it is what the
    /// app gives back, and it stands in the field in its place, the cursor at its end. `None` where there is none
    /// leaves the field as it is. The app keeps the messages, which of them the field shows, and what was written
    /// before the first came back, for [`ChatInput::on_later`] to bring it again.
    pub fn on_earlier(
        mut self,
        earlier: impl Fn(&str, &mut Window, &mut App) -> Option<SharedString> + 'static,
    ) -> Self {
        self.recall.earlier = Some(Rc::new(earlier));
        self
    }

    /// Called as ↓ is pressed in the field's last row, as [`ChatInput::on_earlier`] is: the message after it, and
    /// after the last what was written before the first came back.
    pub fn on_later(
        mut self,
        later: impl Fn(&str, &mut Window, &mut App) -> Option<SharedString> + 'static,
    ) -> Self {
        self.recall.later = Some(Rc::new(later));
        self
    }

    /// A file waiting to be sent with the message, over the field; give it [`ChatAttachment::on_remove`]. It can go
    /// without words: while one waits, Enter and the keys send from an empty field, too. The app takes it away as it is
    /// handed the message, not later — once an upload is done, say —: until then another Enter sends it again.
    pub fn attachment(mut self, file: ChatAttachment) -> Self {
        self.files.push(file);
        self
    }
}

/// Listens to the Enter of `field` and to whether something is written in it, kept per field: a [`ChatInput`] handed
/// another state (one per conversation) listens to that one.
fn listening(
    id: &ElementId,
    field: &Entity<TextareaState>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Sending> {
    let kept = ElementId::from((
        id.clone(),
        SharedString::from(format!("sending-{}", field.entity_id())),
    ));
    window.use_keyed_state(kept, cx, |window, cx| {
        let enter: Rc<RefCell<Option<Act>>> = Rc::default();
        let empty = Rc::new(Cell::new(true));
        let (asked, was_empty) = (Rc::clone(&enter), Rc::clone(&empty));
        let subscription = cx.subscribe_in(
            field,
            window,
            move |_, input, event: &InputEvent, window, cx| match event {
                // ⇧Enter has broken the line already; it sends nothing.
                InputEvent::PressEnter { shift: false, .. } => {
                    let enter = asked.borrow().clone();
                    if let Some(enter) = enter {
                        enter(window, cx);
                    }
                }
                // The keys can only be pressed while something is written: drawn again when that changes.
                InputEvent::Change => {
                    let empty = to_send(&input.read(cx).value()).is_none();
                    if was_empty.replace(empty) != empty {
                        window.refresh();
                    }
                }
                _ => {}
            },
        );
        Sending {
            enter,
            empty,
            _subscription: subscription,
        }
    })
}

/// How high files in rows of `row` stand in a window `window` high, all lengths in its pixels ([`FILES_ROWS`]).
fn files_most(row: Pixels, window: Pixels) -> Pixels {
    (row * FILES_ROWS).min(window * FILES_SHARE).max(row)
}

/// The files that wait to be sent, over the field: many scroll, so that the keys under them stay in the window.
fn waiting_files(
    id: ElementId,
    files: Vec<ChatAttachment>,
    scroll: ScrollHandle,
    window: &Window,
) -> Stateful<Div> {
    let row = grown_px(FILE_HEIGHT + 2. * INPUT_INSET, window);
    let keys = scroll.clone();
    div()
        .id(id)
        .debug_selector(|| "chat-files".into())
        .flex()
        .flex_none()
        .flex_wrap()
        .gap(grown(PIECE_GAP))
        .p(grown(INPUT_INSET))
        .max_h(files_most(row, crate::shell::room(window).size.height))
        .overflow_y_scroll()
        .track_scroll(&scroll)
        // From a file's key ↑ ↓ and the page keys scroll the others into view.
        .on_key_down(move |event, window, cx| {
            if !event.keystroke.modifiers.modified()
                && keys.max_offset().y > Pixels::ZERO
                && scrolled_by(&keys, false, event.keystroke.key.as_str())
            {
                cx.stop_propagation();
                window.refresh();
            }
        })
        .children(files)
}

/// The key `what` of the field, which does `act`; it cannot be pressed without one.
fn acting(what: &'static str, key: Key, act: Option<Act>) -> Div {
    let key = key.disabled(act.is_none()).when_some(act, |key, act| {
        key.on_click(move |_, window, cx| {
            cx.stop_propagation();
            act(window, cx);
        })
    });
    div()
        .flex_none()
        .debug_selector(move || format!("chat-key:{what}"))
        .child(key)
}

/// What ⇥ does while the work goes on, and whether files wait: they are queued without words, too.
struct ToQueue {
    act: Act,
    with_files: bool,
}

/// What the field's keys do before its text takes them.
struct Answers {
    /// An open list of suggestions.
    listed: Option<Suggestions>,
    /// ⇥ queues what is written.
    to_queue: Option<ToQueue>,
    /// ⌥↑ takes the last waiting message back.
    last_back: Option<Act>,
    /// ↑ and ↓ bring earlier messages back.
    recall: Recall,
}

/// Answers the keys the field `id` takes before its text does.
fn answer_keys(
    id: &ElementId,
    field: &Entity<TextareaState>,
    answers: Answers,
    window: &mut Window,
    cx: &mut App,
) {
    let field = field.clone();
    let Answers {
        listed,
        to_queue,
        last_back,
        recall,
    } = answers;
    intercept_keys(
        (id.clone(), "keys"),
        window,
        cx,
        move |keystroke, window, cx| {
            if !field.focus_handle(cx).is_focused(window) {
                return false;
            }
            // An open list comes first: its ⇥ and Enter take what is lit, they queue and send nothing.
            if let Some(listed) = &listed
                && listed.key(keystroke, window, cx)
            {
                return true;
            }
            let held = keystroke.modifiers;
            let act = match keystroke.key.as_str() {
                // With nothing to queue the Tab key goes on to the next stop, or does whatever it does there.
                "tab" if !held.modified() => to_queue
                    .as_ref()
                    .filter(|queue| queue.with_files || to_send(&field.read(cx).value()).is_some())
                    .map(|queue| &queue.act),
                "up" if held == Modifiers::alt() => last_back.as_ref(),
                _ => {
                    let recalled = recall.key(&field, keystroke, window, cx);
                    // A command that comes back asks for nothing: a list over it would keep the next arrow.
                    if recalled && let Some(listed) = &listed {
                        listed.away(cx);
                    }
                    return recalled;
                }
            };
            let Some(act) = act else {
                return false;
            };
            act(window, cx);
            true
        },
    );
}

/// The keys of the field `id` while the work goes on: to queue what is written and to say it into the work, each only
/// where there is something to hand on, and to stop.
fn keys_at_work(
    id: &ElementId,
    field: &Entity<TextareaState>,
    [queue, interject]: [Option<(SharedString, Act)>; 2],
    (stop_name, stop): (SharedString, Option<Act>),
    cx: &App,
) -> Div {
    let stop = stop.map(|stop| and_back(field, stop));
    let queue = queue.map(|(name, act)| {
        acting(
            "queue",
            Key::icon_only((id.clone(), "queue"), IconName::GalleryVerticalEnd, name)
                .tooltip_keys(QUEUE_KEYS),
            Some(act),
        )
    });
    let interject = interject.map(|(name, act)| {
        acting(
            "interject",
            Key::icon_only((id.clone(), "interject"), IconName::ArrowUp, name)
                .tooltip_keys(INTERJECT_KEYS)
                .primary(),
            Some(act),
        )
    });
    // The stop key stays where it is, at the end: what comes and goes stands before it.
    let coming = (queue.is_some() || interject.is_some()).then(|| {
        let keys = div()
            .flex()
            .items_center()
            .gap(grown(INPUT_GAP))
            .children(queue)
            .children(interject);
        motion::comes((id.clone(), "coming"), keys, cx)
    });
    let stop = acting(
        "stop",
        Key::icon_only((id.clone(), "stop"), IconName::Square, stop_name),
        stop,
    );
    div().children(coming).child(stop)
}

impl RenderOnce for ChatInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (id, state) = (self.id, self.state);
        let (usable, busy) = (!self.disabled, self.busy);
        let sending = listening(&id, &state, window, cx);
        // Emptied by the app or by a send (`set_value` tells no change), the field is read here too, so the next
        // change is measured against what is drawn.
        let empty = to_send(&state.read(cx).value()).is_none();
        let with_files = !self.files.is_empty();
        let nothing = empty && !with_files;
        let send = self
            .on_send
            .filter(|_| usable && !busy)
            .map(|send| handing(&state, with_files, send));
        // What can be done with the words while the work goes on: a name for its key, and what it does.
        let meanwhile = |asked: Option<(SharedString, Sent)>| {
            asked
                .filter(|_| usable && busy)
                .map(|(name, sent)| (name, handing(&state, with_files, sent)))
        };
        let interject = meanwhile(self.interject);
        let queue = meanwhile(self.queue);
        let queued = self.queued.map(|(name, mut queued)| {
            for message in &mut queued {
                message.take_back = message
                    .take_back
                    .take()
                    .filter(|_| usable)
                    .map(|(name, taken)| (name, taking_back(&state, message.words.clone(), taken)));
                message.remove = message
                    .remove
                    .take()
                    .filter(|_| usable)
                    .map(|(name, remove)| (name, and_back(&state, remove)));
            }
            (name, queued)
        });
        let enter = if busy {
            interject.as_ref().map(|(_, act)| Rc::clone(act))
        } else {
            send.clone()
        };
        {
            let sending = sending.read(cx);
            sending.enter.borrow_mut().clone_from(&enter);
            sending.empty.set(empty);
        }
        let (list_name, found_for, found) = self.suggestions.unwrap_or_default();
        let suggesting = self.asked.map(|tell| {
            let given = Given {
                signs: if usable { self.signs } else { Vec::new() },
                tell,
                suggestions: found,
                found_for,
                suggested: self.suggested,
            };
            suggestions(&id, &state, given, enter, window, cx)
        });

        let last_back = queued
            .as_ref()
            .and_then(|(_, queued)| queued.last())
            .and_then(|message| message.take_back.as_ref())
            .map(|(_, act)| Rc::clone(act));
        let to_queue = queue.as_ref().map(|(_, act)| ToQueue {
            act: Rc::clone(act),
            with_files,
        });
        let answers = Answers {
            listed: suggesting.clone(),
            to_queue,
            last_back,
            recall: if usable {
                self.recall
            } else {
                Recall::default()
            },
        };
        answer_keys(&id, &state, answers, window, cx);

        let focused = state.focus_handle(cx).is_focused(window);
        let keys = if busy {
            // Only what is written or waits as a file can be handed on.
            let meanwhile = [queue, interject].map(|act| act.filter(|_| !nothing));
            let stop = self.on_stop.filter(|_| usable);
            keys_at_work(&id, &state, meanwhile, (self.stop_name, stop), cx)
        } else {
            div().child(acting(
                "send",
                Key::icon_only((id.clone(), "send"), IconName::ArrowUp, self.send_name).primary(),
                send.filter(|_| !nothing),
            ))
        };
        let field = state.clone();
        let attach = self.attach.map(|(name, attach)| {
            Key::icon_only((id.clone(), "attach"), IconName::Plus, name)
                .quiet()
                .disabled(!usable)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    field.focus_handle(cx).focus(window, cx);
                    attach(window, cx);
                })
        });
        let files = {
            let id = ElementId::from((id.clone(), "files"));
            let scroll = scrolled_to_newest(&id, self.files.len(), window, cx);
            with_files.then(|| waiting_files(id, self.files, scroll, window))
        };
        let waiting = queued.and_then(|(name, queued)| {
            queue::waiting(
                (id.clone(), "queued").into(),
                name,
                queued,
                &palette,
                window,
                cx,
            )
        });
        let list = suggesting
            .as_ref()
            .and_then(|suggesting| suggesting.list(&id, list_name, window, cx));
        let said = suggesting.as_ref().map(|suggesting| {
            LiveRegion::new((id.clone(), "lit"), suggesting.said(window, cx))
                .absolute()
                .size_0()
                .overflow_hidden()
        });
        let hint = self
            .hint
            .filter(|hint| usable && !hint.is_empty())
            .map(|hint| hinted(&state, hint, palette.quiet));
        let (pasted, dropped) = (self.given.clone(), self.given.filter(|_| usable));
        let (lit, into) = (palette.ink, state.clone());
        let well = div()
            .debug_selector(|| "chat-well".into())
            .relative()
            .flex()
            .flex_col()
            .gap(grown(INPUT_GAP))
            .w_full()
            .p(grown(INPUT_INSET))
            .rounded(grown(INPUT_CORNER))
            .bg(palette.well)
            .border_1()
            .border_color(bounds(&palette))
            .text_color(palette.ink)
            .when(focused, |field| field.focus_ring_style(window, cx))
            // gpui-base hands a sending Enter on to what holds the field; it is the field's alone, so a dialog or a
            // form round it does not confirm too.
            .on_action(|_: &Enter, _, _| {})
            // Words are selected by dragging: in a float, that must not move the window.
            .on_mouse_down(MouseButton::Left, |_, _, cx| hold_still(cx))
            .when_some(dropped, |well, given| {
                well.drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(lit))
                    .on_drop(move |paths: &ExternalPaths, window, cx| {
                        cx.stop_propagation();
                        let files = files::at(paths);
                        if !files.is_empty() {
                            given(files, window, cx);
                            into.focus_handle(cx).focus(window, cx);
                        }
                    })
                    .child(sees_files_after_keys())
            })
            .children(files)
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap(grown(INPUT_GAP))
                    .children(attach)
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .self_center()
                            .child(inked(&state, palette))
                            .child(
                                Textarea::new(&state)
                                    .appearance(false)
                                    .disabled(self.disabled)
                                    .aria_label(self.name)
                                    .when_some(pasted, |area, given| {
                                        area.on_paste(move |clipboard, window, cx| {
                                            let files = files::pasted(clipboard);
                                            let any = !files.is_empty();
                                            if any {
                                                given(files, window, cx);
                                            }
                                            any
                                        })
                                    }),
                            )
                            .children(hint),
                    )
                    .child(
                        keys.flex()
                            .flex_none()
                            .items_center()
                            .gap(grown(INPUT_GAP))
                            // As high as the primary key whichever stand: the field must not jump as one comes.
                            .h(grown(PRIMARY_HEIGHT)),
                    ),
            );
        div()
            .flex()
            .flex_col()
            .gap(grown(PIECE_GAP))
            .w_full()
            .when(!usable, |field| {
                field.inert().cursor_not_allowed().opacity(DISABLED)
            })
            .children(waiting)
            // Measured round the field's edge: the list over it is as wide as the field.
            .child(
                div()
                    .relative()
                    .w_full()
                    .child(well)
                    .children(suggesting.map(|suggesting| suggesting.measure(list.is_some())))
                    .children(list)
                    .children(said),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::{files_most, to_send};

    #[test]
    fn files_take_a_share_of_a_low_window_but_never_less_than_a_row() {
        assert_eq!(files_most(px(50.), px(1000.)), px(125.));
        assert_eq!(files_most(px(50.), px(360.)), px(72.));
        assert_eq!(files_most(px(100.), px(360.)), px(100.));
    }

    #[test]
    fn what_is_sent_is_the_words_without_the_room_round_them_and_nothing_is_never_sent() {
        assert_eq!(to_send("  Hallo\n").as_deref(), Some("Hallo"));
        assert_eq!(to_send("Zwei\nZeilen").as_deref(), Some("Zwei\nZeilen"));
        assert_eq!(to_send(""), None);
        assert_eq!(to_send(" \n\t "), None);
    }
}
