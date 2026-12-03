//! What an editor hears from the keyboard: keys for the app's core first — it says whether it took one —, then
//! text, through the window's input handler so dead keys and input methods work. What an input method composes is
//! shown at the cursor and told only once it is finished.
//!
//! The input method sees one line ([`super::ImeContext`]): the cursor's, with what it composes standing in for what
//! is chosen. Its places are counted in UTF-16, the line's in bytes.

use std::ops::Range;

use gpui_kit::{
    Bounds, ClipboardItem, Context, Entity, EntityInputHandler, Keystroke, Pixels, SharedString,
    UTF16Selection, Window,
};

use super::model::{EditorScreen, EditorText, Marked};

/// Gives `keystroke` to the editor's app, if the editor has the focus and nothing is being composed: whether it was
/// taken.
pub(crate) fn give_key(
    screen: &Entity<EditorScreen>,
    keystroke: &Keystroke,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) -> bool {
    let (on_key, free) = screen.update(cx, |screen, _| {
        let focused = screen.focus.is_focused(window) && window.is_window_active();
        // The key after a dead key told at once goes to the system, which still holds the dead key and ends it
        // there; the key comes back as its own character (`replace_text_in_range`), not to the app's keys.
        // Enter and Tab (a control character) stay keys: the system ends the dead key before it asks for them.
        let typed = keystroke
            .key_char
            .as_ref()
            .is_some_and(|typed| typed.chars().all(|c| !c.is_control()));
        let after_dead = focused && screen.dead.is_some() && typed;
        if after_dead {
            screen.after_dead = keystroke.key_char.clone().map(SharedString::from);
        }
        (
            screen.wiring.on_key.clone(),
            focused && screen.marked.is_none() && !after_dead,
        )
    });
    let Some(on_key) = on_key.filter(|_| free) else {
        return false;
    };
    let taken = on_key(keystroke, window, cx);
    if taken {
        screen.update(cx, |screen, cx| {
            screen.blink_on = true;
            cx.notify();
        });
    }
    taken
}

/// The UTF-16 place of byte `at` of `text`, the byte cut down to a character's start.
pub(crate) fn utf16_of(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    text[..at].encode_utf16().count()
}

/// The byte of `text` at UTF-16 place `at`: a place inside a character is its start, past the end the end.
pub(crate) fn byte_of(text: &str, at: usize) -> usize {
    let mut units = 0;
    for (byte, ch) in text.char_indices() {
        if units + ch.len_utf16() > at {
            return byte;
        }
        units += ch.len_utf16();
    }
    text.len()
}

impl EditorScreen {
    /// The line the input method sees and what is chosen in it, bytes: what is composed stands in for the choice.
    fn document(&self) -> (String, Range<usize>) {
        let (line, selection) = self
            .frame
            .ime
            .as_ref()
            .map(|ime| (ime.text.to_string(), ime.selection.clone()))
            .unwrap_or_default();
        let Some(marked) = &self.marked else {
            return (line, selection);
        };
        let start = marked.replaces.start.min(line.len());
        let end = marked.replaces.end.clamp(start, line.len());
        let (start, end) = (floor(&line, start), floor(&line, end));
        let document = format!("{}{}{}", &line[..start], marked.text, &line[end..]);
        let chosen = marked
            .chosen
            .clone()
            .unwrap_or(marked.text.len()..marked.text.len());
        (document, start + chosen.start..start + chosen.end)
    }

    /// Bytes `range` of the document the input method sees, as bytes of the line: a place inside what is composed
    /// is where it will stand.
    fn to_line(&self, range: Range<usize>) -> Range<usize> {
        let Some(marked) = &self.marked else {
            return range;
        };
        line_place(marked, range.start)..line_place(marked, range.end)
    }

