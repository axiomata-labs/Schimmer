//! The field in a window: what its keys do while an answer is being written, and the messages that wait.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::component::input::TextareaState;
use gpui_kit::{
    AppContext as _, Bounds, ClipboardEntry, ClipboardItem, ClipboardString, Context, Entity,
    ExternalPaths, FileDropEvent, Focusable as _, InteractiveElement as _, IntoElement, Modifiers,
    ParentElement as _, Pixels, Render, SharedString, Styled as _, TestAppContext,
    VisualTestContext, Window, WindowOptions, div, px, size,
};

use super::{
    ChatAsk, ChatAttachment, ChatFile, ChatInput, ChatLog, ChatMessage, ChatQueued, ChatSuggestion,
};
use crate::parts::Sought;
use crate::testing::Opened as _;

/// What the field told the app.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Told {
    Sent(String),
    Interjected(String),
    Queued(String),
    TakenBack(usize),
    Removed(usize),
    Stopped,
    Asked(Option<(char, String, usize)>),
    Suggested(usize),
    Given(Vec<ChatFile>),
}

/// The messages sent before, which of them the field shows — none past the last —, and what was written before.
#[derive(Default)]
struct History {
    sent: Vec<&'static str>,
    at: usize,
    draft: String,
}

impl History {
    fn of(sent: &[&'static str]) -> Self {
        Self {
            sent: sent.to_vec(),
            at: sent.len(),
            draft: String::new(),
        }
    }

    fn earlier(&mut self, written: &str) -> Option<SharedString> {
        let before = self.at.checked_sub(1)?;
        if self.at == self.sent.len() {
            self.draft = written.to_owned();
        }
        self.at = before;
        Some(self.sent[before].into())
    }

    fn later(&mut self) -> Option<SharedString> {
        if self.at == self.sent.len() {
            return None;
        }
        self.at += 1;
        let words = self.sent.get(self.at).map(|words| (*words).to_owned());
        Some(words.unwrap_or_else(|| self.draft.clone()).into())
    }
}

/// The commands the app knows: the first needs nothing more, the last is a folder's, whose word goes on.
const COMMANDS: [&str; 4] = ["/clear", "/compact", "/context", "/cd "];

/// What the app finds for `ask`: its commands at the beginning of the text, and rows without end for a file.
fn found(ask: &ChatAsk) -> Vec<ChatSuggestion> {
    if ask.sign == '@' {
        return (0..FILES)
            .map(|file| ChatSuggestion::new(format!("@datei-{file}")).group("Dateien"))
            .collect();
    }
    COMMANDS
        .iter()
        .filter(|name| ask.at == 0 && name[1..].starts_with(&*ask.word))
        .map(|&name| match name {
            "/clear" => ChatSuggestion::new(name).detail("Von vorn").runs(),
            "/cd " => ChatSuggestion::new(name).insert("@"),
            _ => ChatSuggestion::new(name),
        })
        .collect()
}

const FILES: usize = 40;

/// An app with a field, which keeps what waits under a number of its own.
struct Room {
    input: Entity<TextareaState>,
    busy: bool,
    /// Whether the app takes words while the work goes on.
    listens: bool,
    waiting: Vec<(usize, SharedString)>,
    /// Whether it suggests commands and files, and what it found last.
    suggests: bool,
    found: Vec<ChatSuggestion>,
    found_for: Option<ChatAsk>,
    /// Whether its search has not come back yet: what it found stays what it was.
    looking: bool,
    disabled: bool,
    hint: SharedString,
    /// How many files wait to be sent.
    files: usize,
    history: Rc<RefCell<History>>,
    told: Rc<RefCell<Vec<Told>>>,
}

impl Render for Room {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tell = |tells: fn(String) -> Told| {
            let told = Rc::clone(&self.told);
            move |words: SharedString, _: &mut Window, _: &mut gpui_kit::App| {
                told.borrow_mut().push(tells(words.to_string()));
            }
        };
        let room = cx.entity();
        let leaves = |number: usize, tells: fn(usize) -> Told| {
            let (room, told) = (room.clone(), Rc::clone(&self.told));
            move |_: &mut Window, cx: &mut gpui_kit::App| {
                told.borrow_mut().push(tells(number));
                room.update(cx, |room, cx| {
                    room.waiting.retain(|(waits, _)| *waits != number);
                    cx.notify();
                });
            }
        };
        let waiting = self.waiting.iter().map(|(number, words)| {
            ChatQueued::new(("waiting", *number), words.clone())
                .on_take_back("Zurückholen", leaves(*number, Told::TakenBack))
                .on_remove("Entfernen", leaves(*number, Told::Removed))
        });
        let stopped = Rc::clone(&self.told);
        let mut input = ChatInput::new("input", &self.input, "Nachricht", "Senden", "Anhalten")
            .busy(self.busy)
            .disabled(self.disabled)
            .on_send(tell(Told::Sent))
            .on_stop(move |_, _| stopped.borrow_mut().push(Told::Stopped))
            .queued("Wartet", waiting);
        let given = Rc::clone(&self.told);
        let (earlier, later) = (Rc::clone(&self.history), Rc::clone(&self.history));
        input = input
            .on_files(move |files, _, _| given.borrow_mut().push(Told::Given(files)))
            .on_earlier(move |written, _, _| earlier.borrow_mut().earlier(written))
            .on_later(move |_, _, _| later.borrow_mut().later());
        for file in 0..self.files {
            input = input.attachment(ChatAttachment::new(("bild", file), "Bild.png"));
        }
        if self.listens {
            input = input
                .on_interject("Mitgeben", tell(Told::Interjected))
                .on_queue("Anstellen", tell(Told::Queued));
        }
        if self.suggests {
            let (room, told, suggested) =
                (room.clone(), Rc::clone(&self.told), Rc::clone(&self.told));
            input = input
                .suggest_for(['/', '@'], move |ask, _, cx| {
                    let heard = ask
                        .as_ref()
                        .map(|ask| (ask.sign, ask.word.to_string(), ask.at));
                    told.borrow_mut().push(Told::Asked(heard));
                    room.update(cx, |room, cx| {
                        if !room.looking {
                            room.found = ask.as_ref().map(found).unwrap_or_default();
                            room.found_for = ask;
                        }
                        cx.notify();
                    });
                })
                .suggestions(
                    "Vorschläge",
                    self.found_for.clone(),
                    self.found.iter().cloned(),
                )
                .on_suggested(move |index, _, _| {
                    suggested.borrow_mut().push(Told::Suggested(index));
                })
                .hint(self.hint.clone());
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_end()
            .w(px(400.))
            .child(div().debug_selector(|| "field".into()).child(input))
    }
}

/// A window with a [`Room`], its field focused.
struct Stage {
    visual: VisualTestContext,
    room: Entity<Room>,
    told: Rc<RefCell<Vec<Told>>>,
}

impl Stage {
    fn new(busy: bool, listens: bool, cx: &mut TestAppContext) -> Self {
        let told: Rc<RefCell<Vec<Told>>> = Rc::default();
        let made: Rc<RefCell<Option<Entity<Room>>>> = Rc::default();
        let (kept, making) = (Rc::clone(&told), Rc::clone(&made));
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::parts::words_at_own_size(cx);
                crate::theme::install(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                    let input = cx.new(|cx| ChatInput::state("Nachricht schreiben", window, cx));
                    let room = cx.new(|_| Room {
                        input,
                        busy,
                        listens,
                        waiting: Vec::new(),
                        suggests: false,
                        found: Vec::new(),
                        found_for: None,
                        looking: false,
                        disabled: false,
                        hint: SharedString::default(),
                        files: 0,
                        history: Rc::default(),
                        told: kept,
                    });
                    *making.borrow_mut() = Some(room.clone());
                    room
                })
            })
            .opened(cx)
            .0;
        let room = made.take().expect("the room is made");
        let visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        let mut stage = Self { visual, room, told };
        let input = stage.input();
        stage
            .visual
            .update(|window, cx| input.focus_handle(cx).focus(window, cx));
        stage.visual.run_until_parked();
        stage
    }

    fn input(&mut self) -> Entity<TextareaState> {
        let room = self.room.clone();
        self.visual.update(|_, cx| room.read(cx).input.clone())
    }

    fn written(&mut self) -> String {
        let input = self.input();
        self.visual
            .update(|_, cx| input.read(cx).value().to_string())
    }

    fn change(&mut self, change: impl FnOnce(&mut Room)) {
        let room = self.room.clone();
        self.visual.update(|_, cx| {
            room.update(cx, |room, cx| {
                change(room);
                cx.notify();
            })
        });
        self.visual.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.visual.simulate_keystrokes(keys);
        self.visual.run_until_parked();
    }

    fn writes(&mut self, words: &str) {
        self.visual.simulate_input(words);
        self.visual.run_until_parked();
    }

    fn at(&mut self, selector: &'static str) -> Option<Bounds<Pixels>> {
        self.visual.debug_bounds(selector)
    }

    fn clicks(&mut self, selector: &'static str) {
        let at = self.at(selector).expect("the key is drawn").center();
        self.visual.simulate_click(at, Modifiers::none());
        self.visual.run_until_parked();
    }

    /// The room, suggesting, nothing under way.
    fn suggesting(cx: &mut TestAppContext) -> Self {
        let mut stage = Self::new(false, true, cx);
        stage.change(|room| room.suggests = true);
        stage
    }

    fn told(&self) -> Vec<Told> {
        self.told.borrow_mut().drain(..).collect()
    }
}

