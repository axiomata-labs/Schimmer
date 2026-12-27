//! A conversation's messages ([`ChatMessage`]) and the log they stand in ([`ChatLog`]).

use std::f32::consts::TAU;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{ChatAttachment, PIECE_GAP};
use crate::parts::code_picture::CodePictures;
use crate::parts::markdown::LeadingCode;
use crate::parts::selecting::{Ground, Piece, area};
use crate::parts::sought::marked_words;
use crate::parts::{CodePicture, Markdown, Sought, grown, reading};
use crate::shell::Palette;

/// The room between one message and the next, px.
pub(super) const MESSAGE_GAP: f32 = 18.;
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
    leading: Option<LeadingCode>,
    pictures: Option<CodePictures>,
    named: bool,
    plain: bool,
    sought: Option<Sought>,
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
            leading: None,
            pictures: None,
            named: true,
            plain: false,
            sought: None,
        }
    }

    /// Without the name over it: the second and third answer of one turn. A screen reader still hears whose it is.
    pub fn unnamed(mut self) -> Self {
        self.named = false;
        self
    }

    /// Its words as they were typed, stars and hashes and line ends and all: they are no Markdown.
    pub fn plain(mut self) -> Self {
        self.plain = true;
        self
    }

    /// Marks what is looked for in its words. An app counts the places with [`Markdown::hits_in`], and those of a
    /// [plain](Self::plain) message with [`crate::parts::hits_in`].
    pub fn found(mut self, sought: Sought) -> Self {
        self.sought = Some(sought);
        self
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

    /// Code among its words that `leads` somewhere is a link that `open` takes, as [`Markdown::on_code`] says; a
    /// [plain](Self::plain) message has no code.
    pub fn on_code(
        mut self,
        leads: impl Fn(&str) -> bool + 'static,
        open: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.leading = Some(LeadingCode {
            leads: Rc::new(leads),
            open: Rc::new(open),
        });
        self
    }

    /// Blocks of code in it that the app has a picture for are shown as that picture, as [`Markdown::code_pictures`]
    /// says; a [plain](Self::plain) message has none.
    pub fn code_pictures(
        mut self,
        ask: impl Fn(&str, &str, &mut App) -> Option<CodePicture> + 'static,
        open: impl Fn(&str, &str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.pictures = Some(CodePictures::new(ask, open));
        self
    }
}

impl RenderOnce for ChatMessage {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let mine = self.side == Side::Mine;
        let words = (!self.source.is_empty()).then(|| {
            let id = ElementId::from((self.id.clone(), "words"));
            if self.plain {
                let hits = self
                    .sought
                    .map(|sought| sought.hits(&self.source, 0))
                    .unwrap_or_default();
                let piece = Piece {
                    text: self.source,
                    ..Piece::default()
                };
                return div()
                    .font_family(reading::family(cx))
                    .child(marked_words(id, piece, hits, &palette))
                    .into_any_element();
            }
            Markdown::new(id, self.source)
                .when_some(self.copy, |words, (name, done)| words.copy(name, done))
                .when_some(self.open, |words, open| {
                    words.on_link(move |address, window, cx| open(address, window, cx))
                })
                .when_some(self.leading, Markdown::leading_code)
                .when_some(self.pictures, Markdown::pictured)
                .when_some(self.sought, Markdown::found)
                .into_any_element()
        });
        let dots = self
            .writing
            .map(|name| ChatWriting::new((self.id.clone(), "writing"), name));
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
            .when(!mine && self.named, |message| {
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

/// Three dots that rise and fall in turn: something is being written, before there is a message to show it in
/// ([`ChatMessage::writing`] has them at its end). Still under reduced motion.
#[derive(IntoElement)]
pub struct ChatWriting {
    id: ElementId,
    name: SharedString,
}

impl ChatWriting {
    /// The dots, named `name` for a screen reader ("Schreibt").
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
        }
    }
}

impl RenderOnce for ChatWriting {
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

/// The messages of a conversation and what else happens in it, one under the other, as a log a screen reader knows; a
/// short conversation stands at the bottom. It does not scroll by itself: it stands in a [`crate::parts::ScrollArea`]
/// that follows its end.
#[derive(IntoElement)]
pub struct ChatLog {
    id: ElementId,
    name: SharedString,
    entries: Vec<AnyElement>,
    width: Option<f32>,
    announce: Option<SharedString>,
}

impl ChatLog {
    /// A log named `name` for a screen reader ("Verlauf").
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            entries: Vec::new(),
            width: None,
            announce: None,
        }
    }

    /// Its messages, oldest first, after what it holds already.
    pub fn messages(self, messages: impl IntoIterator<Item = ChatMessage>) -> Self {
        messages.into_iter().fold(self, Self::entry)
    }

    /// What stands next in it, a message or anything else: a step of the work, a note, a day's name.
    pub fn entry(mut self, entry: impl IntoElement) -> Self {
        self.entries.push(entry.into_any_element());
        self
    }

    /// The most its lines are wide, px at the words' own size: in a wider window the conversation stands in the
    /// middle. Without it, it is as wide as what holds it.
    pub fn reading_width(mut self, width: f32) -> Self {
        self.width = Some(width);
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ground = Ground::of(&self.id, window, cx);
        let log = div()
            .id(self.id.clone())
            .role(Role::Log)
            .aria_label(self.name)
            .flex()
            .flex_col()
            .items_center()
            // A short conversation stands at the bottom, by the field, as a long one does.
            .justify_end()
            .w_full()
            .min_h_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(grown(MESSAGE_GAP))
                    .w_full()
                    .when_some(self.width, |lines, width| lines.max_w(grown(width)))
                    .children(self.entries),
            )
            .children(self.announce.map(|said| {
                LiveRegion::new((self.id, "said"), said)
                    .absolute()
                    .size_0()
                    .overflow_hidden()
            }));
        area(&ground, log)
    }
}

#[cfg(test)]
mod tests {
    use super::{DOT_LEAST, DOTS, dot_brightness};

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
