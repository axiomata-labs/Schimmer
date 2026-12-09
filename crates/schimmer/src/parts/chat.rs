//! A conversation: its messages and the field a new one is written in (F10).
//!
//! A message ([`ChatMessage`]) is Markdown ([`super::Markdown`]) — with code blocks and links — from one of two sides:
//! the reader's own stand at the right in a well, the other side's (a person, a voice, an assistant) at the left on the
//! slab, under the name of who wrote them. An answer that is still being written shows three dots after what has come
//! so far; the app hands the words in as they come and draws again. Files go with a message as
//! [`ChatAttachment`]s: a small well with a sign or a picture, the file's name and a word about it, that opens and,
//! while it waits in the field, can be taken away again.
//!
//! The field ([`ChatInput`]) grows with what is written in it up to [`INPUT_ROWS`] lines and then scrolls: Enter
//! sends, ⇧Enter breaks the line. While an answer is being written its send key becomes a stop key. The history is
//! a [`super::ScrollArea`] that follows its end ([`super::ScrollArea::follow_end`]), holding the messages in a
//! [`ChatLog`], which tells a screen reader what the app gives it to say ([`ChatLog::announce`]) — an answer once it
//! is whole, not every word of it.

use std::cell::{Cell, RefCell};
use std::f32::consts::TAU;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::input::{Enter, InputEvent, Textarea, TextareaState};
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::{Icon, Sizable as _, ThemeStyled as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::field::inked;
use super::{
    DISABLED, HOVER_VEIL, Inert as _, Key, LABEL_LINE, Markdown, Tip, bounds, focus_of, grown,
};
use crate::ring::KeyedRing as _;
use crate::shell::{Palette, hold_still};

/// The most lines the field grows to before it scrolls.
pub const INPUT_ROWS: usize = 8;
/// The room between one message and the next, px.
const MESSAGE_GAP: f32 = 18.;
/// The room between a message's name, words, files and what stands under it, and between files, px.
const PIECE_GAP: f32 = 6.;
/// How much of the log's width the reader's own message takes at most.
const MINE_WIDTH: f32 = 0.8;
/// The room inside the well of the reader's own message, and its corner, px.
const BUBBLE_PAD_X: f32 = 14.;
const BUBBLE_PAD_Y: f32 = 10.;
const BUBBLE_CORNER: f32 = 18.;
/// The dots of an answer being written: their side, the room between them, how long one wave takes, and how faint
/// a dot is at its least and while nothing moves.
const DOT: f32 = 6.;
const DOT_GAP: f32 = 4.;
/// The height the dots stand in: a line of small words, so the message does not jump when the first words come.
const DOTS_HEIGHT: f32 = 18.;
const DOTS: usize = 3;
const WAVE: Duration = Duration::from_millis(1200);
const DOT_LEAST: f32 = 0.25;
const DOT_STILL: f32 = 0.5;
/// A file's well: its height, the room inside it, its corner, its widest, and the side and corner of its sign or
/// picture, px.
const FILE_HEIGHT: f32 = 44.;
const FILE_PAD: f32 = 8.;
const FILE_CORNER: f32 = 12.;
const FILE_WIDEST: f32 = 260.;
const FILE_SIGN: f32 = 28.;
const FILE_SIGN_CORNER: f32 = 6.;
/// The side of the × that takes a file out of the field, px.
const REMOVE: f32 = 20.;
/// The field's corner, the room inside it and between its pieces, px.
const INPUT_CORNER: f32 = 20.;
const INPUT_INSET: f32 = 4.;
const INPUT_GAP: f32 = 4.;

type Act = Rc<dyn Fn(&mut Window, &mut App)>;
type Sent = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;
type Opened = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Which side of the conversation a message is from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Mine,
    Theirs,
}

/// A message of a conversation.
#[derive(IntoElement)]
pub struct ChatMessage {
    id: ElementId,
    side: Side,
    who: SharedString,
    source: SharedString,
    writing: Option<SharedString>,
    files: Vec<ChatAttachment>,
    under: Option<AnyElement>,
    copy: Option<(SharedString, SharedString)>,
    open: Option<Opened>,
}

impl ChatMessage {
    /// A message the reader wrote, its words `source` in Markdown; `who` names its writer for a screen reader ("Du").
    pub fn mine(
        id: impl Into<ElementId>,
        who: impl Into<SharedString>,
        source: impl Into<SharedString>,
    ) -> Self {
        Self::new(id, Side::Mine, who, source)
    }

