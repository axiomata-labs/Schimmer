//! What shows: chips, badges, figures, rows, headings, notices, placeholders, a table and a data grid.

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use schimmer::parts::{
    ActivityEntry, ActivityFeed, Avatar, AvatarStack, Badge, BadgeTone, Chip, Column, DataGrid,
    Divider, EmptyState, Facts, Figure, GridColumn, Kbd, Key, Notice, NoticeTone, Order, Progress,
    Row, SectionHeading, Skeleton, Spinner, Table, Trend,
};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Anzeigen",
        icon: IconName::Eye,
        lead: "Was zeigt, was ist: Zahlen, Zeilen, Hinweise.",
        source: include_str!("shows.rs"),
        entries: vec![
            Entry {
                title: "Chip und Abzeichen",
                about: "Ein Filter zum An- und Abwählen, ein Abzeichen für eine Zahl oder einen Zustand.",
                states: vec![
                    state!("Filter", chips),
                    state!("Mit ×", chip_removable),
                    state!("Abzeichen", badges),
                ],
            },
            Entry {
                title: "Kennzahl",
                about: "Eine Zahl mit ihrem Namen und wie sie sich bewegt.",
                states: vec![
                    state!("Mit Trend", figure),
                    state!("Schlicht", figure_plain),
                ],
            },
            Entry {
                title: "Zeile",
                about: "Eine Zeile einer Liste: Titel, Detail, davor und dahinter etwas.",
                states: vec![state!("Zeile", row), state!("Gewählt", row_chosen)],
            },
            Entry {
                title: "Fortschritt",
                about: "Wie weit eine Arbeit ist, oder dass sie läuft.",
                states: vec![
                    state!("Mit Maß", progress),
                    state!("Ohne Maß", progress_running),
                    state!("Kreisel", spinner),
                ],
            },
            Entry {
                title: "Hinweis",
                about: "Eine Leiste mit einem Satz, in vier Tönen, auf Wunsch mit Aktion und ×.",
                states: vec![
                    state!("Info", notice_info),
                    state!("Erfolg", notice_success),
                    state!("Achtung", notice_warning),
                    state!("Fehler", notice_danger),
                ],
            },
            Entry {
                title: "Platzhalter",
                about: "Wo etwas lädt, steht seine Form schon da.",
                states: vec![state!("Zeilen", skeleton)],
            },
            Entry {
                title: "Überschrift, Trenner, Avatar",
                about: "Der Kopf eines Abschnitts, eine feine Linie, ein Bild oder Initialen.",
                states: vec![
                    state!("Überschrift", heading),
                    state!("Avatar", avatars),
                    state!("Stapel", avatar_stack),
                    state!("Leer", empty),
                ],
            },
            Entry {
                title: "Aktivität",
                about: "Was geschah, untereinander an einer Linie: ein Punkt oder ein Zeichen, wann, und was \
                        mehr zu sagen ist.",
                states: vec![state!("Verlauf", activity)],
            },
            Entry {
                title: "Fakten und Tasten",
                about: "Begriff und Wert untereinander; Tastenkürzel wie das System sie schreibt.",
                states: vec![state!("Fakten", facts), state!("Tasten", keys_shown)],
            },
            Entry {
                title: "Tabelle",
                about: "Spalten, sortierbar; eine Zeile gewählt wie in einer Liste.",
                states: vec![state!("Tabelle", table)],
            },
            Entry {
                title: "Datengitter",
                about: "Hunderttausend Zeilen, nur die sichtbaren gebaut. Spalten ziehen, umstellen, sortieren; \
                        Zeilen mit ⌘ und ⇧ wählen; einen Namen mit Enter oder Doppelklick ändern.",
                states: vec![state!("100 000 Zeilen", grid)],
            },
        ],
    }
}

fn chips(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .gap(px(8.))
        .child(
            Chip::new("chip-de", "Deutsch")
                .chosen(true)
                .on_click(|_, _, _| {}),
        )
        .child(Chip::new("chip-en", "Englisch").on_click(|_, _, _| {}))
        .into_any_element()
}

fn chip_removable(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Chip::new("chip-jazz", "Jazz")
        .on_remove("Entfernen: Jazz", |_, _| {})
        .into_any_element()
}

fn badges(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .gap(px(8.))
        .child(Badge::new("12"))
        .child(Badge::new("Live").tone(BadgeTone::Live))
        .child(Badge::new("Fehler").tone(BadgeTone::Grave))
        .into_any_element()
}

fn figure(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Figure::new("Sichtbarkeit", "48 %")
        .icon(IconName::Eye)
        .trend(Trend::Up, "+6 seit letzter Woche")
        .into_any_element()
}

