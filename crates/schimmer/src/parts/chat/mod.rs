//! A conversation: its messages and the field a new one is written in (F10).
//!
//! A message ([`ChatMessage`]) is Markdown ([`super::Markdown`]) — with code blocks and links — from one of two sides:
//! the reader's own stand at the right in a well, the other side's (a person, a voice, an assistant) at the left on the
//! slab, under the name of who wrote them. An answer that is still being written shows three dots after what has come
//! so far; the app hands the words in as they come and draws again. Files go with a message as
//! [`ChatAttachment`]s: a small well with a sign or a picture, the file's name and a word about it, that opens and,
//! while it waits in the field, can be taken away again.
//!
//! The field ([`ChatInput`]) grows with what is written in it up to [`INPUT_ROWS`] lines and then scrolls: Enter sends,
//! ⇧Enter breaks the line. While an answer is being written its send key becomes a stop key; an app that listens then
//! too ([`ChatInput::on_interject`], [`ChatInput::on_queue`]) gets keys beside it as soon as something is written:
//! Enter hands the words to the work under way, ⇥ puts them in a queue for after it, which stands over the field
//! ([`ChatQueued`]). While a word is written that begins with a sign of the app's — `/`, `@` —, a list over the field
//! offers what the app finds for it ([`ChatInput::suggest_for`], [`ChatSuggestion`]). ↑ in its first row and ↓ in its
//! last bring earlier messages back ([`ChatInput::on_earlier`]), and files pasted or dragged over it are the app's
//! ([`ChatInput::on_files`]).
//!
//! The history is a [`super::ScrollArea`] that follows its end ([`super::ScrollArea::follow_end`]), holding the
//! messages in a [`ChatLog`], which tells a screen reader what the app gives it to say ([`ChatLog::announce`]) — an
//! answer once it is whole, not every word of it. Between the messages stands whatever else belongs there
//! ([`ChatLog::entry`]): the steps of the work ([`super::WorkSteps`]), the dots of an answer to come ([`ChatWriting`]).
//! What is looked for is marked in the messages ([`ChatMessage::found`]).
//!
//! A conversation of hundreds of messages or more is a [`ChatHistory`] instead of the area and the log: it scrolls
//! itself, draws only the entries in sight, and keeps the reader at what they read whatever comes, goes or folds above
//! it ([`ChatPlace`]). In both, the text of all messages is one to choose from: a drag goes over as many as one likes,
//! and ⌘C copies them as they are read. Where the app has other text to choose, it puts it in a
//! [`super::Selectable`].

mod attachment;
mod files;
mod hint;
mod history;
mod input;
mod message;
mod queue;
mod recall;
mod suggest;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::{App, ElementId, ScrollHandle, Window};

pub use attachment::ChatAttachment;
pub use files::ChatFile;
pub use history::{ChatHistory, ChatPlace, ChatSpot};
pub use input::{ChatInput, INPUT_ROWS};
pub use message::{ChatLog, ChatMessage, ChatWriting};
pub use queue::ChatQueued;
pub use suggest::{ChatAsk, ChatSuggestion};

/// The room between a message's name, words, files and what stands under it, and between files, px.
const PIECE_GAP: f32 = 6.;

type Act = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a list over the field keeps from frame to frame: where it is scrolled, and how many it held when last drawn.
#[derive(Default)]
struct Kept {
    scroll: ScrollHandle,
    count: usize,
}

/// Where the list `id` of `count` things over the field is scrolled: one more comes into view, below the others.
fn scrolled_to_newest(
    id: &ElementId,
    count: usize,
    window: &mut Window,
    cx: &mut App,
) -> ScrollHandle {
    let kept = window.use_keyed_state((id.clone(), "kept"), cx, |_, _| Kept::default());
    kept.update(cx, |kept, _| {
        if count > kept.count {
            kept.scroll.scroll_to_bottom();
        }
        kept.count = count;
        kept.scroll.clone()
    })
}