    /// A message from the other side — a person, a voice, an assistant — written by `who`, whose name stands over it.
    pub fn theirs(
        id: impl Into<ElementId>,
        who: impl Into<SharedString>,
        source: impl Into<SharedString>,
    ) -> Self {
        Self::new(id, Side::Theirs, who, source)
    }

    fn new(
        id: impl Into<ElementId>,
        side: Side,
        who: impl Into<SharedString>,
        source: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            side,
            who: who.into(),
            source: source.into(),
            writing: None,
            files: Vec::new(),
            under: None,
            copy: None,
            open: None,
        }
    }

    /// It is still being written: three dots follow what has come so far, named `name` for a screen reader
    /// ("Schreibt"). The app hands in the words as they come and draws again; while none have come, the dots stand
    /// alone.
    pub fn writing(mut self, name: impl Into<SharedString>) -> Self {
        self.writing = Some(name.into());
        self
    }

    /// A file that goes with it, under its words.
    pub fn attachment(mut self, file: ChatAttachment) -> Self {
        self.files.push(file);
        self
    }

    /// What stands under it: when it was written, keys to copy it or ask again.
    pub fn under(mut self, under: impl IntoElement) -> Self {
        self.under = Some(under.into_any_element());
        self
    }

    /// Its code blocks get a key that copies them, named `name` ("Kopieren") and `done` after ("Kopiert").
    pub fn copy(mut self, name: impl Into<SharedString>, done: impl Into<SharedString>) -> Self {
        self.copy = Some((name.into(), done.into()));
        self
    }

    /// How a link's address in it is opened, in place of the system's browser.
    pub fn on_link(mut self, open: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.open = Some(Rc::new(open));
        self
    }
}

impl RenderOnce for ChatMessage {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let mine = self.side == Side::Mine;
        let words = (!self.source.is_empty()).then(|| {
            Markdown::new((self.id.clone(), "words"), self.source)
                .when_some(self.copy, |words, (name, done)| words.copy(name, done))
                .when_some(self.open, |words, open| {
                    words.on_link(move |address, window, cx| open(address, window, cx))
                })
        });
        let dots = self
            .writing
            .map(|name| Writing::new((self.id.clone(), "writing"), name));
        let files = (!self.files.is_empty()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap(grown(PIECE_GAP))
                .when(mine, |files| files.justify_end())
                .children(self.files)
        });
        let body = div()
            .flex()
            .flex_col()
            .gap(grown(PIECE_GAP))
            .min_w_0()
            .children(words)
            .children(dots);
        let body = if mine {
            body.max_w(relative(MINE_WIDTH))
                .px(grown(BUBBLE_PAD_X))
                .py(grown(BUBBLE_PAD_Y))
                .rounded(grown(BUBBLE_CORNER))
                .bg(palette.well)
        } else {
            body.w_full()
        };
        div()
            .id(self.id)
            .role(Role::Article)
            .aria_label(self.who.clone())
            .flex()
            .flex_col()
            .gap(grown(PIECE_GAP))
            .w_full()
            .map(|message| {
                if mine {
                    message.items_end()
                } else {
                    message.items_start()
                }
            })
            .text_color(palette.ink)
            .when(!mine, |message| {
                message.child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.quiet)
                        .child(self.who),
                )
            })
            .child(body)
            .children(files)
            .children(self.under)
    }
}

/// How bright dot `index` of the dots is `delta` of the way through a wave: each rises and falls in turn.
fn dot_brightness(delta: f32, index: usize) -> f32 {
    let phase = delta - index as f32 / DOTS as f32;
    let rise = 0.5 - 0.5 * (TAU * phase).cos();
    DOT_LEAST + (1. - DOT_LEAST) * rise
}

/// Three dots that rise and fall in turn: an answer being written. Still under reduced motion.
#[derive(IntoElement)]
struct Writing {
    id: ElementId,
    name: SharedString,
}

impl Writing {
    fn new(id: impl Into<ElementId>, name: SharedString) -> Self {
        Self {
            id: id.into(),
            name,
        }
    }
}