#[gpui_kit::test]
fn while_work_goes_on_enter_speaks_into_it_and_tab_queues_what_is_written(cx: &mut TestAppContext) {
    let mut stage = Stage::new(true, true, cx);
    // Nothing is written: neither has anything to hand on.
    stage.keys("enter");
    assert_eq!(stage.told(), []);

    stage.writes("Nimm die andere Datei ");
    stage.keys("enter");
    assert_eq!(
        stage.told(),
        [Told::Interjected("Nimm die andere Datei".into())]
    );
    assert_eq!(stage.written(), "");

    stage.writes("Danach die Tests");
    stage.keys("tab");
    assert_eq!(stage.told(), [Told::Queued("Danach die Tests".into())]);
    assert_eq!(stage.written(), "", "no tab is left in it");

    // The work is done: Enter sends again, and the Tab key goes on to the next stop.
    stage.change(|room| room.busy = false);
    stage.writes("Weiter");
    stage.keys("enter");
    assert_eq!(stage.told(), [Told::Sent("Weiter".into())]);
    stage.writes("Und");
    stage.keys("tab");
    assert_eq!(stage.told(), []);
    assert_eq!(stage.written(), "Und");
    let input = stage.input();
    let focused =
        |window: &mut Window, cx: &mut gpui_kit::App| input.focus_handle(cx).is_focused(window);
    assert!(!stage.visual.update(focused), "the focus went on");
}