    /// Tells the app `text`, replacing the line's bytes `range` where that is not what is chosen.
    fn type_text(
        &mut self,
        text: &str,
        range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chosen = self.frame.ime.as_ref().map(|ime| ime.selection.clone());
        let replace = range.filter(|range| Some(range) != chosen.as_ref());
        if text.is_empty() && replace.as_ref().is_none_or(|range| range.is_empty()) {
            return;
        }
        self.blink_on = true;
        if let Some(on_text) = self.wiring.on_text.clone() {
            let said = EditorText {
                text: text.to_owned(),
                replace,
            };
            window.defer(cx, move |window, cx| on_text(&said, window, cx));
        }
        cx.notify();
    }

    /// Takes what an input method composes as it stands: the focus went, or the system accepted it.
    pub(crate) fn finish_composing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(marked) = self.marked.take() {
            self.type_text(&marked.text, Some(marked.replaces), window, cx);
        }
    }

    /// Where the input method's window goes: under the first cursor, past the composed text before `range` (UTF-16
    /// places of the document it sees).
    fn ime_bounds(&self, range: &Range<usize>) -> Option<Bounds<Pixels>> {
        let geometry = self.geometry?;
        // While a command is written, its cursor — where it was last drawn — is where text goes.
        if self.frame.command_line.is_some()
            && let Some(cursor) = self.command_cursor.get()
        {
            return Some(cursor);
        }
        let cursor = self.frame.cursors.first()?;
        let place = geometry.cells(&self.frame, cursor.row, cursor.cell, 1)?;
        let before = self.marked.as_ref().map_or(0, |marked| {
            let (document, _) = self.document();
            let start = utf16_of(&document, marked.replaces.start);
            let end = byte_of(&document, range.start.max(start));
            let from = floor(&document, marked.replaces.start);
            document
                .get(from..end.max(from))
                .map_or(0, |text| text.chars().count())
        });
        // A composition is a few characters: their count is far inside what a float keeps.
        Some(Bounds::new(
            gpui_kit::point(
                place.left() + geometry.cell.width * before as f32,
                place.top(),
            ),
            place.size,
        ))
    }
}

/// The byte of the line that byte `at` of the document the input method sees stands for, `marked` composed in it.
fn line_place(marked: &Marked, at: usize) -> usize {
    let (start, composed) = (marked.replaces.start, marked.text.len());
    let replaced = marked.replaces.len();
    if at <= start {
        at
    } else if at < start + composed {
        start + (at - start).min(replaced)
    } else if at == start + composed {
        // The composition's end is the end of what it replaces, however long either is.
        marked.replaces.end
    } else {
        at - composed + replaced
    }
}

/// What the key after a dead key (told at once) says: its own character where it typed one; else what the system
/// gives without the dead key it repeats (`^d` after `^`); else, given only the dead key again (Escape ended it),
/// nothing.
fn said_after_dead<'a>(dead: &str, after: Option<&'a str>, given: &'a str) -> &'a str {
    if let Some(after) = after {
        return after;
    }
    given.strip_prefix(dead).unwrap_or(given)
}