impl RenderOnce for Writing {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let still = cx.reduce_motion();
        div()
            .id(self.id.clone())
            .role(Role::ProgressIndicator)
            .aria_label(self.name)
            .flex()
            .items_center()
            .gap(grown(DOT_GAP))
            .h(grown(DOTS_HEIGHT))
            .children((0..DOTS).map(|index| {
                let dot = div().size(grown(DOT)).rounded_full().bg(palette.quiet);
                if still {
                    dot.opacity(DOT_STILL).into_any_element()
                } else {
                    dot.with_animation(
                        (self.id.clone(), SharedString::from(format!("dot-{index}"))),
                        Animation::new(WAVE).repeat(),
                        move |dot, delta| dot.opacity(dot_brightness(delta, index)),
                    )
                    .into_any_element()
                }
            }))
    }
}

/// A file that goes with a message, or waits in the field to be sent with one: a small well with a sign or a
/// picture, the file's name and a word about it ("PDF, 2,4 MB"). Its id is its own in the whole window — a file's
/// name alone is not, where the same file is sent twice: give it the message's id with it.
#[derive(IntoElement)]
pub struct ChatAttachment {
    id: ElementId,
    name: SharedString,
    detail: Option<SharedString>,
    icon: IconName,
    picture: Option<ImageSource>,
    open: Option<Act>,
    remove: Option<(SharedString, Act)>,
}

impl ChatAttachment {
    /// The file `name`.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            detail: None,
            icon: IconName::File,
            picture: None,
            open: None,
            remove: None,
        }
    }

    /// A word about it under its name: its kind, its size.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Its sign, in place of a file's.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = icon;
        self
    }

    /// A small picture of it in place of its sign: for a picture, its own.
    pub fn picture(mut self, picture: impl Into<ImageSource>) -> Self {
        self.picture = Some(picture.into());
        self
    }

    /// Called on a click, Enter or Space: it opens.
    pub fn on_open(mut self, open: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.open = Some(Rc::new(open));
        self
    }

    /// A × that takes it away, named `name` for a screen reader and in its tooltip ("Anhang entfernen"): while it
    /// waits in the field.
    pub fn on_remove(
        mut self,
        name: impl Into<SharedString>,
        remove: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.remove = Some((name.into(), Rc::new(remove)));
        self
    }
}

impl RenderOnce for ChatAttachment {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let sign = match self.picture {
            Some(picture) => img(picture)
                .size(grown(FILE_SIGN))
                .rounded(grown(FILE_SIGN_CORNER))
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(grown(FILE_SIGN))
                .child(Icon::new(self.icon).text_color(palette.quiet))
                .into_any_element(),
        };
        let words = div()
            .flex()
            .flex_col()
            .min_w_0()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(relative(LABEL_LINE))
                    .truncate()
                    .child(self.name.clone()),
            )
            .children(self.detail.map(|detail| {
                div()
                    .text_xs()
                    .text_color(palette.quiet)
                    .line_height(relative(LABEL_LINE))
                    .truncate()
                    .child(super::words((self.id.clone(), "detail"), detail))
            }));
        let content = div()
            .flex()
            .items_center()
            .gap(grown(FILE_PAD))
            .min_w_0()
            .h_full()
            .pl(grown(FILE_PAD))
            .pr(grown(if self.remove.is_some() { 0. } else { FILE_PAD }))
            .rounded(grown(FILE_CORNER))
            .child(sign)
            .child(words);
        let content = match self.open {
            // One that opens is a stop for the Tab key, and its click is its own.
            Some(open) => {
                let focus = focus_of(&self.id, window, cx);
                let focused = focus.is_focused(window);
                BaseButton::new(self.id.clone())
                    .track_focus(&focus)
                    .accessibility_label(self.name.clone())
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        open(window, cx);
                    })
                    .cursor_pointer()
                    .min_w_0()
                    .h_full()
                    .rounded(grown(FILE_CORNER))
                    .hover(move |style| style.bg(palette.ink.opacity(HOVER_VEIL)))
                    .keyed_ring(focused, window, cx)
                    .child(content)
                    .into_any_element()
            }
            None => content.into_any_element(),
        };
        let remove = self.remove.map(|(name, remove)| {
            let id = ElementId::from((self.id.clone(), "remove"));
            let focus = focus_of(&id, window, cx);
            let focused = focus.is_focused(window);
            let ink = palette.ink;
            BaseButton::new(id)
                .track_focus(&focus)
                .accessibility_label(name.clone())
                .tooltip(move |window, cx| Tip::new(name.clone()).build(window, cx))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    remove(window, cx);
                })
                .cursor_pointer()
                .hover(move |style| style.bg(ink.opacity(HOVER_VEIL)))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(grown(REMOVE))
                .mr(grown(FILE_PAD))
                .rounded_full()
                .keyed_ring(focused, window, cx)
                .child(Icon::new(IconName::Close).xsmall())
        });
        div()
            .flex()
            .items_center()
            .max_w(grown(FILE_WIDEST))
            .h(grown(FILE_HEIGHT))
            .rounded(grown(FILE_CORNER))
            .bg(palette.well)
            .text_color(palette.ink)
            .child(content)
            .children(remove)
    }
}