#[gpui_kit::test]
fn the_keys_for_the_words_come_with_them_and_the_stop_key_never_moves(cx: &mut TestAppContext) {
    let mut stage = Stage::new(true, true, cx);
    let (field, stop) = (stage.at("field"), stage.at("chat-key:stop"));
    assert!(stop.is_some());
    assert_eq!(stage.at("chat-key:interject"), None);
    assert_eq!(stage.at("chat-key:queue"), None);

    stage.writes("Ja");
    let interject = stage.at("chat-key:interject").expect("it came");
    let queue = stage.at("chat-key:queue").expect("it came");
    assert_eq!(stage.at("chat-key:stop"), stop);
    assert_eq!(stage.at("field"), field, "the field keeps its height");
    let stop = stop.expect("it is drawn");
    assert!(queue.right() <= interject.left() && interject.right() <= stop.left());

    stage.clicks("chat-key:queue");
    assert_eq!(stage.told(), [Told::Queued("Ja".into())]);
    assert_eq!(stage.at("chat-key:queue"), None, "it went with the words");
    // The focus is back in the field: what is typed next is written there.
    stage.writes("Nein");
    stage.clicks("chat-key:interject");
    assert_eq!(stage.told(), [Told::Interjected("Nein".into())]);
    stage.writes("Doch");
    stage.clicks("chat-key:stop");
    assert_eq!(stage.told(), [Told::Stopped]);
    assert_eq!(stage.written(), "Doch", "stopping sends nothing");
}

#[gpui_kit::test]
fn a_file_goes_without_words_and_only_while_it_waits(cx: &mut TestAppContext) {
    let mut stage = Stage::new(false, true, cx);
    stage.clicks("chat-key:send");
    stage.keys("enter");
    assert_eq!(stage.told(), [], "nothing is there to send");

    stage.change(|room| room.files = 1);
    stage.keys("enter");
    assert_eq!(stage.told(), [Told::Sent(String::new())]);
    stage.clicks("chat-key:send");
    assert_eq!(stage.told(), [Told::Sent(String::new())]);
    stage.writes("Sieh mal ");
    stage.keys("enter");
    assert_eq!(stage.told(), [Told::Sent("Sieh mal".into())]);

    stage.change(|room| room.busy = true);
    stage.keys("enter");
    assert_eq!(stage.told(), [Told::Interjected(String::new())]);
    stage.keys("tab");
    assert_eq!(stage.told(), [Told::Queued(String::new())]);

    // Taken away, the field is as empty as before: the Tab key goes on to the next stop.
    stage.change(|room| room.files = 0);
    assert_eq!(stage.at("chat-key:queue"), None);
    stage.keys("enter");
    stage.keys("tab");
    assert_eq!(stage.told(), []);
}

