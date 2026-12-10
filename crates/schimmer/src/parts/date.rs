//! Days and times. The calendar: a month of days in weeks under the names of the weekdays, the month and year above
//! with keys to the month before and after. A day chosen wears the ink; a span of days lies in a well between its two
//! ends, which wear the ink; today has a ring of the faint ink. It is one stop for the Tab key: the arrows go from day
//! to day (↑ ↓ by a week), Page Up and Page Down by a month, Home and End to the week's ends, Enter or Space choose the
//! day under the ring; a click chooses too. The date field: a well that shows the day chosen — or the span — and opens
//! the calendar under it; one that may be emptied carries a × while a day is chosen, and Backspace or Delete empty it
//! too ([`DateField::on_clear`]). The time field: hours and minutes in a well, each typed or turned with ↑ ↓.
//!
//! The names of the months and the weekdays are the app's ([`CalendarNames`]), and so is how a day is written in a
//! date field ([`DateField::format`]). Days are chrono's [`NaiveDate`]: an app says what today is
//! ([`Calendar::today`]); without it, today is the day in UTC.

use std::rc::Rc;

use chrono::{Datelike as _, Days, Months, NaiveDate};
use gpui_kit::assets::IconName;
use gpui_kit::base::{Button as BaseButton, HourCycle, TimeField as BaseTimeField, TimeFieldState};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{
    CONTROL_HEIGHT, DISABLED, HOVER_VEIL, Inert as _, Key, Popover, bounds, bounds_hovered,
    focus_of, grown,
};
use crate::formats::{DateOrder, Hours};
use crate::lang::Lang;
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The side of a day, and the room between the weeks, px. Days of a week stand edge to edge: a span's well runs
/// through them unbroken.
const DAY_SIDE: f32 = 36.;
const DAY_GAP: f32 = 2.;
/// How far the month's name stands in, so it lines up with the days' digits, px.
const HEAD_INSET: f32 = 8.;
/// The room between the calendar's head, the weekdays and the weeks, px.
const CALENDAR_GAP: f32 = 8.;
/// The weeks a month is shown in: always six, so the calendar never changes its height.
const WEEKS: usize = 6;
const WEEK: usize = 7;
/// A date field's width unless asked otherwise, and the room beside its words, px.
const DATE_WIDTH: f32 = 220.;
const DATE_LEAD: f32 = 14.;
const DATE_GAP: f32 = 8.;
/// The side of a date field's ×, and how far it stands in from the field's end, px.
const CLEAR: f32 = 22.;
const CLEAR_INSET: f32 = 4.;
/// The room beside a time's digits, and a digit pair's corner, px.
const TIME_PAD: f32 = 12.;
const SEGMENT_PAD: f32 = 4.;
const SEGMENT_CORNER: f32 = 6.;

type Picked = Rc<dyn Fn(NaiveDate, &mut Window, &mut App)>;
type Spanned = Rc<dyn Fn(NaiveDate, Option<NaiveDate>, &mut Window, &mut App)>;
type Cleared = Rc<dyn Fn(&mut Window, &mut App)>;
type Unavailable = Rc<dyn Fn(NaiveDate) -> bool>;
type Format = Rc<dyn Fn(NaiveDate) -> SharedString>;

/// The names a calendar shows, in the app's language.
#[derive(Clone, Debug)]
pub struct CalendarNames {
    months: [SharedString; 12],
    weekdays: [SharedString; 7],
    previous: SharedString,
    next: SharedString,
}

impl Default for CalendarNames {
    /// The names in the app's language (`lang::set`).
    fn default() -> Self {
        let words = crate::lang::words();
        Self::new(
            words.months,
            words.weekdays,
            words.month_before,
            words.month_after,
        )
    }
}

impl CalendarNames {
    /// The names of the `months` from January, the short names of the `weekdays` from Monday ("Mo"), and the names of
    /// the keys to the `previous` and the `next` month ("Voriger Monat").
    pub fn new(
        months: [impl Into<SharedString>; 12],
        weekdays: [impl Into<SharedString>; 7],
        previous: impl Into<SharedString>,
        next: impl Into<SharedString>,
    ) -> Self {
        Self {
            months: months.map(Into::into),
            weekdays: weekdays.map(Into::into),
            previous: previous.into(),
            next: next.into(),
        }
    }