fn figure_plain(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Figure::new("Quellen", "37")
        .note("davon 12 neu")
        .into_any_element()
}

fn row(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Row::new("row", "Aurora")
        .detail("Deutsch · 3 Sätze")
        .leading(Avatar::new("Aurora"))
        .trailing(Badge::new("neu"))
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn row_chosen(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Row::new("row-chosen", "Ben")
        .detail("Englisch · 7 Sätze")
        .chosen(true)
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn progress(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(260.))
        .child(Progress::new("progress", "Stimme wird geladen").done(64.))
        .into_any_element()
}

fn progress_running(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(260.))
        .child(Progress::new("progress-running", "Wird gesucht"))
        .into_any_element()
}

fn spinner(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Spinner::new("spinner", "Lädt").into_any_element()
}

fn notice_info(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Notice::new(
        "notice-info",
        NoticeTone::Info,
        "Drei Stimmen warten auf ihre Sätze.",
    )
    .action("Ansehen", |_, _, _| {})
    .closable("Hinweis schließen", |_, _, _| {})
    .into_any_element()
}

fn notice_success(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Notice::new("notice-success", NoticeTone::Success, "Gespeichert.").into_any_element()
}

fn notice_warning(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Notice::new(
        "notice-warning",
        NoticeTone::Warning,
        "Der Speicher ist fast voll.",
    )
    .text("Noch 2 GB frei.")
    .into_any_element()
}

fn notice_danger(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Notice::new(
        "notice-danger",
        NoticeTone::Danger,
        "Die Aufnahme ist fehlgeschlagen.",
    )
    .into_any_element()
}

fn skeleton(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .w(px(320.))
        .gap(px(12.))
        .child(Skeleton::circle("skeleton-face", 40.))
        .child(div().flex_1().child(Skeleton::lines("skeleton-lines", 3)))
        .into_any_element()
}

fn heading(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    v_flex()
        .w(px(320.))
        .gap(px(8.))
        .child(SectionHeading::new("heading", "Stimmen").note("12"))
        .child(Divider::new())
        .into_any_element()
}

fn avatars(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .gap(px(8.))
        .child(Avatar::new("Ada Lovelace"))
        .child(Avatar::new("Ben Kessler").side(40.))
        .into_any_element()
}

fn avatar_stack(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let names = [
        "Ada Lovelace",
        "Ben Kessler",
        "Clara Weiß",
        "David Ohm",
        "Eva Lind",
        "Frank Moll",
        "Gina Roth",
    ];
    v_flex()
        .gap(px(12.))
        .child(AvatarStack::new(
            "team",
            "Ada, Ben, Clara, David und 3 weitere",
            names.map(Avatar::new),
        ))
        .child(
            AvatarStack::new(
                "pair",
                "Ada und Ben",
                names[..2].iter().map(|name| Avatar::new(*name)),
            )
            .side(24.),
        )
        .into_any_element()
}

fn activity(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let entries = [
        ActivityEntry::new("Ada hat die Aufnahme geschnitten")
            .time("vor 5 Minuten")
            .icon(IconName::Check),
        ActivityEntry::new("Ben hat einen Satz geändert")
            .time("vor 2 Stunden")
            .detail("„Die Stimme klingt jetzt ruhiger.“"),
        ActivityEntry::new("Clara hat das Projekt angelegt").time("gestern"),
    ];
    div()
        .w(px(420.))
        .child(ActivityFeed::new("activity", "Verlauf", entries))
        .into_any_element()
}

fn empty(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    EmptyState::new(IconName::Inbox, "Noch keine Stimmen.")
        .lead("Eine Stimme entsteht aus ein paar Sätzen.")
        .key(Key::new("empty-key", "Stimme anlegen").on_click(|_, _, _| {}))
        .into_any_element()
}

fn facts(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Facts::new("facts")
        .fact("Sprache", "Deutsch")
        .fact("Sätze", "37")
        .fact("Zuletzt", "gestern")
        .into_any_element()
}

fn keys_shown(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .gap(px(8.))
        .child(Kbd::new("cmd-k"))
        .child(Kbd::new("cmd-shift-s"))
        .child(Kbd::new("escape"))
        .into_any_element()
}

fn table(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, row| store.row = Some(row));
    let mut table = Table::new(
        "voices",
        "Stimmen",
        [
            Column::new("Name").shares(2.),
            Column::new("Sprache").shares(1.),
            Column::new("Länge").fixed(80.).end(),
        ],
    )
    .chosen(ctx.store.row)
    .on_pick(move |row, _, cx| set(row, cx));
    for (name, language, length) in [
        ("Aurora", "Deutsch", "12 s"),
        ("Ben", "Englisch", "8 s"),
        ("Clara", "Deutsch", "21 s"),
    ] {
        table = table.row([
            div().child(name),
            div().child(language),
            div().child(length),
        ]);
    }
    div().w(px(420.)).child(table).into_any_element()
}