#[gpui_kit::test]
fn in_a_low_window_many_files_and_lines_leave_the_send_key_in_it(cx: &mut TestAppContext) {
    let mut stage = Stage::new(false, true, cx);
    let window = size(px(480.), px(360.));
    stage.visual.simulate_resize(window);
    stage.change(|room| room.files = 1);
    let one = stage.at("chat-files").expect("it is drawn");
    stage.change(|room| room.files = 9);
    let input = stage.input();
    stage.visual.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.set_value("1\n2\n3\n4\n5\n6\n7\n8\n9", window, cx)
        })
    });
    stage.visual.run_until_parked();
    let files = stage.at("chat-files").expect("it is drawn");
    assert!(files.size.height > one.size.height, "more than a row shows");
    assert!(files.top() >= px(0.), "{files:?}");
    let send = stage.at("chat-key:send").expect("it is drawn");
    assert!(send.bottom() <= window.height && send.top() >= files.bottom());
}

#[gpui_kit::test]
fn a_file_is_sent_once_however_often_enter_is_pressed_before_it_is_gone(cx: &mut TestAppContext) {
    let mut stage = Stage::new(false, true, cx);
    let input = stage.input();
    let told = Rc::clone(&stage.told);
    let act = super::input::handing(
        &input,
        true,
        Rc::new(move |words, _, _| told.borrow_mut().push(Told::Sent(words.to_string()))),
    );
    stage.visual.update(|window, cx| {
        act(window, cx);
        act(window, cx);
    });
    assert_eq!(stage.told(), [Told::Sent(String::new())]);
}

#[gpui_kit::test]
fn an_app_that_does_not_listen_meanwhile_gets_the_field_as_it_was(cx: &mut TestAppContext) {
    let mut stage = Stage::new(true, false, cx);
    stage.writes("Ja");
    assert_eq!(stage.at("chat-key:interject"), None);
    assert_eq!(stage.at("chat-key:queue"), None);
    stage.keys("enter");
    assert_eq!(stage.told(), []);
    assert_eq!(stage.written(), "Ja");
}

#[gpui_kit::test]
fn a_waiting_message_comes_back_before_what_is_written_or_goes(cx: &mut TestAppContext) {
    let mut stage = Stage::new(true, true, cx);
    assert_eq!(stage.at("chat-queue"), None, "nothing waits: no list");
    stage.change(|room| {
        room.waiting = vec![
            (7, "Erst".into()),
            (8, "Dann".into()),
            (9, "Zuletzt".into()),
        ];
    });
    let (list, field) = (
        stage.at("chat-queue").expect("it is drawn"),
        stage.at("chat-key:stop").expect("it is drawn"),
    );
    assert!(list.bottom() <= field.top(), "over the field");

    // ⌥↑ takes the last back, before what is written; the cursor stands between the two.
    stage.writes("schon da");
    stage.keys("alt-up");
    assert_eq!(stage.told(), [Told::TakenBack(9)]);
    assert_eq!(stage.written(), "Zuletzt\nschon da");
    stage.writes("!");
    assert_eq!(stage.written(), "Zuletzt!\nschon da");

    // Its key takes any, also into an empty field.
    stage.keys("enter");
    stage.told();
    stage.clicks("chat-take-back:0");
    assert_eq!(stage.told(), [Told::TakenBack(7)]);
    assert_eq!(stage.written(), "Erst");
    stage.clicks("chat-remove:0");
    assert_eq!(stage.told(), [Told::Removed(8)]);
    // The key went with its message: the focus is in the field, not nowhere.
    stage.writes("!");
    assert_eq!(stage.written(), "Erst!");
    assert_eq!(stage.at("chat-queue"), None);
    // None waits any more: ⌥↑ is the field's own again.
    stage.keys("alt-up");
    assert_eq!(stage.told(), []);
}

#[gpui_kit::test]
fn a_waiting_file_without_words_leaves_what_is_written_as_it_is(cx: &mut TestAppContext) {
    let mut stage = Stage::new(true, true, cx);
    stage.change(|room| room.waiting = vec![(1, SharedString::default())]);
    stage.writes("schon da");
    stage.keys("alt-up");
    assert_eq!(stage.told(), [Told::TakenBack(1)]);
    stage.writes("!");
    assert_eq!(stage.written(), "schon da!");
}

