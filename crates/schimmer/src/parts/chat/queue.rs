//! The messages that wait until the work under way is done ([`ChatQueued`]): a small list over the field, each with
//! keys to take it back into the field and to drop it. The app keeps them; the list only shows them.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::*;

use super::Act;
use crate::lang;
use crate::parts::{Key, grown};
use crate::shell::Palette;

/// A waiting message's height, the room beside its words and between its pieces, px.
const ROW_HEIGHT: f32 = 30.;
const ROW_PAD: f32 = 10.;
const ROW_GAP: f32 = 6.;
/// The room round the list and its corner, px: the corner of the field under it.
const LIST_INSET: f32 = 3.;
const LIST_CORNER: f32 = 20.;
/// How many show before the list scrolls: it must not push the conversation out of the window.
const MOST_SHOWN: usize = 4;
/// How much of a message is shown at most: it stands on one line, and a pasted log is long.
const MOST_CHARS: usize = 300;
/// The keys that take the last waiting message back, as a binding is written.
pub(super) const TAKE_BACK_KEYS: &str = "alt-up";

/// A message that waits until the work under way is done, over the field ([`super::ChatInput::queued`]).
pub struct ChatQueued {
    pub(super) id: ElementId,
    pub(super) words: SharedString,
    pub(super) take_back: Option<(SharedString, Act)>,
    pub(super) remove: Option<(SharedString, Act)>,
}

impl ChatQueued {
    /// The waiting message that says `words`; one without any — a file alone — is shown as "Anhang". Its `id` stays its own while others come and go: not its place in the
    /// list, which moves up when the first one's turn comes.
    pub fn new(id: impl Into<ElementId>, words: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            words: words.into(),
            take_back: None,
            remove: None,
        }
    }

    /// A key named `name` ("Zurückholen") that puts its words back into the field, before what is written there; the
    /// last one's also answers ⌥↑. Called after: the app takes it off its queue.
    pub fn on_take_back(
        mut self,
        name: impl Into<SharedString>,
        taken: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.take_back = Some((name.into(), Rc::new(taken)));
        self
    }

    /// A × named `name` ("Entfernen") that drops it.
    pub fn on_remove(
        mut self,
        name: impl Into<SharedString>,
        remove: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.remove = Some((name.into(), Rc::new(remove)));
        self
    }
}

/// `words` on one line, cut where nobody reads on.
fn on_one_line(words: &str) -> String {
    let mut line = String::new();
    let mut chars = 0;
    for word in words.split_whitespace() {
        if !line.is_empty() {
            line.push(' ');
            chars += 1;
        }
        for letter in word.chars() {
            if chars == MOST_CHARS {
                line.push('…');
                return line;
            }
            line.push(letter);
            chars += 1;
        }
    }
    line
}

/// What the row of a message saying `words` shows and is called: a message of a file alone has no words of its own.
fn row_name(words: &SharedString) -> SharedString {
    if words.trim().is_empty() {
        lang::words().attachment.into()
    } else {
        words.clone()
    }
}

/// What the list keeps from frame to frame: where it is scrolled, and how many waited when last drawn.
struct Kept {
    scroll: ScrollHandle,
    count: usize,
}

/// The list `name` of the messages that wait, oldest first; nothing where none do.
pub(super) fn waiting(
    id: ElementId,
    name: SharedString,
    queued: Vec<ChatQueued>,
    palette: &Palette,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyElement> {
    let count = queued.len();
    let kept = window.use_keyed_state((id.clone(), "kept"), cx, |_, _| Kept {
        scroll: ScrollHandle::new(),
        count: 0,
    });
    let scroll = kept.update(cx, |kept, _| {
        // One more waits: it comes into view, below the others.
        if count > kept.count {
            kept.scroll.scroll_to_bottom();
        }
        kept.count = count;
        kept.scroll.clone()
    });
    if queued.is_empty() {
        return None;
    }
    let last = count - 1;
    let rows = queued.into_iter().enumerate().map(|(index, message)| {
        let key = |what: &'static str, icon: IconName, (name, act): (SharedString, Act)| {
            Key::icon_only((message.id.clone(), what), icon, name)
                .quiet()
                .small()
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    act(window, cx);
                })
        };
        let take_back = message.take_back.map(|back| {
            let key = key("take-back", IconName::Undo, back);
            let key = if index == last {
                key.tooltip_keys(TAKE_BACK_KEYS)
            } else {
                key
            };
            div()
                .flex_none()
                .debug_selector(move || format!("chat-take-back:{index}"))
                .child(key)
        });
        let remove = message.remove.map(|remove| {
            div()
                .flex_none()
                .debug_selector(move || format!("chat-remove:{index}"))
                .child(key("remove", IconName::Close, remove))
        });
        let name = row_name(&message.words);
        div()
            .id(message.id)
            .debug_selector(move || format!("chat-queued:{index}"))
            .role(Role::ListItem)
            .aria_label(name.clone())
            .flex()
            .flex_none()
            .items_center()
            .gap(grown(ROW_GAP))
            .h(grown(ROW_HEIGHT))
            .pl(grown(ROW_PAD))
            .pr(grown(LIST_INSET))
            .text_sm()
            .child(
                Icon::new(IconName::GalleryVerticalEnd)
                    .xsmall()
                    .text_color(palette.quiet),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(on_one_line(&name)),
            )
            .children(take_back)
            .children(remove)
    });
    Some(
        div()
            .id(id)
            .debug_selector(|| "chat-queue".into())
            .role(Role::List)
            .aria_label(name)
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .max_h(grown(MOST_SHOWN as f32 * ROW_HEIGHT + 2. * LIST_INSET))
            .p(grown(LIST_INSET))
            .rounded(grown(LIST_CORNER))
            .bg(palette.well)
            .text_color(palette.quiet)
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .children(rows)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::{MOST_CHARS, on_one_line, row_name};
    use crate::lang;

    #[test]
    fn a_waiting_message_without_words_still_has_a_name() {
        assert_eq!(row_name(&"Erst".into()), "Erst");
        assert_eq!(row_name(&"".into()), lang::words().attachment);
        assert_eq!(row_name(&" \n".into()), lang::words().attachment);
    }

    #[test]
    fn a_waiting_message_stands_on_one_line_and_a_long_one_is_cut() {
        assert_eq!(
            on_one_line("  Erst\n\tdas,  dann das "),
            "Erst das, dann das"
        );
        assert_eq!(on_one_line(" \n "), "");
        let whole = "ä".repeat(MOST_CHARS);
        assert_eq!(on_one_line(&whole), whole, "one that just fits is whole");
        let cut = on_one_line(&format!("{whole}ä"));
        assert_eq!(cut.chars().count(), MOST_CHARS + 1);
        assert!(cut.ends_with('…'));
    }
}