    /// The name of `day`'s month and its year ("November 2026").
    fn month_of(&self, day: NaiveDate) -> SharedString {
        format!("{} {}", self.months[day.month0() as usize], day.year()).into()
    }

    /// `day` as a screen reader says it, in the app's language and as its region orders a day: "21. November 2026",
    /// "21 November 2026", "November 21, 2026".
    fn day(&self, day: NaiveDate) -> SharedString {
        let month = &self.months[day.month0() as usize];
        match (crate::lang::current(), crate::formats::current().order) {
            (Lang::De, _) => format!("{}. {month} {}", day.day(), day.year()),
            (Lang::En, DateOrder::MonthDayYear) => format!("{month} {}, {}", day.day(), day.year()),
            (Lang::En, _) => format!("{} {month} {}", day.day(), day.year()),
        }
        .into()
    }
}

/// What a calendar has chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Chosen {
    #[default]
    Nothing,
    Day(NaiveDate),
    /// A span from its first day, to its last once that is chosen too.
    Span(NaiveDate, Option<NaiveDate>),
}

impl Chosen {
    fn of(start: Option<NaiveDate>, end: Option<NaiveDate>) -> Self {
        match (start, end) {
            (Some(start), end) => Self::Span(start, end),
            (None, Some(end)) => Self::Span(end, None),
            (None, None) => Self::Nothing,
        }
    }

    /// The day the calendar shows first: the one chosen, or the span's first.
    fn anchor(self) -> Option<NaiveDate> {
        match self {
            Self::Nothing => None,
            Self::Day(day) | Self::Span(day, _) => Some(day),
        }
    }

    /// Whether `day` wears the ink: the day chosen, or an end of the span.
    fn ends_at(self, day: NaiveDate) -> bool {
        match self {
            Self::Nothing => false,
            Self::Day(chosen) => chosen == day,
            Self::Span(start, end) => start == day || end == Some(day),
        }
    }

    /// Whether `day` lies inside the span, between its ends.
    fn inside(self, day: NaiveDate) -> bool {
        matches!(self, Self::Span(start, Some(end)) if start < day && day < end)
    }
}

/// The span after `day` is chosen in one that runs from `start` to `end`: a span that is whole, or none, begins anew
/// at `day`; one with only its first day ends at `day` — or, if `day` comes before it, begins there.
pub(crate) fn spanned(
    start: Option<NaiveDate>,
    end: Option<NaiveDate>,
    day: NaiveDate,
) -> (NaiveDate, Option<NaiveDate>) {
    match (start, end) {
        (Some(start), None) => (start.min(day), Some(start.max(day))),
        _ => (day, None),
    }
}

/// The first of `day`'s month.
fn first_of(day: NaiveDate) -> NaiveDate {
    day.with_day(1).unwrap_or(day)
}

/// The days shown for the month of `month`: six weeks from the week's first day (`sunday_first`, or Monday) on or
/// before the month's first.
pub(crate) fn weeks(month: NaiveDate, sunday_first: bool) -> Vec<NaiveDate> {
    let first = first_of(month);
    let back = if sunday_first {
        first.weekday().num_days_from_sunday()
    } else {
        first.weekday().num_days_from_monday()
    };
    // At the first day chrono knows, there is no week before it: the month starts the weeks.
    let start = first
        .checked_sub_days(Days::new(u64::from(back)))
        .unwrap_or(first);
    start.iter_days().take(WEEKS * WEEK).collect()
}

/// Where `key` takes the ring from `at`, in a calendar whose week starts on `sunday_first` or Monday.
pub(crate) fn moved(at: NaiveDate, key: &str, sunday_first: bool) -> Option<NaiveDate> {
    let into_week = if sunday_first {
        at.weekday().num_days_from_sunday()
    } else {
        at.weekday().num_days_from_monday()
    };
    match key {
        "left" => at.checked_sub_days(Days::new(1)),
        "right" => at.checked_add_days(Days::new(1)),
        "up" => at.checked_sub_days(Days::new(WEEK as u64)),
        "down" => at.checked_add_days(Days::new(WEEK as u64)),
        "pageup" => at.checked_sub_months(Months::new(1)),
        "pagedown" => at.checked_add_months(Months::new(1)),
        "home" => at.checked_sub_days(Days::new(u64::from(into_week))),
        "end" => at.checked_add_days(Days::new(u64::from(6 - into_week))),
        _ => None,
    }
}