#[gpui_kit::test]
fn many_waiting_messages_scroll_and_a_new_one_comes_into_view(cx: &mut TestAppContext) {
    let mut stage = Stage::new(true, true, cx);
    let wait = |count: usize| {
        (0..count)
            .map(|number| (number, SharedString::from(format!("Nachricht {number}"))))
            .collect::<Vec<_>>()
    };
    stage.change(|room| room.waiting = wait(4));
    let four = stage.at("chat-queue").expect("it is drawn");
    stage.change(|room| room.waiting = wait(10));
    // Scrolled to its end by the frame after the one that measured it.
    stage.change(|_| {});
    let ten = stage.at("chat-queue").expect("it is drawn");
    assert_eq!(ten.size.height, four.size.height);
    let last = stage.at("chat-queued:9").expect("it is drawn");
    assert!(ten.top() <= last.top() && last.bottom() <= ten.bottom());
}

#[gpui_kit::test]
fn words_an_app_writes_back_as_it_is_handed_them_stay(cx: &mut TestAppContext) {
    let mut stage = Stage::new(false, true, cx);
    let input = stage.input();
    let act = super::input::handing(
        &input,
        false,
        Rc::new({
            let input = input.clone();
            move |words, window, cx| {
                input.update(cx, |input, cx| input.set_value(words, window, cx));
            }
        }),
    );
    stage.writes("geheim");
    stage.visual.update(|window, cx| act(window, cx));
    assert_eq!(stage.written(), "geheim");
}

/// What the app is told as the sign and the word after it are written.
fn asks(sign: char, word: &str, at: usize) -> Told {
    Told::Asked(Some((sign, word.into(), at)))
}

#[gpui_kit::test]
fn a_command_is_asked_for_as_it_is_written_and_tab_puts_the_lit_one_into_the_field(
    cx: &mut TestAppContext,
) {
    let mut stage = Stage::suggesting(cx);
    stage.writes("/");
    stage.writes("c");
    assert_eq!(stage.told(), [asks('/', "", 0), asks('/', "c", 0)]);
    let (list, field) = (
        stage.at("chat-suggestions").expect("it is open"),
        stage.at("field").expect("it is drawn"),
    );
    assert!(list.bottom() < field.top(), "over the field");
    assert_eq!((list.left(), list.right()), (field.left(), field.right()));

    // ↓ goes to the second, ⇥ puts it in with a space after it, which ends the word.
    stage.keys("down tab");
    assert_eq!(stage.written(), "/compact ");
    assert_eq!(stage.told(), [Told::Suggested(1), Told::Asked(None)]);
    assert_eq!(stage.at("chat-suggestions"), None);
    stage.keys("enter");
    assert_eq!(stage.told(), [Told::Sent("/compact".into())]);
}

#[gpui_kit::test]
fn enter_sends_only_what_needs_nothing_more(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.writes("/c");
    stage.told();
    stage.keys("enter");
    assert!(stage.told().contains(&Told::Sent("/clear".into())));
    assert_eq!(stage.written(), "");

    // The same one with ⇥ only stands in the field; one that expects more does with Enter too.
    stage.writes("/cl");
    stage.keys("tab");
    assert_eq!(stage.written(), "/clear ");
    stage.keys("secondary-a backspace");
    stage.told();
    stage.writes("/com");
    stage.keys("enter");
    assert_eq!(stage.written(), "/compact ");
    assert!(
        !stage
            .told()
            .iter()
            .any(|told| matches!(told, Told::Sent(_)))
    );
}

#[gpui_kit::test]
fn a_click_takes_a_suggestion_and_the_word_goes_on_where_it_says_so(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.writes("/cd");
    // The lit one is "/cd ": its words are a sign again, and the app is asked for what follows it.
    stage.clicks("chat-suggestion:0");
    assert_eq!(stage.written(), "@");
    assert_eq!(stage.told().last(), Some(&asks('@', "", 0)));
    assert!(stage.at("chat-suggestions").is_some());
    // The focus stayed in the field.
    stage.writes("d");
    assert_eq!(stage.written(), "@d");
}

#[gpui_kit::test]
fn a_word_is_replaced_whole_and_the_space_after_it_is_not_doubled(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.writes("sieh @dxyz an");
    stage.keys("left left left left left");
    assert_eq!(stage.told().last(), Some(&asks('@', "dx", 5)));
    stage.keys("tab");
    assert_eq!(stage.written(), "sieh @datei-0 an");
    // The cursor stands after the space: what is written next begins a word of its own.
    stage.writes("dort ");
    assert_eq!(stage.written(), "sieh @datei-0 dort an");
}