/// The messages of a conversation, one under the other, as a log a screen reader knows; a short conversation stands at
/// the bottom. It does not scroll by itself: it stands in a [`super::ScrollArea`] that follows its end.
#[derive(IntoElement)]
pub struct ChatLog {
    id: ElementId,
    name: SharedString,
    messages: Vec<ChatMessage>,
    announce: Option<SharedString>,
}

impl ChatLog {
    /// A log named `name` for a screen reader ("Verlauf").
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            messages: Vec::new(),
            announce: None,
        }
    }

    /// Its messages, oldest first.
    pub fn messages(mut self, messages: impl IntoIterator<Item = ChatMessage>) -> Self {
        self.messages.extend(messages);
        self
    }

    /// What a screen reader says now, without moving the reader: an answer once it is whole ("Aurora: …"), not every
    /// word as it comes. Said again whenever it changes.
    pub fn announce(mut self, said: impl Into<SharedString>) -> Self {
        self.announce = Some(said.into());
        self
    }
}

impl RenderOnce for ChatLog {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .id(self.id.clone())
            .role(Role::Log)
            .aria_label(self.name)
            .flex()
            .flex_col()
            // A short conversation stands at the bottom, by the field, as a long one does.
            .justify_end()
            .gap(grown(MESSAGE_GAP))
            .w_full()
            .min_h_full()
            .children(self.messages)
            .children(self.announce.map(|said| {
                LiveRegion::new((self.id, "said"), said)
                    .absolute()
                    .size_0()
                    .overflow_hidden()
            }))
    }
}

/// What the field asks of its owner when Enter or its key sends, kept from frame to frame with the subscription to
/// its Enter; each frame hands it the field's answer anew.
struct Sending {
    send: Rc<RefCell<Option<Act>>>,
    empty: Rc<Cell<bool>>,
    _subscription: Subscription,
}

/// What is written in a field, as it is sent: without the room round it, and nothing where there is only room.
fn to_send(written: &str) -> Option<SharedString> {
    let words = written.trim();
    (!words.is_empty()).then(|| SharedString::from(words.to_owned()))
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
    attach: Option<(SharedString, Act)>,
    files: Vec<ChatAttachment>,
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
            attach: None,
            files: Vec::new(),
        }
    }

    /// Whether an answer is being written: the send key becomes the stop key, and Enter keeps what is written until
    /// the answer is done.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// Whether it cannot be written in.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with what was written — without the room round it, never empty — when Enter or the key sends it; the
    /// field is emptied after.
    pub fn on_send(mut self, send: impl Fn(SharedString, &mut Window, &mut App) + 'static) -> Self {
        self.on_send = Some(Rc::new(send));
        self
    }

    /// Called when the stop key is pressed while an answer is being written.
    pub fn on_stop(mut self, stop: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(stop));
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

    /// A file waiting to be sent with the message, over the field; give it [`ChatAttachment::on_remove`].
    pub fn attachment(mut self, file: ChatAttachment) -> Self {
        self.files.push(file);
        self
    }
}