/// Today in UTC: for an app that does not say what today is where it runs.
fn utc_today() -> NaiveDate {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    chrono::DateTime::from_timestamp(i64::try_from(seconds).unwrap_or(0), 0)
        .map_or(NaiveDate::MIN, |now| now.date_naive())
}

/// What a calendar keeps from frame to frame.
struct CalendarState {
    /// The first of the month shown.
    month: NaiveDate,
    /// The day under the ring of the keys.
    ring: NaiveDate,
    /// The day chosen last time it was drawn: when the app chooses another, the calendar goes there.
    seen: Option<NaiveDate>,
}

/// A month of days to choose from.
#[derive(IntoElement)]
pub struct Calendar {
    id: ElementId,
    names: Rc<CalendarNames>,
    today: Option<NaiveDate>,
    chosen: Chosen,
    sunday_first: bool,
    unavailable: Option<Unavailable>,
    pick: Option<Picked>,
    span: Option<Spanned>,
}

impl Calendar {
    /// A calendar showing `names`, nothing chosen.
    pub fn new(id: impl Into<ElementId>, names: &CalendarNames) -> Self {
        Self {
            id: id.into(),
            names: Rc::new(names.clone()),
            today: None,
            chosen: Chosen::Nothing,
            sunday_first: crate::formats::current().sunday_first,
            unavailable: None,
            pick: None,
            span: None,
        }
    }

    /// The day chosen.
    pub fn chosen(mut self, day: Option<NaiveDate>) -> Self {
        self.chosen = match (day, self.span.is_some()) {
            (None, _) => Chosen::Nothing,
            // A calendar that chooses spans holds the day as a span's first.
            (Some(day), true) => Chosen::Span(day, None),
            (Some(day), false) => Chosen::Day(day),
        };
        self
    }

    /// A span of days chosen: its first day, and its last once that is chosen too. A calendar given a span chooses
    /// spans: see [`Calendar::on_span`].
    pub fn span(mut self, start: Option<NaiveDate>, end: Option<NaiveDate>) -> Self {
        self.chosen = Chosen::of(start, end);
        self
    }

    /// What today is where the app runs.
    pub fn today(mut self, today: NaiveDate) -> Self {
        self.today = Some(today);
        self
    }

    /// Whether the week starts on Sunday rather than Monday.
    pub fn sunday_first(mut self, sunday_first: bool) -> Self {
        self.sunday_first = sunday_first;
        self
    }

    /// Which days cannot be chosen: they are shown fainter, and the keys pass over them without choosing.
    pub fn unavailable(mut self, unavailable: impl Fn(NaiveDate) -> bool + 'static) -> Self {
        self.unavailable = Some(Rc::new(unavailable));
        self
    }