#[gpui_kit::test]
fn escape_puts_the_list_away_until_more_is_written(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.writes("/c");
    stage.keys("escape");
    assert_eq!(stage.at("chat-suggestions"), None);
    // Moving the cursor does not bring it back, a letter does; with it away, Enter sends as written.
    stage.keys("left right");
    assert_eq!(stage.at("chat-suggestions"), None);
    stage.writes("o");
    assert!(stage.at("chat-suggestions").is_some());
    stage.keys("escape enter");
    assert!(stage.told().contains(&Told::Sent("/co".into())));
    // Written anew it is not away any more, the same words or not.
    stage.writes("/co");
    assert!(stage.at("chat-suggestions").is_some());
}

#[gpui_kit::test]
fn nothing_found_or_a_word_without_a_sign_leaves_the_keys_to_the_field(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.writes("Hallo");
    assert_eq!(stage.told(), [], "never told of words without a sign");
    stage.keys("enter");
    assert_eq!(stage.told(), [Told::Sent("Hallo".into())]);
    // The app gives nothing for a command further on.
    stage.writes("und /c");
    assert_eq!(stage.told(), [asks('/', "", 4), asks('/', "c", 4)]);
    assert_eq!(stage.at("chat-suggestions"), None);
    stage.keys("enter");
    assert!(stage.told().contains(&Told::Sent("und /c".into())));
}

#[gpui_kit::test]
fn while_work_goes_on_an_open_list_keeps_tab_and_enter_from_the_queue(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.change(|room| room.busy = true);
    stage.writes("/co");
    stage.told();
    stage.keys("tab");
    assert_eq!(stage.written(), "/compact ");
    stage.keys("tab");
    assert!(stage.told().contains(&Told::Queued("/compact".into())));
    // One that needs nothing more goes into the work, as Enter would send it there.
    stage.writes("/cl");
    stage.keys("enter");
    assert!(stage.told().contains(&Told::Interjected("/clear".into())));
}

#[gpui_kit::test]
fn a_long_list_scrolls_with_its_light_and_keeps_to_eight_rows(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.writes("@");
    let list = stage.at("chat-suggestions").expect("it is open");
    assert!(list.size.height <= px(8. * 30. + 12.), "{list:?}");
    let shows = |stage: &mut Stage, row: &'static str| {
        stage.change(|_| {});
        let row = stage.at(row).expect("it is drawn");
        list.top() <= row.top() && row.bottom() <= list.bottom()
    };
    assert!(shows(&mut stage, "chat-suggestion:0"));
    // ↑ from the first goes round to the last.
    stage.keys("up");
    assert!(shows(&mut stage, "chat-suggestion:39"));
    assert!(!shows(&mut stage, "chat-suggestion:0"));
    stage.keys("down");
    assert!(shows(&mut stage, "chat-suggestion:0"));
}

#[gpui_kit::test]
fn a_press_beside_the_list_puts_it_away_and_a_lost_focus_does_too(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.writes("/c");
    let list = stage.at("chat-suggestions").expect("it is open");
    let beside = list.origin + gpui_kit::point(px(20.), px(-60.));
    stage.visual.simulate_click(beside, Modifiers::none());
    stage.visual.run_until_parked();
    assert_eq!(stage.at("chat-suggestions"), None);
    stage.writes("o");
    assert!(stage.at("chat-suggestions").is_some());
    stage.visual.update(|window, cx| window.blur(cx));
    stage.change(|_| {});
    assert_eq!(stage.at("chat-suggestions"), None);
}

#[gpui_kit::test]
fn what_is_still_expected_stands_after_the_cursor_at_the_end(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.change(|room| room.hint = "<Name>".into());
    stage.writes("/rename ");
    let hint = stage.at("chat-hint").expect("it is drawn");
    let field = stage.at("field").expect("it is drawn");
    assert!(field.left() < hint.left() && hint.right() < field.right());
    assert!(field.top() < hint.top() && hint.bottom() < field.bottom());
    stage.writes("a");
    let after = stage.at("chat-hint").expect("it is drawn");
    assert!(hint.left() < after.left(), "it goes with the cursor");
    // Words follow the cursor: it would lie over them.
    stage.keys("left");
    assert_eq!(stage.at("chat-hint"), None);
}

#[gpui_kit::test]
fn a_draft_given_back_to_the_field_asks_at_once(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    let draft = stage.visual.update(|window, cx| {
        let draft = cx.new(|cx| {
            let mut draft = ChatInput::state("Nachricht schreiben", window, cx);
            draft.insert("/co", window, cx);
            draft
        });
        draft.focus_handle(cx).focus(window, cx);
        draft
    });
    stage.change(|room| room.input = draft);
    assert_eq!(stage.told(), [asks('/', "co", 0)]);
    assert!(stage.at("chat-suggestions").is_some());
}