impl RenderOnce for ChatInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state = self.state.clone();
        // Kept per state: a field handed another state (one per conversation) listens to that one.
        let kept = ElementId::from((
            self.id.clone(),
            SharedString::from(format!("sending-{}", state.entity_id())),
        ));
        let sending = window.use_keyed_state(kept, cx, |window, cx| {
            let send: Rc<RefCell<Option<Act>>> = Rc::default();
            let empty = Rc::new(Cell::new(true));
            let (asked, was_empty) = (Rc::clone(&send), Rc::clone(&empty));
            let subscription = cx.subscribe_in(
                &state,
                window,
                move |_, input, event: &InputEvent, window, cx| match event {
                    // ⇧Enter has broken the line already; it sends nothing.
                    InputEvent::PressEnter { shift: false, .. } => {
                        let send = asked.borrow().clone();
                        if let Some(send) = send {
                            send(window, cx);
                        }
                    }
                    // The key can only be pressed while something is written: drawn again when that changes.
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
                send,
                empty,
                _subscription: subscription,
            }
        });
        let usable = !self.disabled;
        let busy = self.busy;
        let send: Option<Act> = self.on_send.filter(|_| usable && !busy).map(|on_send| {
            let state = state.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                let Some(words) = to_send(&state.read(cx).value()) else {
                    return;
                };
                on_send(words, window, cx);
                state.update(cx, |state, cx| state.set_value("", window, cx));
                // Sent by the key, the focus goes back to the field: the next message is written straight away.
                state.focus_handle(cx).focus(window, cx);
            }) as Act
        });
        let sending = sending.read(cx);
        *sending.send.borrow_mut() = send.clone();
        // Emptied by the app or by a send (`set_value` tells no change), the field is read here too, so the next
        // change is measured against what is drawn.
        let empty = to_send(&state.read(cx).value()).is_none();
        sending.empty.set(empty);
        let focused = state.focus_handle(cx).is_focused(window);
        let key = if busy {
            let stop = self.on_stop;
            Key::icon_only((self.id.clone(), "stop"), IconName::Square, self.stop_name)
                .disabled(!usable || stop.is_none())
                .when_some(stop, |key, stop| {
                    let field = state.clone();
                    key.on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        stop(window, cx);
                        // The stop key goes once the answer stops: the focus goes back to the field, not nowhere.
                        field.focus_handle(cx).focus(window, cx);
                    })
                })
        } else {
            Key::icon_only((self.id.clone(), "send"), IconName::ArrowUp, self.send_name)
                .primary()
                .disabled(send.is_none() || empty)
                .when_some(send, |key, send| {
                    key.on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        send(window, cx);
                    })
                })
        };
        let field = state.clone();
        let attach = self.attach.map(|(name, attach)| {
            Key::icon_only((self.id.clone(), "attach"), IconName::Plus, name)
                .quiet()
                .disabled(!usable)
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    field.focus_handle(cx).focus(window, cx);
                    attach(window, cx);
                })
        });
        let files = (!self.files.is_empty()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .gap(grown(PIECE_GAP))
                .p(grown(INPUT_INSET))
                .children(self.files)
        });
        div()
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
            .when(!usable, |field| {
                field.inert().cursor_not_allowed().opacity(DISABLED)
            })
            .when(focused, |field| field.focus_ring_style(window, cx))
            // gpui-base hands a sending Enter on to what holds the field; it is the field's alone, so a dialog or a
            // form round it does not confirm too.
            .on_action(|_: &Enter, _, _| {})
            // Words are selected by dragging: in a float, that must not move the window.
            .on_mouse_down(MouseButton::Left, |_, _, cx| hold_still(cx))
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
                            .child(inked(&self.state, palette))
                            .child(
                                Textarea::new(&self.state)
                                    .appearance(false)
                                    .disabled(self.disabled)
                                    .aria_label(self.name),
                            ),
                    )
                    .child(key),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{DOT_LEAST, DOTS, dot_brightness, to_send};

    #[test]
    fn what_is_sent_is_the_words_without_the_room_round_them_and_nothing_is_never_sent() {
        assert_eq!(to_send("  Hallo\n").as_deref(), Some("Hallo"));
        assert_eq!(to_send("Zwei\nZeilen").as_deref(), Some("Zwei\nZeilen"));
        assert_eq!(to_send(""), None);
        assert_eq!(to_send(" \n\t "), None);
    }

    #[test]
    fn the_dots_rise_in_turn_and_stay_between_their_least_and_full() {
        for index in 0..DOTS {
            let top = index as f32 / DOTS as f32 + 0.5;
            assert!(
                (dot_brightness(top, index) - 1.).abs() < 1e-5,
                "dot {index} is full at its top"
            );
            let bottom = index as f32 / DOTS as f32;
            assert!((dot_brightness(bottom, index) - DOT_LEAST).abs() < 1e-5);
        }
        for step in 0..=20 {
            let brightness = dot_brightness(step as f32 / 20., 1);
            assert!((DOT_LEAST..=1.).contains(&brightness));
        }
    }
}
