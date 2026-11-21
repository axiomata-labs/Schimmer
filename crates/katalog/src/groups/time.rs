//! Days and times.

use gpui_kit::assets::IconName;
use gpui_kit::*;
use schimmer::parts::{Calendar, CalendarNames, DateField, NaiveDate, TimeField};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Zeit",
        icon: IconName::Calendar,
        lead: "Tage, Zeiträume und Uhrzeiten.",
        source: include_str!("time.rs"),
        entries: vec![
            Entry {
                title: "Kalender",
                about: "Ein Monat in Wochen; ein Tag oder ein Zeitraum. ← → ↑ ↓, Bild auf und ab.",
                states: vec![
                    state!("Ein Tag", calendar),
                    state!("Zeitraum", calendar_span),
                ],
            },
            Entry {
                title: "Datumsfeld",
                about: "Zeigt den Tag oder den Zeitraum und öffnet den Kalender darunter.",
                states: vec![state!("Tag", date_field), state!("Zeitraum", date_span)],
            },
            Entry {
                title: "Zeitfeld",
                about: "Stunden und Minuten; Ziffern tippen oder ↑ ↓.",
                states: vec![state!("Zeit", time_field)],
            },
        ],
    }
}

/// The names a calendar shows: the app's, in its language.
fn names() -> CalendarNames {
    CalendarNames::new(
        [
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
        ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
        "Voriger Monat",
        "Nächster Monat",
    )
}

/// The day the catalog takes for today, so its pictures stay the same.
fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 21).unwrap_or_default()
}

fn calendar(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, day| store.day = Some(day));
    Calendar::new("calendar", &names())
        .chosen(ctx.store.day)
        .today(today())
        .on_pick(move |day, _, cx| set(day, cx))
        .into_any_element()
}

fn calendar_span(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, (start, end)| store.span = (Some(start), end));
    Calendar::new("calendar-span", &names())
        .span(ctx.store.span.0, ctx.store.span.1)
        .today(today())
        .on_span(move |start, end, _, cx| set((start, end), cx))
        .into_any_element()
}

fn date_field(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, day| store.day = Some(day));
    DateField::new("departure", "Abreise", &names())
        .chosen(ctx.store.day)
        .today(today())
        .format(|day| day.format("%d.%m.%Y").to_string().into())
        .placeholder("Datum wählen")
        .on_pick(move |day, _, cx| set(day, cx))
        .into_any_element()
}

fn date_span(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, (start, end)| store.span = (Some(start), end));
    DateField::new("trip", "Reise", &names())
        .span(ctx.store.span.0, ctx.store.span.1)
        .today(today())
        .width(260.)
        .on_span(move |start, end, _, cx| set((start, end), cx))
        .into_any_element()
}

fn time_field(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    TimeField::new("start", &ctx.store.time, "Beginn").into_any_element()
}