fn grid(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let sort = ctx.set(|store, (key, order)| sort_voices(store, key, order));
    let select = ctx.set(|store, rows| store.voices_chosen = Rc::new(rows));
    let rename = ctx.set(|store, (voice, name)| {
        store.voice_names.insert(voice, name);
    });
    let keep_layout = ctx.set(|store, layout| store.voices_layout = Some(layout));
    // The rows stand in the order sorted; each row's voice is found by its place.
    let (voices, names) = (Rc::clone(&ctx.store.voices), ctx.store.voice_names.clone());
    let voice_at = Rc::clone(&voices);
    let mut grid = DataGrid::new(
        "voices-grid",
        "Stimmen",
        [
            GridColumn::new("name", "Name")
                .width(200.)
                .sortable()
                .editable(),
            GridColumn::new("language", "Sprache")
                .width(140.)
                .sortable(),
            GridColumn::new("length", "Länge")
                .width(100.)
                .end()
                .sortable(),
            GridColumn::new("takes", "Aufnahmen").width(120.).end(),
            GridColumn::new("place", "Ort").width(220.),
        ],
        voices.len(),
        move |row, key| voice_cell(voices[row], key, &names),
    )
    .frozen(1)
    .height(320.)
    .order_names("aufsteigend", "absteigend")
    .selected(&ctx.store.voices_chosen)
    .on_sort(move |key, order, _, cx| sort((key.clone(), order), cx))
    .on_select(move |rows, _, cx| select(rows, cx))
    .on_edit(move |row, _, name, _, cx| rename((voice_at[row], name), cx))
    .on_layout(move |layout, _, cx| keep_layout(layout, cx));
    if let Some((key, order)) = &ctx.store.voices_sorted {
        grid = grid.sorted(key.clone(), *order);
    }
    if let Some(layout) = &ctx.store.voices_layout {
        grid = grid.layout(layout.clone());
    }
    div().w(px(560.)).child(grid).into_any_element()
}

/// How many voices the data grid holds.
pub const VOICES: u32 = 100_000;
/// The languages and places the grid's voices are made up from.
const LANGUAGES: [&str; 4] = ["Deutsch", "Englisch", "Französisch", "Spanisch"];
const PLACES: [&str; 5] = ["Hamburg", "Berlin", "Wien", "Zürich", "Köln"];
/// What the made-up figures are spread by: primes, so neighbouring voices differ.
const LENGTH_SPREAD: u32 = 7919;
const LENGTH_MOST: u32 = 600;
const TAKES_SPREAD: u32 = 31;
const TAKES_MOST: u32 = 97;

/// The made-up voice `voice`'s words in the column `key`.
fn voice_cell(voice: u32, key: &SharedString, names: &HashMap<u32, SharedString>) -> SharedString {
    match key.as_ref() {
        "name" => voice_name(voice, names),
        "language" => LANGUAGES[voice as usize % LANGUAGES.len()].into(),
        "length" => format!("{} s", voice_length(voice)).into(),
        "takes" => (voice * TAKES_SPREAD % TAKES_MOST).to_string().into(),
        _ => PLACES[voice as usize % PLACES.len()].into(),
    }
}

/// The voice's name: as written in the grid, or as made up.
fn voice_name(voice: u32, names: &HashMap<u32, SharedString>) -> SharedString {
    names
        .get(&voice)
        .cloned()
        .unwrap_or_else(|| format!("Stimme {voice:06}").into())
}

fn voice_length(voice: u32) -> u32 {
    voice.wrapping_mul(LENGTH_SPREAD) % LENGTH_MOST
}

/// Sorts the grid's voices by the column `key`, as `order` asks.
fn sort_voices(store: &mut super::Store, key: SharedString, order: Order) {
    let mut voices: Vec<u32> = store.voices.to_vec();
    match key.as_ref() {
        "language" => {
            voices.sort_by_key(|voice| (LANGUAGES[*voice as usize % LANGUAGES.len()], *voice))
        }
        "length" => voices.sort_by_key(|voice| (voice_length(*voice), *voice)),
        _ => {
            let names = &store.voice_names;
            voices.sort_by_cached_key(|voice| (voice_name(*voice, names), *voice));
        }
    }
    if order == Order::Falling {
        voices.reverse();
    }
    store.voices = Rc::new(voices);
    store.voices_sorted = Some((key, order));
    // The rows chosen were places among the rows: sorted anew, they would choose others.
    store.voices_chosen = Rc::default();
}
