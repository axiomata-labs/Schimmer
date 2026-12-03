//! How a terminal hears what is typed. Text comes as text — through the system's input, so an input method composes
//! it and a dead key (´ then e) gives é —, and the keys a program reads as keys (Enter, the arrows, ⌃C, Tab, Esc)
//! are taken before the window's own bindings see them: the window binds Tab and Esc, and a key bound by the window
//! comes before a key a part only listens for (`parts/intercept.rs`). Copying and pasting are the terminal's own keys.

use std::ops::Range;

use gpui_kit::{
    App, Bounds, ClipboardItem, Context, Entity, EntityInputHandler, Global, KeyBinding, Keystroke,
    Pixels, UTF16Selection, Window, actions, point, size,
};

use super::model::{TermInput, TerminalScreen};

actions!(schimmer_terminal, [CopyChosen, PasteText]);

/// The key context a terminal's keys are bound in.
pub(crate) const CONTEXT: &str = "Terminal";

/// The keys a program reads as keys, whatever modifiers are held: none of them types text of its own.
const KEYS: &[&str] = &[
    "enter",
    "tab",
    "escape",
    "backspace",
    "delete",
    "insert",
    "home",
    "end",
    "pageup",
    "pagedown",
    "up",
    "down",
    "left",
    "right",
    "f1",
    "f2",
    "f3",
    "f4",
    "f5",
    "f6",
    "f7",
    "f8",
    "f9",
    "f10",
    "f11",
    "f12",
    "f13",
    "f14",
    "f15",
    "f16",
    "f17",
    "f18",
    "f19",
    "f20",
];

/// Whether a program takes `keystroke` as a key, as a terminal does unless its app says otherwise: the keys that
/// type no text (Enter, the arrows, Tab, Esc, F1…), anything with Ctrl held (but AltGr on Windows), and Alt — on the
/// Mac only where ⌥ types no character of its own.
/// What holds ⌘ (the Super key elsewhere) is the app's, and so are Ctrl+⇧C and Ctrl+⇧V off the Mac, which copy and
/// paste. A key not taken types its text, or goes on to the app's bindings.
pub fn program_takes(keystroke: &Keystroke) -> bool {
    takes_on(
        keystroke,
        cfg!(target_os = "macos"),
        cfg!(target_os = "windows"),
    )
}

/// [`program_takes`] on the Mac (`mac`), on Windows (`windows`), or elsewhere.
fn takes_on(keystroke: &Keystroke, mac: bool, windows: bool) -> bool {
    let held = keystroke.modifiers;
    if held.platform {
        return false;
    }
    let key = keystroke.key.as_str();
    if !mac && held.control && held.shift && matches!(key, "c" | "v") {
        return false;
    }
    // AltGr on Windows comes as Ctrl and Alt with the character it types: text, not a key.
    if windows && held.control && held.alt && keystroke.key_char.is_some() {
        return false;
    }
    // ⌥ on the Mac types a character of its own (@, å); Alt elsewhere is the program's (readline's Alt+B).
    let alt_is_a_key = held.alt && (!mac || keystroke.key_char.is_none());
    KEYS.contains(&key) || held.control || alt_is_a_key
}

/// Marks the app as having the terminal's copying and pasting bound.
struct Bound;

impl Global for Bound {}

/// Binds the terminal's copying and pasting, once for the app.
pub(crate) fn bind_keys(cx: &mut App) {
    if cx.has_global::<Bound>() {
        return;
    }
    cx.set_global(Bound);
    cx.bind_keys(if cfg!(target_os = "macos") {
        [
            KeyBinding::new("cmd-c", CopyChosen, Some(CONTEXT)),
            KeyBinding::new("cmd-v", PasteText, Some(CONTEXT)),
        ]
    } else {
        [
            KeyBinding::new("ctrl-shift-c", CopyChosen, Some(CONTEXT)),
            KeyBinding::new("ctrl-shift-v", PasteText, Some(CONTEXT)),
        ]
    });
}

/// Gives the program of `screen` the key `keystroke` if the screen has the focus, composes nothing, and the program
/// takes it; whether it did.
pub(crate) fn give_key(
    screen: &Entity<TerminalScreen>,
    keystroke: &Keystroke,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let state = screen.read(cx);
    if !state.focus.is_focused(window) || state.marked.is_some() {
        return false;
    }
    let takes = state
        .wiring
        .as_ref()
        .and_then(|wiring| wiring.takes_key.clone())
        .map_or_else(|| program_takes(keystroke), |takes| takes(keystroke));
    if !takes {
        return false;
    }
    let input = TermInput::Key {
        key: keystroke.key.clone().into(),
        modifiers: keystroke.modifiers,
        text: keystroke.key_char.clone().map(Into::into),
    };
    screen.update(cx, |screen, cx| screen.send(input, window, cx));
    true
}

impl TerminalScreen {
    /// Tells the app `input`, after the event at hand: shown is the screen again, not the history, and the cursor.
    pub(crate) fn send(&mut self, input: TermInput, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(
            input,
            TermInput::Key { .. } | TermInput::Text(_) | TermInput::Paste(_)
        ) {
            self.scrolled = 0;
            self.blink_on = true;
        }
        self.tell(input, window, cx);
        cx.notify();
    }

