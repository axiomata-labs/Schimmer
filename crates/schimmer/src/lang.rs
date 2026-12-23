//! The language of an app's texts: German or English, the system's unless the owner picks one — and the library's own
//! words in it.
//!
//! An app keeps its texts in typed catalogs — one struct, a German and an English value of it — so a text missing in
//! either language does not compile. This module says which of the two to show, and holds the catalog of the words
//! Schimmer's parts say of their own: "More" on a toolbar, a calendar's months, a key's name ("Strg"), a diff's keys.
//! An app says its language once with [`set`]; a part takes these words wherever the app gives none of its own, and
//! every one of them can still be given.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

/// A language the texts exist in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    De,
    En,
}

/// The owner's choice of language.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LangChoice {
    /// The system's language: German if it is German, English otherwise.
    #[default]
    System,
    De,
    En,
}

impl LangChoice {
    /// Every choice in the order a picker shows them.
    pub const ALL: [LangChoice; 3] = [LangChoice::System, LangChoice::De, LangChoice::En];

    /// The language this choice shows on this machine.
    pub fn resolve(self) -> Lang {
        match self {
            LangChoice::System => system(),
            LangChoice::De => Lang::De,
            LangChoice::En => Lang::En,
        }
    }
}

/// The language the app set ([`set`]): none yet.
const UNSET: u8 = 0;
const GERMAN: u8 = 1;
const ENGLISH: u8 = 2;

/// The language the app set, one for the whole process: what a part says is built anew each frame, so a change shows
/// at once.
static CHOSEN: AtomicU8 = AtomicU8::new(UNSET);

/// The app's language from now on: the library's own words are said in it, and gpui-kit's (a field's menu) where it
/// has them.
pub fn set(lang: Lang) {
    CHOSEN.store(
        match lang {
            Lang::De => GERMAN,
            Lang::En => ENGLISH,
        },
        Ordering::Relaxed,
    );
    gpui_kit::component::set_locale(match lang {
        Lang::De => "de",
        Lang::En => "en",
    });
}

/// The app's language: the one it set, or else the system's.
pub fn current() -> Lang {
    match CHOSEN.load(Ordering::Relaxed) {
        GERMAN => Lang::De,
        ENGLISH => Lang::En,
        _ => {
            static SYSTEM: OnceLock<Lang> = OnceLock::new();
            *SYSTEM.get_or_init(system)
        }
    }
}

/// The library's own words in the app's language ([`current`]).
pub fn words() -> &'static Words {
    Words::of(current())
}

