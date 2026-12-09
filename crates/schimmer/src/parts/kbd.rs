//! A key of the keyboard shown in words: a hint beside a menu item, in a tooltip, in a help text — "⇧⌘K" on macOS,
//! "Ctrl", "Shift", "K" elsewhere. Each key is a small well; it is only shown, never pressed, so it takes no focus.
//! A screen reader reads the keys' words as they stand.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::grown;
use crate::lang::Words;
use crate::shell::Palette;

/// A key's height and least width, px: a square for one letter.
const KEY_SIDE: f32 = 20.;
/// The room beside a key's word, and between two keys, px.
const KEY_PAD: f32 = 5.;
const KEY_GAP: f32 = 3.;
/// A key's corner, px.
const KEY_CORNER: f32 = 5.;

/// The modifiers in the order each system writes them, with their words there.
const MAC_MODIFIERS: [(&str, &str); 5] = [
    ("ctrl", "⌃"),
    ("alt", "⌥"),
    ("shift", "⇧"),
    ("cmd", "⌘"),
    ("fn", "fn"),
];
/// The modifiers elsewhere, in the same order, said in the app's language.
fn pc_modifiers(words: &Words) -> [(&'static str, &'static str); 5] {
    [
        ("ctrl", words.ctrl),
        ("alt", words.alt),
        ("shift", words.shift),
        ("cmd", "Super"),
        ("fn", "Fn"),
    ]
}

/// Keys to press together, shown.
#[derive(IntoElement)]
pub struct Kbd {
    keys: SharedString,
    mac: bool,
}

impl Kbd {
    /// The keys `keys`, written as GPUI writes a key binding: modifiers and the key joined by `-` ("cmd-shift-k",
    /// "ctrl-enter", "escape"). `cmd` is ⌘ on macOS and Super elsewhere; `secondary` is ⌘ on macOS and Ctrl elsewhere.
    /// The keys an app's menus bind are read back with [`crate::menus::keys_of`].
    pub fn new(keys: impl Into<SharedString>) -> Self {
        Self {
            keys: keys.into(),
            mac: cfg!(target_os = "macos"),
        }
    }
}

impl RenderOnce for Kbd {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(grown(KEY_GAP))
            .children(
                shown(&self.keys, self.mac, crate::lang::words())
                    .into_iter()
                    .map(|key| {
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(grown(KEY_SIDE))
                            .min_w(grown(KEY_SIDE))
                            .px(grown(KEY_PAD))
                            .rounded(grown(KEY_CORNER))
                            .bg(palette.well)
                            .text_xs()
                            .text_color(palette.quiet)
                            .when(key.chars().count() == 1, |key| {
                                key.font_weight(FontWeight::MEDIUM)
                            })
                            .child(key)
                    }),
            )
    }
}

/// The words of the keys `keys` ("cmd-shift-k") on macOS (`mac`) or elsewhere: the modifiers in the system's order,
/// then the key. An unknown word stands as it is, a letter capitalised.
pub(crate) fn shown(keys: &str, mac: bool, words: &Words) -> Vec<SharedString> {
    // A binding of the minus key ends in "--": the last `-` is the key, not a joint.
    let (mods, key) = match keys.strip_suffix("--") {
        Some(rest) => (rest, "-"),
        None if keys == "-" => ("", "-"),
        None => keys.rsplit_once('-').unwrap_or(("", keys)),
    };
    // `secondary` is the system's own: ⌘ on macOS, Ctrl elsewhere.
    let secondary = if mac { "cmd" } else { "ctrl" };
    let held: Vec<&str> = mods
        .split('-')
        .filter(|word| !word.is_empty())
        .map(|word| {
            if word.eq_ignore_ascii_case("secondary") {
                secondary
            } else {
                word
            }
        })
        .collect();
    let table = if mac {
        MAC_MODIFIERS
    } else {
        pc_modifiers(words)
    };
    let mut shown: Vec<SharedString> = table
        .iter()
        .filter(|(name, _)| held.iter().any(|word| alias(word) == *name))
        .map(|(_, word)| SharedString::from(*word))
        .collect();
    if !key.is_empty() {
        shown.push(key_word(key, mac, words));
    }
    shown
}