    /// Tells the app `input` once the event at hand is done, so the app may update this screen at once.
    pub(crate) fn tell(&self, input: TermInput, window: &mut Window, cx: &mut App) {
        if let Some(on_input) = self
            .wiring
            .as_ref()
            .and_then(|wiring| wiring.on_input.clone())
        {
            window.defer(cx, move |window, cx| on_input(&input, window, cx));
        }
    }

    /// Copies what is chosen.
    pub(crate) fn copy(&mut self, cx: &mut App) {
        if let Some(text) = self.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// Pastes the clipboard's text.
    pub(crate) fn paste_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text())
            && !text.is_empty()
        {
            self.send(TermInput::Paste(text.into()), window, cx);
        }
    }

    /// The cursor's cell where it was last drawn, for an input method to show its words beside.
    fn cursor_bounds(&self) -> Option<Bounds<Pixels>> {
        let geometry = self.geometry?;
        let (row, col) = (f32::from(self.cursor.row), f32::from(self.cursor.col));
        Some(Bounds {
            origin: point(
                geometry.origin.x + geometry.cell.width * col,
                geometry.origin.y + geometry.cell.height * row,
            ),
            size: size(geometry.cell.width, geometry.cell.height),
        })
    }
}

/// `text` from UTF-16 offset `range.start` to `range.end`, and the range it really took.
fn utf16_slice(text: &str, range: Range<usize>) -> (String, Range<usize>) {
    let units: Vec<u16> = text.encode_utf16().collect();
    let start = range.start.min(units.len());
    let end = range.end.clamp(start, units.len());
    (String::from_utf16_lossy(&units[start..end]), start..end)
}

impl EntityInputHandler for TerminalScreen {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let (text, taken) = utf16_slice(self.marked.as_deref().unwrap_or_default(), range);
        *adjusted_range = Some(taken);
        Some(text)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let end = self
            .marked
            .as_deref()
            .map_or(0, |marked| marked.encode_utf16().count());
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked
            .as_deref()
            .map(|marked| 0..marked.encode_utf16().count())
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }

    fn paste(&mut self, item: ClipboardItem, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = item.text() {
            self.send(TermInput::Paste(text.into()), window, cx);
        }
    }

    fn replace_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked = None;
        if !text.is_empty() {
            self.send(TermInput::Text(text.to_owned().into()), window, cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        new_text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.marked = (!new_text.is_empty()).then(|| new_text.to_owned());
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        self.cursor_bounds()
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

/// How far a wheel turned, in lines toward the top (positive), and what is left of less than a line, px.
pub(crate) fn wheel_lines(rest: f32, pixels: f32, line: f32) -> (i32, f32) {
    if line <= 0. {
        return (0, 0.);
    }
    let total = rest + pixels;
    let lines = (total / line).trunc();
    // Whole lines only: a wheel's turn is never more than a few thousand lines, so the cast keeps it.
    (lines as i32, total - lines * line)
}

#[cfg(test)]
mod tests {
    use gpui_kit::Keystroke;

    use super::{program_takes, takes_on, utf16_slice, wheel_lines};

    fn key(text: &'static str) -> Keystroke {
        Keystroke::parse(text).expect("a keystroke")
    }

    #[test]
    fn a_program_takes_the_keys_that_type_nothing_and_ctrl() {
        for taken in [
            "enter",
            "tab",
            "shift-tab",
            "escape",
            "up",
            "ctrl-c",
            "ctrl-z",
            "f5",
            "backspace",
        ] {
            assert!(program_takes(&key(taken)), "{taken}");
        }
        for typed in ["a", "shift-a", "cmd-c", "cmd-v", "cmd-t", "space"] {
            assert!(!program_takes(&key(typed)), "{typed}");
        }
    }

    #[test]
    fn alt_is_the_programs_off_the_mac_and_altgr_types_on_windows() {
        let mut alt_b = key("alt-b");
        alt_b.key_char = Some("b".into());
        assert!(takes_on(&alt_b, false, false), "readline's Alt+B on Linux");
        let mut option_l = key("alt-l");
        option_l.key_char = Some("@".into());
        assert!(
            !takes_on(&option_l, true, false),
            "⌥L types @ on a German Mac"
        );
        let mut altgr_q = key("ctrl-alt-q");
        altgr_q.key_char = Some("@".into());
        assert!(
            !takes_on(&altgr_q, false, true),
            "AltGr+Q types @ on Windows"
        );
        assert!(
            takes_on(&altgr_q, false, false),
            "Ctrl+Alt elsewhere is the program's"
        );
        assert!(
            !takes_on(&key("ctrl-shift-c"), false, false),
            "copies off the Mac"
        );
        assert!(takes_on(&key("ctrl-shift-c"), true, false));
    }

    #[test]
    fn composed_text_is_cut_in_utf16() {
        assert_eq!(utf16_slice("日本語", 1..2), ("本".into(), 1..2));
        assert_eq!(utf16_slice("ab", 1..9), ("b".into(), 1..2));
        assert_eq!(wheel_lines(0., 45., 20.), (2, 5.));
        assert_eq!(wheel_lines(5., -30., 20.), (-1, -5.));
        assert_eq!(wheel_lines(0., 10., 0.), (0, 0.));
    }
}
