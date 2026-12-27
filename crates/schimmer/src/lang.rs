//! The language of an app's texts: German or English, the system's unless the owner picks one — and the library's own
//! words in it.
//!
//! An app keeps its texts in typed catalogs — one struct, a German and an English value of it — so a text missing in
//! either language does not compile. This module says which of the two to show, and holds the catalog of the words
//! Schimmer's parts say of their own: "More" on a toolbar, a calendar's months, a key's name ("Strg"), a diff's keys.
//! An app says its language once with [`set`]; a part takes these words wherever the app gives none of its own, and
//! every one of them can still be given. An app that speaks more languages than these two brings its own catalog of
//! them ([`set_words`]).

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{OnceLock, PoisonError, RwLock};

use serde::{Deserialize, Serialize};

use crate::formats::DateOrder;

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
/// The words an app brought in a language of its own; none while it speaks one of the library's.
static OWN: RwLock<Option<&'static Words>> = RwLock::new(None);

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
    own(None);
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

/// Sets the library's words to the app's own, for a language Schimmer has none in: `locale` is its name ("fr"), for
/// what gpui-kit still says itself. Like [`set`], before the first window or where the language changes, then every
/// window drawn again; [`set`] brings the library's words back. [`current`] knows nothing of it.
///
/// The app keeps the catalog complete: one that lists every word does not build with a version of Schimmer that has a
/// new one — such a version comes as a larger step (0.5, not 0.4.8) —, one that ends in `..EN` shows it in English.
pub fn set_words(words: &'static Words, locale: &str) {
    own(Some(words));
    gpui_kit::component::set_locale(locale);
}

fn own(words: Option<&'static Words>) {
    *OWN.write().unwrap_or_else(PoisonError::into_inner) = words;
}

/// The library's own words in the app's language: those it brought ([`set_words`]), or else those of [`current`].
pub fn words() -> &'static Words {
    let own = *OWN.read().unwrap_or_else(PoisonError::into_inner);
    own.unwrap_or_else(|| Words::of(current()))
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
    /// A month and its year, a day written out, and a day written out where the region puts the month first:
    /// `{day}`, `{month}` and `{year}` stand for the day's parts ("{day}. {month} {year}").
    pub month_written: &'static str,
    pub day_written: &'static str,
    pub day_written_month_first: &'static str,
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
    /// Which picture of how many a light box shows (`{n}` of `{count}`), and its zoom: nearer, farther, a pixel of the
    /// picture on each of the screen's, the whole picture in sight.
    pub picture_of: &'static str,
    pub zoom_in: &'static str,
    pub zoom_out: &'static str,
    pub original_size: &'static str,
    pub whole_picture: &'static str,
    /// The room to draw on a picture: its tools and their group's name, what stands in the field for words while it is
    /// empty, the colours and their group's name, its steps back and forward, and how it ends.
    pub tools: &'static str,
    pub pen: &'static str,
    pub arrow: &'static str,
    pub rectangle: &'static str,
    pub text: &'static str,
    pub write_text: &'static str,
    pub colours: &'static str,
    pub red: &'static str,
    pub yellow: &'static str,
    pub green: &'static str,
    pub blue: &'static str,
    pub undo: &'static str,
    pub redo: &'static str,
    pub clear_all: &'static str,
    pub finish: &'static str,
    pub cancel: &'static str,
    /// A block of code with a picture for it: that it is still drawn, and the keys to the code and to the picture.
    pub being_drawn: &'static str,
    pub source: &'static str,
    pub picture: &'static str,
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

    /// Day `day` of `month`, named so, in `year`, written out as a region that orders a day by `order` does.
    pub(crate) fn day(&self, order: DateOrder, day: u32, month: &str, year: i32) -> String {
        let written = match order {
            DateOrder::MonthDayYear => self.day_written_month_first,
            DateOrder::DayMonthYear | DateOrder::YearMonthDay => self.day_written,
        };
        written
            .replace("{day}", &day.to_string())
            .replace("{month}", month)
            .replace("{year}", &year.to_string())
    }

    /// The month named `month` with its `year`.
    pub(crate) fn month(&self, month: &str, year: i32) -> String {
        self.month_written
            .replace("{month}", month)
            .replace("{year}", &year.to_string())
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
    month_written: "{month} {year}",
    day_written: "{day}. {month} {year}",
    day_written_month_first: "{day}. {month} {year}",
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
    picture_of: "{n} von {count}",
    zoom_in: "Vergrößern",
    zoom_out: "Verkleinern",
    original_size: "Originalgröße",
    whole_picture: "Ganzes Bild",
    tools: "Werkzeuge",
    pen: "Stift",
    arrow: "Pfeil",
    rectangle: "Rechteck",
    text: "Text",
    write_text: "Text eingeben",
    colours: "Farben",
    red: "Rot",
    yellow: "Gelb",
    green: "Grün",
    blue: "Blau",
    undo: "Rückgängig",
    redo: "Wiederholen",
    clear_all: "Alles weg",
    finish: "Fertig",
    cancel: "Abbrechen",
    being_drawn: "Wird gezeichnet",
    source: "Quelltext",
    picture: "Bild",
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
    month_written: "{month} {year}",
    day_written: "{day} {month} {year}",
    day_written_month_first: "{month} {day}, {year}",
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
    picture_of: "{n} of {count}",
    zoom_in: "Zoom in",
    zoom_out: "Zoom out",
    original_size: "Original size",
    whole_picture: "Whole picture",
    tools: "Tools",
    pen: "Pen",
    arrow: "Arrow",
    rectangle: "Rectangle",
    text: "Text",
    write_text: "Write text",
    colours: "Colours",
    red: "Red",
    yellow: "Yellow",
    green: "Green",
    blue: "Blue",
    undo: "Undo",
    redo: "Redo",
    clear_all: "Clear all",
    finish: "Done",
    cancel: "Cancel",
    being_drawn: "Being drawn",
    source: "Source",
    picture: "Picture",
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
    fn a_day_is_written_out_as_the_language_and_the_region_order_it() {
        let written = |words: &Words, order| words.day(order, 21, "November", 2026);
        assert_eq!(written(&DE, DateOrder::DayMonthYear), "21. November 2026");
        assert_eq!(written(&DE, DateOrder::MonthDayYear), "21. November 2026");
        assert_eq!(written(&EN, DateOrder::DayMonthYear), "21 November 2026");
        assert_eq!(written(&EN, DateOrder::MonthDayYear), "November 21, 2026");
        assert_eq!(EN.month("November", 2026), "November 2026");
    }

    #[test]
    fn a_fixed_choice_ignores_the_system() {
        assert_eq!(LangChoice::De.resolve(), Lang::De);
        assert_eq!(LangChoice::En.resolve(), Lang::En);
    }
}