    /// Called with the day a click, Enter or Space chooses.
    pub fn on_pick(mut self, pick: impl Fn(NaiveDate, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }

    /// Called with the span after a day is chosen: a whole span or none begins anew at the day; a span with only its
    /// first day ends there, its ends in order. The calendar chooses spans from then on.
    pub fn on_span(
        mut self,
        span: impl Fn(NaiveDate, Option<NaiveDate>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.span = Some(Rc::new(span));
        if let Chosen::Day(day) = self.chosen {
            self.chosen = Chosen::Span(day, None);
        }
        self
    }
}

/// Chooses `day` in a calendar that has `chosen`: told as a day, or as the span it makes.
fn choose(
    chosen: Chosen,
    day: NaiveDate,
    pick: Option<&Picked>,
    span: Option<&Spanned>,
    window: &mut Window,
    cx: &mut App,
) -> Option<NaiveDate> {
    if let Some(span) = span {
        let (start, end) = match chosen {
            Chosen::Span(start, end) => (Some(start), end),
            Chosen::Day(_) | Chosen::Nothing => (None, None),
        };
        let (start, end) = spanned(start, end, day);
        span(start, end, window, cx);
        Some(start)
    } else if let Some(pick) = pick {
        pick(day, window, cx);
        Some(day)
    } else {
        None
    }
}

/// Notes that the calendar chose `anchor` itself: it stays on the month it shows — a day of the next month's first
/// week does not turn the page under the pointer.
fn chose_here(state: &Entity<CalendarState>, anchor: Option<NaiveDate>, cx: &mut App) {
    if anchor.is_some() {
        state.update(cx, |state, _| state.seen = anchor);
    }
}

impl RenderOnce for Calendar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let today = self.today.unwrap_or_else(utc_today);
        let anchor = self.chosen.anchor();
        let state = window.use_keyed_state((self.id.clone(), "calendar"), cx, |_, _| {
            let day = anchor.unwrap_or(today);
            CalendarState {
                month: first_of(day),
                ring: day,
                seen: anchor,
            }
        });
        // The app chose another day: the calendar goes to its month.
        if state.read(cx).seen != anchor {
            state.update(cx, |state, _| {
                state.seen = anchor;
                if let Some(day) = anchor {
                    state.month = first_of(day);
                    state.ring = day;
                }
            });
        }
        let (month, ring) = {
            let state = state.read(cx);
            (state.month, state.ring)
        };
        let grid_id = ElementId::from((self.id.clone(), "days"));
        let focus = focus_of(&grid_id, window, cx);
        let focused = focus.is_focused(window);
        let (chosen, sunday_first) = (self.chosen, self.sunday_first);
        let usable = {
            let unavailable = self.unavailable.clone();
            move |day: NaiveDate| unavailable.as_ref().is_none_or(|out| !out(day))
        };
        let step = |months: i32, state: &Entity<CalendarState>| {
            let state = state.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                state.update(cx, |state, cx| {
                    let month = if months < 0 {
                        state.month.checked_sub_months(Months::new(1))
                    } else {
                        state.month.checked_add_months(Months::new(1))
                    };
                    if let Some(month) = month {
                        state.month = month;
                        state.ring = month;
                        cx.notify();
                    }
                });
            }
        };
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .pl(grown(HEAD_INSET))
                    .child(self.names.month_of(month)),
            )
            .child(
                div()
                    .flex()
                    .gap(grown(DAY_GAP))
                    .child(
                        Key::icon_only(
                            (self.id.clone(), "previous"),
                            IconName::ChevronLeft,
                            self.names.previous.clone(),
                        )
                        .quiet()
                        .on_click(step(-1, &state)),
                    )
                    .child(
                        Key::icon_only(
                            (self.id.clone(), "next"),
                            IconName::ChevronRight,
                            self.names.next.clone(),
                        )
                        .quiet()
                        .on_click(step(1, &state)),
                    ),
            );
        let weekdays = (0..WEEK).map(|column| {
            let index = if sunday_first {
                (column + WEEK - 1) % WEEK
            } else {
                column
            };
            div()
                .w(grown(DAY_SIDE))
                .flex()
                .justify_center()
                .text_xs()
                .text_color(palette.quiet)
                .child(self.names.weekdays[index].clone())
        });
        let shown = weeks(month, sunday_first);
        let (pick, span) = (self.pick.clone(), self.span.clone());
        let days: Vec<AnyElement> = shown
            .iter()
            .map(|&day| {
                let (pick, span) = (pick.clone(), span.clone());
                let ends = chosen.ends_at(day);
                let inside = chosen.inside(day);
                let open = usable(day);
                let in_month = day.month() == month.month();
                let ink = if ends {
                    palette.chosen_ink
                } else if in_month {
                    palette.ink
                } else {
                    palette.quiet
                };
                let (ringed_state, focus) = (state.clone(), focus.clone());
                div()
                    .id(("day", day.num_days_from_ce().unsigned_abs()))
                    .role(Role::GridCell)
                    .aria_label(self.names.day(day))
                    .aria_selected(ends || inside)
                    .w(grown(DAY_SIDE))
                    .h(grown(DAY_SIDE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .text_sm()
                    .text_color(ink)
                    .when(inside, |cell| cell.rounded_none().bg(palette.well))
                    .when(ends, |cell| {
                        cell.bg(palette.chosen).font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(day == today && !ends, |cell| {
                        cell.border_1()
                            // Today's ring as strong as an empty mark's edge: seen beside a chosen day.
                            .border_color(palette.ink.opacity(palette.mark_edge))
                    })
                    .when(!open, |cell| cell.opacity(DISABLED).cursor_not_allowed())
                    .when(open, |cell| {
                        cell.cursor_pointer()
                            .when(!ends, |cell| {
                                cell.hover(move |style| style.bg(palette.well))
                            })
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                window.focus(&focus, cx);
                                ringed_state.update(cx, |state, cx| {
                                    state.ring = day;
                                    cx.notify();
                                });
                                let anchor =
                                    choose(chosen, day, pick.as_ref(), span.as_ref(), window, cx);
                                chose_here(&ringed_state, anchor, cx);
                            })
                    })
                    .keyed_ring(focused && day == ring, window, cx)
                    .child(day.day().to_string())
                    .into_any_element()
            })
            .collect();
        // A screen reader hears the days in weeks: rows of the grid.
        let mut days = days.into_iter();
        let weeks: Vec<Stateful<Div>> = (0..WEEKS)
            .map(|week| {
                div()
                    .id(("week", week))
                    .role(Role::Row)
                    .flex()
                    .children(days.by_ref().take(WEEK))
            })
            .collect();
        let keyed = state.clone();
        let (pick, span, key_usable) = (self.pick, self.span, usable.clone());
        let grid = div()
            .id(grid_id)
            .role(Role::Grid)
            .aria_label(self.names.month_of(month))
            .track_focus(&focus.clone().tab_stop(true))
            .on_key_down(move |event, window, cx| {
                let keystroke = &event.keystroke;
                if keystroke.modifiers.modified() {
                    return;
                }
                let ring = keyed.read(cx).ring;
                if matches!(keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    if key_usable(ring) {
                        let anchor = choose(chosen, ring, pick.as_ref(), span.as_ref(), window, cx);
                        chose_here(&keyed, anchor, cx);
                    }
                    return;
                }
                if let Some(to) = moved(ring, keystroke.key.as_str(), sunday_first) {
                    cx.stop_propagation();
                    keyed.update(cx, |state, cx| {
                        state.ring = to;
                        state.month = first_of(to);
                        cx.notify();
                    });
                }
            })
            .flex()
            .flex_col()
            .gap(grown(DAY_GAP))
            .children(weeks);
        super::own_width(
            div()
                .id(self.id)
                .flex()
                .flex_col()
                .flex_none()
                .gap(grown(CALENDAR_GAP))
                .child(head)
                .child(div().flex().children(weekdays))
                .child(grid),
        )
    }
}