/// The one name of a modifier written several ways.
fn alias(word: &str) -> &'static str {
    match word.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => "ctrl",
        "alt" | "option" | "opt" => "alt",
        "shift" => "shift",
        "cmd" | "command" | "super" | "win" | "meta" | "platform" => "cmd",
        "fn" | "function" => "fn",
        _ => "",
    }
}

/// The word of a key that is no modifier.
fn key_word(key: &str, mac: bool, words: &Words) -> SharedString {
    let word = match (key, mac) {
        ("enter", true) => "↩",
        ("enter", false) => words.enter,
        ("escape", true) => "⎋",
        ("escape", false) => "Esc",
        ("tab", true) => "⇥",
        ("tab", false) => "Tab",
        ("backspace", true) => "⌫",
        ("backspace", false) => words.backspace,
        ("delete", true) => "⌦",
        ("delete", false) => words.delete,
        ("pageup", true) => "⇞",
        ("pageup", false) => words.page_up,
        ("pagedown", true) => "⇟",
        ("pagedown", false) => words.page_down,
        ("home", true) => "↖",
        ("home", false) => words.home,
        ("end", true) => "↘",
        ("end", false) => words.end,
        ("space", _) => words.space,
        ("up", _) => "↑",
        ("down", _) => "↓",
        ("left", _) => "←",
        ("right", _) => "→",
        _ => return SharedString::from(capitalised(key)),
    };
    SharedString::from(word)
}

/// `word` with its first letter capital: "k" → "K", "f5" → "F5".
fn capitalised(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::shown;
    use crate::lang::{Lang, Words};

    fn words(keys: &str, mac: bool) -> Vec<String> {
        shown(keys, mac, Words::of(Lang::En))
            .into_iter()
            .map(|word| word.to_string())
            .collect()
    }

    #[test]
    fn modifiers_stand_in_the_system_s_order_whatever_order_they_are_written_in() {
        assert_eq!(words("cmd-shift-k", true), ["⇧", "⌘", "K"]);
        assert_eq!(words("shift-cmd-k", true), ["⇧", "⌘", "K"]);
        assert_eq!(words("shift-ctrl-k", false), ["Ctrl", "Shift", "K"]);
    }

    #[test]
    fn secondary_is_the_command_key_on_macos_and_ctrl_elsewhere() {
        assert_eq!(words("secondary-shift-z", true), ["⇧", "⌘", "Z"]);
        assert_eq!(words("secondary-s", false), ["Ctrl", "S"]);
    }

    #[test]
    fn named_keys_take_the_system_s_word() {
        assert_eq!(words("ctrl-enter", true), ["⌃", "↩"]);
        assert_eq!(words("ctrl-enter", false), ["Ctrl", "Enter"]);
        assert_eq!(words("escape", false), ["Esc"]);
        assert_eq!(words("f5", false), ["F5"]);
    }

    #[test]
    fn off_macos_the_keys_are_said_in_the_app_s_language() {
        let german = |keys| {
            shown(keys, false, Words::of(Lang::De))
                .into_iter()
                .map(|word| word.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(german("ctrl-shift-delete"), ["Strg", "Umschalt", "Entf"]);
        assert_eq!(german("home"), ["Pos1"]);
    }

    #[test]
    fn the_minus_key_and_the_other_names_of_a_modifier_are_understood() {
        assert_eq!(words("cmd--", true), ["⌘", "-"]);
        assert_eq!(words("option-command-p", true), ["⌥", "⌘", "P"]);
        assert_eq!(words("win-up", false), ["Super", "↑"]);
        assert_eq!(words("Cmd-Shift-k", true), ["⇧", "⌘", "K"]);
        assert_eq!(words("meta-k", false), ["Super", "K"]);
        assert_eq!(words("-", true), ["-"]);
        assert!(words("", true).is_empty());
    }
}
