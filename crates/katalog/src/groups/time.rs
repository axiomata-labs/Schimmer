//! Days and times.

use gpui_kit::assets::IconName;
use gpui_kit::*;
use schimmer::parts::{Calendar, CalendarNames, DateField, NaiveDate, TimeField};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Time",
        icon: IconName::Calendar,
        lead: "Days, spans and times of day.",
        source: include_str!("time.rs"),
        entries: vec![
            Entry {
                title: "Calendar",
                about: "A month in weeks; a day or a span. ← → ↑ ↓, Page Up and Down.",
                states: vec![state!("One day", calendar), state!("Span", calendar_span)],
            },
            Entry {
                title: "Date field",
                about: "Shows the day or the span and opens the calendar below. One that may be emptied carries \
                        a × while a day is chosen; Backspace empties it too.",
                states: vec![
                    state!("Day", date_field),
                    state!("Span", date_span),
                    state!("May be emptied", date_cleared),
                ],
            },
            Entry {
                title: "Time field",
                about: "Hours and minutes; type digits or ↑ ↓.",
                states: vec![state!("Time", time_field)],
            },
        ],
    }
}

/// The names a calendar shows: the library's own, in the app's language (`lang::set`); an app may give its own with
/// `CalendarNames::new`.
fn names() -> CalendarNames {
    CalendarNames::default()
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
    DateField::new("departure", "Departure", &names())
        .chosen(ctx.store.day)
        .today(today())
        .format(|day| day.format("%d/%m/%Y").to_string().into())
        .placeholder("Choose a date")
        .on_pick(move |day, _, cx| set(day, cx))
        .into_any_element()
}

fn date_cleared(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let (set, clear) = (
        ctx.set(|store, day| store.due = Some(day)),
        ctx.set(|store, ()| store.due = None),
    );
    DateField::new("due", "Due", &names())
        .chosen(ctx.store.due)
        .today(today())
        .placeholder("No date")
        .on_pick(move |day, _, cx| set(day, cx))
        .on_clear("Remove the date", move |_, cx| clear((), cx))
        .into_any_element()
}

fn date_span(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, (start, end)| store.span = (Some(start), end));
    DateField::new("trip", "Trip", &names())
        .span(ctx.store.span.0, ctx.store.span.1)
        .today(today())
        .width(260.)
        .on_span(move |start, end, _, cx| set((start, end), cx))
        .into_any_element()
}

fn time_field(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    TimeField::new("start", &ctx.store.time, "Start").into_any_element()
}