/// What a date field keeps from frame to frame: whether its calendar is open.
#[derive(Default)]
struct DateFieldState {
    open: bool,
}

/// A field that shows a day, or a span of days, and opens a calendar to choose it.
#[derive(IntoElement)]
pub struct DateField {
    id: ElementId,
    name: SharedString,
    names: CalendarNames,
    chosen: Chosen,
    spans: bool,
    placeholder: SharedString,
    format: Format,
    today: Option<NaiveDate>,
    sunday_first: bool,
    width: f32,
    disabled: bool,
    pick: Option<Picked>,
    span: Option<Spanned>,
    clear: Option<(SharedString, Cleared)>,
}

impl DateField {
    /// A field named `name` for a screen reader ("Abreise") whose calendar shows `names`, nothing chosen.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        names: &CalendarNames,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            names: names.clone(),
            chosen: Chosen::Nothing,
            spans: false,
            placeholder: SharedString::default(),
            format: Rc::new(|day| crate::formats::current().date(day).into()),
            today: None,
            sunday_first: crate::formats::current().sunday_first,
            width: DATE_WIDTH,
            disabled: false,
            pick: None,
            span: None,
            clear: None,
        }
    }

    /// The day chosen.
    pub fn chosen(mut self, day: Option<NaiveDate>) -> Self {
        self.chosen = day.map_or(Chosen::Nothing, Chosen::Day);
        self
    }

    /// A span of days chosen, as [`Calendar::span`]; the field shows both ends.
    pub fn span(mut self, start: Option<NaiveDate>, end: Option<NaiveDate>) -> Self {
        self.chosen = Chosen::of(start, end);
        self.spans = true;
        self
    }

    /// What it shows in the quiet ink while nothing is chosen ("Datum wählen").
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// How a day is written in it; unless told, as the region writes it in figures ("21.11.2026", "11/21/2026" —
    /// [`crate::formats`]).
    pub fn format(mut self, format: impl Fn(NaiveDate) -> SharedString + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }

    /// What today is where the app runs, as [`Calendar::today`].
    pub fn today(mut self, today: NaiveDate) -> Self {
        self.today = Some(today);
        self
    }

    /// Whether the calendar's week starts on Sunday rather than Monday.
    pub fn sunday_first(mut self, sunday_first: bool) -> Self {
        self.sunday_first = sunday_first;
        self
    }

    /// Its width, px.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Whether it cannot be changed: it shows what is chosen, fainter.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the day chosen; the calendar closes.
    pub fn on_pick(mut self, pick: impl Fn(NaiveDate, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }

    /// Called with the span after a day is chosen, as [`Calendar::on_span`]; the calendar closes once the span is
    /// whole.
    pub fn on_span(
        mut self,
        span: impl Fn(NaiveDate, Option<NaiveDate>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.span = Some(Rc::new(span));
        self.spans = true;
        self
    }

    /// It may be emptied: while a day or a span is chosen, a × at its end — named `name` for a screen reader and in
    /// its tooltip ("Fälligkeit entfernen") — calls `clear`, as Backspace or Delete do on the field; the focus stays
    /// on the field.
    pub fn on_clear(
        mut self,
        name: impl Into<SharedString>,
        clear: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.clear = Some((name.into(), Rc::new(clear)));
        self
    }
}

impl RenderOnce for DateField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state = window.use_keyed_state((self.id.clone(), "field"), cx, |_, _| {
            DateFieldState::default()
        });
        let usable = !self.disabled;
        // A field made unusable while open closes: made usable again, it does not open by itself.
        if !usable && state.read(cx).open {
            state.update(cx, |state, _| state.open = false);
        }
        let open = state.read(cx).open;
        let calendar_id = ElementId::from((self.id.clone(), "calendar"));
        let days = focus_of(&ElementId::from((calendar_id.clone(), "days")), window, cx);
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let format = Rc::clone(&self.format);
        let shown: Option<SharedString> = match self.chosen {
            Chosen::Nothing => None,
            Chosen::Day(day) => Some(format(day)),
            Chosen::Span(start, None) => Some(format!("{} –", format(start)).into()),
            Chosen::Span(start, Some(end)) => {
                Some(format!("{} – {}", format(start), format(end)).into())
            }
        };
        let spoken: SharedString = match &shown {
            Some(shown) => format!("{}: {}", self.name, shown).into(),
            None => self.name.clone(),
        };
        let toggling = state.clone();
        // The ×, while something is chosen that may be emptied.
        let clear = self
            .clear
            .filter(|_| usable && !matches!(self.chosen, Chosen::Nothing));
        let cleared = clear.as_ref().map(|(_, clear)| Rc::clone(clear));
        let clear_key = clear.map(|(name, clear)| {
            let id = ElementId::from((self.id.clone(), "clear"));
            let key_focus = focus_of(&id, window, cx);
            let key_focused = key_focus.is_focused(window);
            let back = focus.clone();
            let closing = state.clone();
            let ink = palette.ink;
            BaseButton::new(id)
                .track_focus(&key_focus)
                .accessibility_label(name.clone())
                .tooltip(move |window, cx| super::Tip::new(name.clone()).build(window, cx))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    // The × is gone once emptied: the focus goes back to the field, and an open calendar closes.
                    window.focus(&back, cx);
                    closing.update(cx, |state, cx| {
                        state.open = false;
                        cx.notify();
                    });
                    clear(window, cx);
                })
                .cursor_pointer()
                .hover(move |style| style.bg(ink.opacity(HOVER_VEIL)))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(grown(CLEAR))
                .rounded_full()
                .text_color(palette.quiet)
                .keyed_ring(key_focused, window, cx)
                .child(Icon::new(IconName::Close).xsmall())
        });
        let has_clear = clear_key.is_some();
        let pill = div()
            .id(self.id.clone())
            .role(Role::Button)
            .aria_label(spoken)
            .aria_expanded(open)
            .track_focus(&focus.clone().tab_stop(usable))
            .flex()
            .flex_none()
            .items_center()
            .gap(grown(DATE_GAP))
            .w(grown(self.width))
            .h(grown(CONTROL_HEIGHT))
            .pl(grown(DATE_LEAD))
            .pr(grown(if has_clear { CLEAR_INSET } else { DATE_LEAD }))
            .rounded_full()
            .bg(palette.well)
            .border_1()
            .border_color(bounds(&palette))
            .text_sm()
            .text_color(palette.ink)
            .when(usable, |pill| {
                let keyed = toggling.clone();
                let own = focus.clone();
                pill.cursor_pointer()
                    .hover(move |style| style.border_color(bounds_hovered(&palette)))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        toggling.update(cx, |state, cx| {
                            state.open = !state.open;
                            cx.notify();
                        });
                    })
                    .on_key_down(move |event, window, cx| {
                        let key = event.keystroke.key.as_str();
                        // The keys of the × within are its own: Space and Enter press it, and open nothing.
                        if event.keystroke.modifiers.modified() || !own.is_focused(window) {
                            return;
                        }
                        if matches!(key, "backspace" | "delete")
                            && let Some(cleared) = &cleared
                        {
                            cx.stop_propagation();
                            cleared(window, cx);
                            return;
                        }
                        if matches!(key, "enter" | "space" | "down") {
                            cx.stop_propagation();
                            keyed.update(cx, |state, cx| {
                                state.open = true;
                                cx.notify();
                            });
                        }
                    })
            })
            .when(!usable, |pill| {
                pill.inert().cursor_not_allowed().opacity(DISABLED)
            })
            .keyed_ring(focused, window, cx)
            .child(
                Icon::new(IconName::Calendar)
                    .small()
                    .text_color(palette.quiet),
            )
            .child(match shown {
                Some(shown) => div().flex_1().truncate().child(shown),
                None => div()
                    .flex_1()
                    .truncate()
                    .text_color(palette.quiet)
                    .child(self.placeholder),
            })
            .children(clear_key);
        let closing = state.clone();
        let close = move |cx: &mut App| {
            closing.update(cx, |state, cx| {
                state.open = false;
                cx.notify();
            });
        };
        let (on_pick, on_span) = (close.clone(), close.clone());
        let (pick, span) = (self.pick, self.span);
        let mut calendar = Calendar::new(calendar_id, &self.names)
            .sunday_first(self.sunday_first)
            .when_some(self.today, Calendar::today);
        calendar.chosen = self.chosen;
        let calendar = if self.spans {
            calendar.on_span(move |start, end, window, cx| {
                if end.is_some() {
                    on_span(cx);
                }
                if let Some(span) = &span {
                    span(start, end, window, cx);
                }
            })
        } else {
            calendar.on_pick(move |day, window, cx| {
                on_pick(cx);
                if let Some(pick) = &pick {
                    pick(day, window, cx);
                }
            })
        };
        Popover::new((self.id.clone(), "popover"), self.name, pill, calendar)
            .open(open && usable)
            // Opened, the keys go to the days at once.
            .focus_into(days)
            .on_close(move |_, cx| close(cx))
    }
}