#[gpui_kit::test]
fn what_ends_the_word_without_being_of_it_stays(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.writes("(@d), dann");
    stage.keys("left left left left left left left");
    stage.keys("tab");
    assert_eq!(stage.written(), "(@datei-0), dann");
}

#[gpui_kit::test]
fn while_the_app_still_looks_the_list_stays_and_takes_nothing(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.writes("@d");
    stage.change(|room| room.looking = true);
    stage.writes("a");
    stage.told();
    assert!(
        stage.at("chat-suggestions").is_some(),
        "it does not flicker"
    );
    stage.keys("enter tab");
    assert_eq!(stage.told(), [], "neither taken nor sent");
    assert_eq!(stage.written(), "@da");
    // The answer is there: Enter takes the first.
    stage.change(|room| {
        room.looking = false;
        room.found_for = Some(ChatAsk {
            sign: '@',
            word: "da".into(),
            at: 0,
        });
    });
    stage.keys("enter");
    assert_eq!(stage.written(), "@datei-0 ");

    // Found for another word, it says nothing here: no list, and Enter sends.
    stage.change(|room| room.looking = true);
    stage.writes("@d");
    assert_eq!(stage.at("chat-suggestions"), None);
    stage.told();
    stage.keys("enter");
    assert!(stage.told().contains(&Told::Sent("@datei-0 @d".into())));
}

#[gpui_kit::test]
fn another_field_or_one_that_cannot_be_written_in_asks_for_nothing_more(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.writes("/c");
    stage.told();
    stage.change(|room| room.disabled = true);
    assert_eq!(stage.told(), [Told::Asked(None)]);
    assert_eq!(stage.at("chat-suggestions"), None);
    stage.change(|room| room.disabled = false);
    assert_eq!(stage.told(), [asks('/', "c", 0)]);

    let empty = stage
        .visual
        .update(|window, cx| cx.new(|cx| ChatInput::state("Nachricht schreiben", window, cx)));
    stage.change(|room| room.input = empty);
    assert_eq!(stage.told(), [Told::Asked(None)]);
}

#[gpui_kit::test]
fn the_arrows_bring_earlier_messages_back_and_then_the_draft(cx: &mut TestAppContext) {
    let mut stage = Stage::new(false, false, cx);
    stage.change(|room| room.history = Rc::new(RefCell::new(History::of(&["eins", "zwei\ndrei"]))));
    stage.writes("Entwurf");
    stage.keys("up");
    assert_eq!(stage.written(), "zwei\ndrei");
    // The cursor stands at its end, in its second row: the first ↑ goes to the row over it.
    stage.keys("up");
    assert_eq!(stage.written(), "zwei\ndrei");
    stage.keys("up");
    assert_eq!(stage.written(), "eins");
    // Before the first there is nothing: the field keeps what it shows.
    stage.keys("up up");
    assert_eq!(stage.written(), "eins");
    stage.keys("down");
    assert_eq!(stage.written(), "zwei\ndrei");
    stage.keys("down");
    assert_eq!(stage.written(), "Entwurf");
    stage.keys("down");
    assert_eq!(stage.written(), "Entwurf");
}

#[gpui_kit::test]
fn a_line_broken_into_rows_is_gone_through_before_an_earlier_message_comes(
    cx: &mut TestAppContext,
) {
    let mut stage = Stage::new(false, false, cx);
    stage.change(|room| room.history = Rc::new(RefCell::new(History::of(&["eins"]))));
    let long = "lang ".repeat(30);
    stage.writes(&long);
    stage.keys("up");
    assert_eq!(stage.written(), long, "it stands in its last row");
    stage.keys("shift-up");
    assert_eq!(stage.written(), long, "⇧↑ selects");
    stage.keys("up up up up up up");
    assert_eq!(stage.written(), "eins");
}

#[gpui_kit::test]
fn an_open_list_keeps_the_arrows_from_the_earlier_messages(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.change(|room| room.history = Rc::new(RefCell::new(History::of(&["eins"]))));
    stage.writes("/c");
    stage.keys("up");
    assert_eq!(stage.written(), "/c");
    stage.keys("escape up");
    assert_eq!(stage.written(), "eins");
}

