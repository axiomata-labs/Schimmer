//! What shows: chips, badges, figures, rows, headings, notices, placeholders and a table.

use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use schimmer::parts::{
    Avatar, Badge, BadgeTone, Chip, Column, Divider, EmptyState, Facts, Figure, Kbd, Key, Notice,
    NoticeTone, Progress, Row, SectionHeading, Skeleton, Spinner, Table, Trend,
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
                    state!("Leer", empty),
                ],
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