/// The words Schimmer's parts say of their own, in one language. A count stands in a text as `{n}`.
#[derive(Debug)]
pub struct Words {
    /// The key that holds a toolbar's tools that do not fit.
    pub more: &'static str,
    /// What a screen reader calls the dock, the navigation at the window's top.
    pub navigation: &'static str,
    /// The window's own keys, where the shell draws them.
    pub close: &'static str,
    pub minimize: &'static str,
    pub maximize: &'static str,
    /// The key that folds the rail, and opens it again.
    pub fold: &'static str,
    pub unfold: &'static str,
    /// The seam between two slabs.
    pub seam: &'static str,
    /// What a screen reader hears of an item taken up to be moved.
    pub taken_up: &'static str,
    /// Panes: a group's row of tabs, a tab whose changes are not saved, the seam between two panes.
    pub tabs: &'static str,
    pub unsaved: &'static str,
    pub pane_seam: &'static str,
    /// What an open row of a tree shows while what it holds is still coming.
    pub loading: &'static str,
    /// The months from January, the weekdays from Monday, short, and the keys to the month before and after.
    pub months: [&'static str; 12],
    pub weekdays: [&'static str; 7],
    pub month_before: &'static str,
    pub month_after: &'static str,
    /// A diff's words: what happened to a line, the word before its number, a fold of lines, its keys.
    pub added: &'static str,
    pub removed: &'static str,
    pub unchanged: &'static str,
    pub line: &'static str,
    pub hidden_one: &'static str,
    pub hidden_many: &'static str,
    pub show_above: &'static str,
    pub show_below: &'static str,
    pub show_all: &'static str,
    pub discard: &'static str,
    pub stage: &'static str,
    pub unstage: &'static str,
    /// A graph's node: its state.
    pub not_begun: &'static str,
    pub running: &'static str,
    pub needs_attention: &'static str,
    pub waiting: &'static str,
    pub done: &'static str,
    pub failed: &'static str,
    /// An editor's fold of lines.
    pub folded_one: &'static str,
    pub folded_many: &'static str,
    /// A media player's keys and sliders.
    pub play: &'static str,
    pub pause: &'static str,
    pub position: &'static str,
    pub volume: &'static str,
    pub mute: &'static str,
    pub unmute: &'static str,
    pub speed: &'static str,
    /// A light box's keys: close it, back and on through a set.
    pub back: &'static str,
    pub on: &'static str,
    /// A colour picker's field of light and depth, its tracks, its hex field and its swatches.
    pub shade: &'static str,
    pub hue: &'static str,
    pub alpha: &'static str,
    pub hex: &'static str,
    pub swatches: &'static str,
    /// A font picker's field, and what stands under it when no typeface fits.
    pub find_typeface: &'static str,
    pub no_typeface: &'static str,
    /// What a waiting message without words is shown as: only a file was sent with it.
    pub attachment: &'static str,
    /// How a step of work stands.
    pub step_running: &'static str,
    pub step_waiting: &'static str,
    pub step_done: &'static str,
    pub step_failed: &'static str,
    pub step_refused: &'static str,
    /// The keys' words off macOS, where they are not signs: the modifiers, then the named keys.
    pub ctrl: &'static str,
    pub alt: &'static str,
    pub shift: &'static str,
    pub enter: &'static str,
    pub backspace: &'static str,
    pub delete: &'static str,
    pub page_up: &'static str,
    pub page_down: &'static str,
    pub home: &'static str,
    pub end: &'static str,
    pub space: &'static str,
}

impl Words {
    /// The words in `lang`.
    pub fn of(lang: Lang) -> &'static Words {
        match lang {
            Lang::De => &DE,
            Lang::En => &EN,
        }
    }

    /// `one` for a count of one, else `many` with the count in it.
    pub fn counted(one: &str, many: &str, count: u32) -> String {
        if count == 1 {
            one.to_owned()
        } else {
            many.replace("{n}", &count.to_string())
        }
    }
}

/// The library's words in German.
pub static DE: Words = Words {
    more: "Mehr",
    navigation: "Navigation",
    close: "Schließen",
    minimize: "Minimieren",
    maximize: "Maximieren",
    fold: "Navigation einklappen",
    unfold: "Navigation aufklappen",
    seam: "Breite der Platten",
    taken_up: "aufgenommen",
    tabs: "Reiter",
    unsaved: "ungespeichert",
    pane_seam: "Größe der Bereiche",
    loading: "lädt …",
    months: [
        "Januar",
        "Februar",
        "März",
        "April",
        "Mai",
        "Juni",
        "Juli",
        "August",
        "September",
        "Oktober",
        "November",
        "Dezember",
    ],
    weekdays: ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
    month_before: "Voriger Monat",
    month_after: "Nächster Monat",
    added: "hinzugefügt",
    removed: "entfernt",
    unchanged: "unverändert",
    line: "Zeile",
    hidden_one: "1 Zeile ausgeblendet",
    hidden_many: "{n} Zeilen ausgeblendet",
    show_above: "Zeilen darüber zeigen",
    show_below: "Zeilen darunter zeigen",
    show_all: "Alle Zeilen zeigen",
    discard: "Verwerfen",
    stage: "Vormerken",
    unstage: "Nicht vormerken",
    not_begun: "nicht begonnen",
    running: "läuft",
    needs_attention: "braucht Aufmerksamkeit",
    waiting: "wartet",
    done: "fertig",
    failed: "fehlgeschlagen",
    folded_one: "1 Zeile eingeklappt",
    folded_many: "{n} Zeilen eingeklappt",
    play: "Abspielen",
    pause: "Pause",
    position: "Position",
    volume: "Lautstärke",
    mute: "Stumm",
    unmute: "Ton an",
    speed: "Geschwindigkeit",
    back: "Zurück",
    on: "Weiter",
    shade: "Sättigung und Helligkeit",
    hue: "Farbton",
    alpha: "Deckkraft",
    hex: "Hex",
    swatches: "Vorgaben",
    find_typeface: "Schrift suchen",
    no_typeface: "Keine Schrift passt",
    attachment: "Anhang",
    step_running: "läuft",
    step_waiting: "wartet auf dich",
    step_done: "fertig",
    step_failed: "fehlgeschlagen",
    step_refused: "abgelehnt",
    ctrl: "Strg",
    alt: "Alt",
    shift: "Umschalt",
    enter: "Eingabe",
    backspace: "Rücktaste",
    delete: "Entf",
    page_up: "Bild↑",
    page_down: "Bild↓",
    home: "Pos1",
    end: "Ende",
    space: "Leertaste",
};

/// The library's words in English.
pub static EN: Words = Words {
    more: "More",
    navigation: "Navigation",
    close: "Close",
    minimize: "Minimize",
    maximize: "Maximize",
    fold: "Fold the navigation",
    unfold: "Open the navigation",
    seam: "Width of the slabs",
    taken_up: "taken up",
    tabs: "Tabs",
    unsaved: "unsaved",
    pane_seam: "Size of the panes",
    loading: "loading …",
    months: [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
    weekdays: ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
    month_before: "Previous month",
    month_after: "Next month",
    added: "added",
    removed: "removed",
    unchanged: "unchanged",
    line: "line",
    hidden_one: "1 line hidden",
    hidden_many: "{n} lines hidden",
    show_above: "Show lines above",
    show_below: "Show lines below",
    show_all: "Show all lines",
    discard: "Discard",
    stage: "Stage",
    unstage: "Unstage",
    not_begun: "not begun",
    running: "running",
    needs_attention: "needs attention",
    waiting: "waiting",
    done: "done",
    failed: "failed",
    folded_one: "1 line folded",
    folded_many: "{n} lines folded",
    play: "Play",
    pause: "Pause",
    position: "Position",
    volume: "Volume",
    mute: "Mute",
    unmute: "Unmute",
    speed: "Speed",
    back: "Back",
    on: "Next",
    shade: "Saturation and brightness",
    hue: "Hue",
    alpha: "Opacity",
    hex: "Hex",
    swatches: "Presets",
    find_typeface: "Search typefaces",
    no_typeface: "No typeface fits",
    attachment: "Attachment",
    step_running: "running",
    step_waiting: "waiting for you",
    step_done: "done",
    step_failed: "failed",
    step_refused: "refused",
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
    enter: "Enter",
    backspace: "Backspace",
    delete: "Del",
    page_up: "PgUp",
    page_down: "PgDn",
    home: "Home",
    end: "End",
    space: "Space",
};

/// The system's language. Asked of the system itself, not of `LANG`: an app started from the Finder has none.
pub fn system() -> Lang {
    from_locale(sys_locale::get_locale().as_deref())
}

/// German for any German locale (`de`, `de-DE`, `de_AT.UTF-8`), English for everything else and for none.
fn from_locale(locale: Option<&str>) -> Lang {
    let primary = locale
        .unwrap_or_default()
        .split(['-', '_', '.'])
        .next()
        .unwrap_or_default();
    if primary.eq_ignore_ascii_case("de") {
        Lang::De
    } else {
        Lang::En
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_german_locale_is_german_and_the_rest_english() {
        for german in ["de", "de-DE", "de_AT.UTF-8", "DE-ch"] {
            assert_eq!(from_locale(Some(german)), Lang::De, "{german}");
        }
        for other in ["en-US", "fr-FR", "dev", "", "C"] {
            assert_eq!(from_locale(Some(other)), Lang::En, "{other}");
        }
        assert_eq!(from_locale(None), Lang::En);
    }

    #[test]
    fn a_count_of_one_takes_its_own_words_and_more_take_the_count() {
        let de = Words::of(Lang::De);
        assert_eq!(
            Words::counted(de.hidden_one, de.hidden_many, 1),
            "1 Zeile ausgeblendet"
        );
        assert_eq!(
            Words::counted(de.hidden_one, de.hidden_many, 12),
            "12 Zeilen ausgeblendet"
        );
    }

    #[test]
    fn a_fixed_choice_ignores_the_system() {
        assert_eq!(LangChoice::De.resolve(), Lang::De);
        assert_eq!(LangChoice::En.resolve(), Lang::En);
    }
}