#[gpui_kit::test]
fn an_earlier_message_that_asks_for_something_opens_no_list(cx: &mut TestAppContext) {
    let mut stage = Stage::suggesting(cx);
    stage.change(|room| room.history = Rc::new(RefCell::new(History::of(&["eins", "/c"]))));
    stage.keys("up");
    assert_eq!(stage.written(), "/c");
    assert_eq!(stage.at("chat-suggestions"), None);
    stage.keys("up");
    assert_eq!(stage.written(), "eins", "no list kept the arrow");
    stage.keys("down enter");
    assert!(stage.told().contains(&Told::Sent("/c".into())), "as it was");
    // Written on, it asks as any word does.
    stage.change(|room| room.history = Rc::new(RefCell::new(History::of(&["/c"]))));
    stage.keys("up");
    stage.writes("o");
    assert!(stage.at("chat-suggestions").is_some());
}

#[gpui_kit::test]
fn files_pasted_or_let_go_over_the_field_are_the_apps_and_words_are_pasted(
    cx: &mut TestAppContext,
) {
    let mut stage = Stage::new(false, false, cx);
    let paths = || ExternalPaths(["/tmp/a.png".into()].into_iter().collect());
    let given = Told::Given(vec![ChatFile::Path("/tmp/a.png".into())]);
    let name = ClipboardEntry::String(ClipboardString::new("a.png".to_owned()));
    let copied = ClipboardItem {
        entries: vec![ClipboardEntry::ExternalPaths(paths()), name],
    };
    stage.visual.update(|_, cx| cx.write_to_clipboard(copied));
    stage.keys("secondary-v");
    assert_eq!(
        (stage.told(), stage.written()),
        (vec![given.clone()], String::new())
    );
    let words = ClipboardItem::new_string("Worte".to_owned());
    stage.visual.update(|_, cx| cx.write_to_clipboard(words));
    stage.keys("secondary-v");
    assert_eq!(
        (stage.told(), stage.written()),
        (vec![], "Worte".to_owned())
    );

    let over = stage.at("chat-well").expect("it is drawn").center();
    for event in [
        FileDropEvent::Entered {
            position: over,
            paths: paths(),
        },
        FileDropEvent::Submit { position: over },
    ] {
        stage.visual.simulate_event(event);
        stage.visual.run_until_parked();
    }
    assert_eq!(stage.told(), [given]);
}

/// A conversation in a wide window: a day's name between the messages.
struct Talk(Rc<RefCell<Vec<Bounds<Pixels>>>>);

/// How wide its lines are at most, px.
const READING: f32 = 300.;

impl Render for Talk {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let places = Rc::clone(&self.0);
        let sought = Sought::new("ab")
            .current(2)
            .on_place(move |place, _, _| places.borrow_mut().push(place));
        let answer = "**a**b\n\n```rs\nlet x = 1;\nlet ab = ab;\n```";
        let log = ChatLog::new("log", "Verlauf")
            .reading_width(READING)
            .messages([ChatMessage::mine("mine", "Du", "**kein** Markdown").plain()])
            .entry(
                div()
                    .debug_selector(|| "day".into())
                    .w_full()
                    .child("Heute"),
            )
            .entry(
                ChatMessage::theirs("theirs", "Aurora", answer)
                    .unnamed()
                    .found(sought),
            );
        div()
            .size_full()
            .child(div().debug_selector(|| "talk".into()).child(log))
    }
}

#[gpui_kit::test]
fn a_log_holds_any_entry_no_wider_than_it_reads_and_tells_where_a_place_is(
    cx: &mut TestAppContext,
) {
    let places: Rc<RefCell<Vec<Bounds<Pixels>>>> = Rc::default();
    let kept = Rc::clone(&places);
    let window = cx
        .update(|cx| {
            gpui_kit::init(cx);
            crate::parts::words_at_own_size(cx);
            crate::theme::install(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Talk(kept))
            })
        })
        .opened(cx)
        .0;
    let mut visual = VisualTestContext::from_window(window, cx);
    visual.run_until_parked();
    let talk = visual.debug_bounds("talk").expect("it is drawn");
    let day = visual.debug_bounds("day").expect("it is drawn");
    assert!(talk.size.width > px(READING), "{talk:?}");
    assert_eq!(day.size.width, px(READING));
    assert_eq!(day.center().x, talk.center().x, "in the middle");
    // "ab" stands once in the words and twice in the code: the third is the code's second line's second.
    let place = places.borrow().last().copied().expect("it was told");
    let code = visual.debug_bounds("code-lines").expect("it is drawn");
    assert!(code.contains(&place.center()), "{place:?} {code:?}");
    assert!(
        place.top() > code.center().y - place.size.height,
        "{place:?}"
    );
    assert!(place.size.width > px(0.) && place.size.width < code.size.width / 2.);
}