/// `at` cut down to a character's start in `text`.
fn floor(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

impl EntityInputHandler for EditorScreen {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let (document, _) = self.document();
        let (start, end) = (
            byte_of(&document, range.start),
            byte_of(&document, range.end),
        );
        let end = end.max(start);
        *adjusted_range = Some(utf16_of(&document, start)..utf16_of(&document, end));
        Some(document[start..end].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let (document, chosen) = self.document();
        Some(UTF16Selection {
            range: utf16_of(&document, chosen.start)..utf16_of(&document, chosen.end),
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let marked = self.marked.as_ref()?;
        let (document, _) = self.document();
        let start = marked.replaces.start;
        Some(utf16_of(&document, start)..utf16_of(&document, start + marked.text.len()))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A dead key told at once is over: the system let it go.
        self.dead = None;
        self.after_dead = None;
        // The app does not hold what was composed: accepted as it stands, it is told as text.
        self.finish_composing(window, cx);
        cx.notify();
    }

    fn paste(&mut self, item: ClipboardItem, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = item.text() {
            self.type_text(&text, None, window, cx);
        }
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(dead) = self.dead.take() {
            let after = self.after_dead.take();
            let text = said_after_dead(&dead, after.as_deref(), text);
            self.type_text(text, None, window, cx);
            return;
        }
        let (document, _) = self.document();
        let replace = match (range, &self.marked) {
            (Some(range), _) => {
                Some(self.to_line(byte_of(&document, range.start)..byte_of(&document, range.end)))
            }
            (None, Some(marked)) => Some(marked.replaces.clone()),
            (None, None) => None,
        };
        self.marked = None;
        self.type_text(text, replace, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        new_selected_range: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if new_text.is_empty() {
            self.marked = None;
            // A dead key told at once was taken back by the system (Backspace): nothing of it is pending.
            self.dead = None;
            self.after_dead = None;
            cx.notify();
            return;
        }
        if !self.compose {
            // Nothing is composed: the dead key is told as its character at once, and the system, which keeps it,
            // gives it back with the next key — taken off there.
            self.marked = None;
            self.dead = Some(new_text.to_owned());
            self.after_dead = None;
            self.type_text(new_text, None, window, cx);
            return;
        }
        let (document, chosen) = self.document();
        let replaces = match (range, &self.marked) {
            (Some(range), _) => {
                self.to_line(byte_of(&document, range.start)..byte_of(&document, range.end))
            }
            (None, Some(marked)) => marked.replaces.clone(),
            (None, None) => chosen,
        };
        let chosen = new_selected_range
            .map(|range| byte_of(new_text, range.start)..byte_of(new_text, range.end));
        self.marked = Some(Marked {
            text: new_text.to_owned(),
            replaces,
            chosen,
        });
        self.blink_on = true;
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        self.ime_bounds(&range)
    }

    fn character_index_for_point(
        &mut self,
        _: gpui_kit::Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{Marked, byte_of, line_place, said_after_dead, utf16_of};

    #[test]
    fn a_place_in_the_composed_document_is_a_place_in_the_line() {
        // „abc“ chosen at byte 2 of the line, „x“ composed over it.
        let marked = Marked {
            text: "x".into(),
            replaces: 2..5,
            chosen: None,
        };
        assert_eq!(line_place(&marked, 1), 1);
        assert_eq!(line_place(&marked, 2), 2);
        assert_eq!(
            line_place(&marked, 3),
            5,
            "the composition's end is what it replaces' end"
        );
        assert_eq!(line_place(&marked, 4), 6);
        // „ka“ composed where nothing was chosen.
        let marked = Marked {
            text: "ka".into(),
            replaces: 2..2,
            chosen: None,
        };
        assert_eq!(line_place(&marked, 3), 2);
        assert_eq!(line_place(&marked, 4), 2);
        assert_eq!(line_place(&marked, 5), 3);
    }

    #[test]
    fn places_go_between_bytes_and_utf16() {
        let text = "aé😀b";
        assert_eq!(utf16_of(text, 0), 0);
        assert_eq!(utf16_of(text, 3), 2);
        assert_eq!(utf16_of(text, 7), 4);
        assert_eq!(utf16_of(text, 2), 1, "inside é: its start");
        assert_eq!(byte_of(text, 2), 3);
        assert_eq!(byte_of(text, 3), 3, "inside 😀: its start");
        assert_eq!(byte_of(text, 4), 7);
        assert_eq!(byte_of(text, 99), 8);
    }

    #[test]
    fn the_key_after_a_dead_key_told_at_once_is_its_own_character() {
        assert_eq!(
            said_after_dead("^", Some("e"), "ê"),
            "e",
            "not composed with the dead key"
        );
        assert_eq!(said_after_dead("^", Some(" "), "^"), " ");
        assert_eq!(said_after_dead("^", None, "^d"), "d");
        assert_eq!(
            said_after_dead("^", None, "^"),
            "",
            "Escape ended it: told already"
        );
    }
}