/// A field of hours and minutes, over gpui-base's time field: its state keeps the time, its events tell a change.
#[derive(IntoElement)]
pub struct TimeField {
    id: ElementId,
    state: Entity<TimeFieldState>,
    name: SharedString,
    disabled: bool,
    hours: Option<Hours>,
}

impl TimeField {
    /// A field over `state`, named `name` for a screen reader ("Beginn").
    pub fn new(
        id: impl Into<ElementId>,
        state: &Entity<TimeFieldState>,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            name: name.into(),
            disabled: false,
            hours: None,
        }
    }

    /// Whether it cannot be changed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// How its hours are counted; unless told, as the region and the owner count them ([`crate::formats`]).
    pub fn hours(mut self, hours: Hours) -> Self {
        self.hours = Some(hours);
        self
    }
}

impl RenderOnce for TimeField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let cycle = match self.hours.unwrap_or(crate::formats::current().hours) {
            Hours::TwentyFour => HourCycle::H23,
            Hours::Twelve => HourCycle::H12,
        };
        self.state
            .update(cx, |state, cx| state.set_hour_cycle(cycle, window, cx));
        let typing = self.state.focus_handle(cx);
        let focused = typing.is_focused(window);
        let usable = !self.disabled;
        super::own_width(
            div()
                .id((self.id.clone(), "well"))
                .role(Role::Group)
                .aria_label(self.name)
                .flex_none()
                .h(grown(CONTROL_HEIGHT))
                .px(grown(TIME_PAD))
                .flex()
                .items_center()
                .rounded_full()
                .bg(palette.well)
                .border_1()
                .border_color(bounds(&palette))
                .text_sm()
                .text_color(palette.ink)
                // A press on it is its own, and beside the digits still puts the focus in the field.
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    if usable {
                        window.focus(&typing, cx);
                    }
                })
                .when(!usable, |field| {
                    field.inert().cursor_not_allowed().opacity(DISABLED)
                })
                // A field shows where typing goes however it was focused, as a text field does.
                .keyed_ring(focused, window, cx)
                .child(
                    BaseTimeField::new(self.id, &self.state)
                        .disabled(self.disabled)
                        .flex()
                        .items_center()
                        .render_segment(move |segment, state, _, _| {
                            segment
                                .px(grown(SEGMENT_PAD))
                                .rounded(grown(SEGMENT_CORNER))
                                .when(state.is_selected(), |segment| {
                                    segment.bg(palette.chosen).text_color(palette.chosen_ink)
                                })
                                .into_any_element()
                        }),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use chrono::NaiveDate;
    use gpui_kit::{
        AppContext as _, Bounds, Context, IntoElement, KeyDownEvent, KeyUpEvent, Keystroke,
        ParentElement as _, Render, TestAppContext, VisualTestContext, Window, WindowBounds,
        WindowOptions, div, point, px, size,
    };

    use super::{CalendarNames, DateField, moved, spanned, weeks};
    use crate::testing::Opened as _;

    /// A date field with a day chosen that may be emptied, counting how often it is.
    struct Due {
        cleared: Rc<Cell<usize>>,
    }

    impl Render for Due {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let names = CalendarNames::new(
                ["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"],
                ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
                "Back",
                "On",
            );
            let cleared = Rc::clone(&self.cleared);
            div().child(
                DateField::new("due", "Due", &names)
                    .chosen(Some(day(2026, 11, 26)))
                    .on_pick(|_, _, _| {})
                    .on_clear("Remove the date", move |_, _| {
                        cleared.set(cleared.get() + 1)
                    }),
            )
        }
    }

    #[gpui_kit::test]
    fn a_date_is_emptied_by_backspace_and_by_its_cross(cx: &mut TestAppContext) {
        let cleared = Rc::new(Cell::new(0));
        let given = Rc::clone(&cleared);
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: point(px(0.), px(0.)),
                        size: size(px(400.), px(300.)),
                    })),
                    ..WindowOptions::default()
                };
                gpui_kit::open_window(options, cx, move |_, cx| cx.new(|_| Due { cleared: given }))
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        visual.simulate_keystrokes("tab backspace");
        assert_eq!(cleared.get(), 1, "Backspace on the field empties it");
        visual.simulate_keystrokes("tab");
        visual.update(|window, cx| window.draw(cx).clear(cx));
        let space = visual.update(|_, cx| {
            Keystroke::parse_with_os("space", cx.platform_info().os).expect("a key")
        });
        visual.simulate_event(KeyDownEvent {
            keystroke: space.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        visual.simulate_event(KeyUpEvent { keystroke: space });
        assert_eq!(cleared.get(), 2, "the × empties it");
    }

    fn day(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("a day")
    }

    #[test]
    fn a_month_is_six_weeks_from_the_weeks_first_day() {
        // November 2026 begins on a Sunday.
        let monday_first = weeks(day(2026, 11, 21), false);
        assert_eq!(monday_first.len(), 42);
        assert_eq!(monday_first[0], day(2026, 10, 26));
        assert_eq!(monday_first[6], day(2026, 11, 1));
        let sunday_first = weeks(day(2026, 11, 21), true);
        assert_eq!(sunday_first[0], day(2026, 11, 1));
    }

    #[test]
    fn the_keys_go_by_a_day_a_week_and_a_month() {
        let at = day(2026, 11, 21); // a Saturday
        assert_eq!(moved(at, "right", false), Some(day(2026, 11, 22)));
        assert_eq!(moved(at, "up", false), Some(day(2026, 11, 14)));
        assert_eq!(moved(at, "pagedown", false), Some(day(2026, 12, 21)));
        assert_eq!(
            moved(day(2026, 1, 31), "pagedown", false),
            Some(day(2026, 2, 28))
        );
        assert_eq!(moved(at, "home", false), Some(day(2026, 11, 16)));
        assert_eq!(moved(at, "end", false), Some(day(2026, 11, 22)));
        assert_eq!(moved(at, "home", true), Some(day(2026, 11, 15)));
        assert_eq!(moved(at, "a", false), None);
    }

    #[test]
    fn a_span_begins_ends_in_order_and_begins_anew_once_whole() {
        let (a, b) = (day(2026, 11, 10), day(2026, 11, 20));
        assert_eq!(spanned(None, None, a), (a, None));
        assert_eq!(spanned(Some(a), None, b), (a, Some(b)));
        assert_eq!(
            spanned(Some(b), None, a),
            (a, Some(b)),
            "chosen before its first day"
        );
        assert_eq!(spanned(Some(a), Some(b), b), (b, None));
    }
}
