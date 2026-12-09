//! Charts (step 7a of the library plan). The line chart: one or more series over the same labels, as lines — or as
//! areas under them —, over faint lines at round values. The bar chart: a value per label as a pill standing up. The
//! pie: shares of a whole as a ring of arcs, the total in its middle. The sparkline: a series as a small line, without
//! axes, beside a figure. The scatter chart: points by two measures, as dots. The heatmap: values in rows and
//! columns, each cell as strong as its value; there ↑ ↓ go from row to row as well.
//!
//! Each chart is one stop for the Tab key: ← → go from label to label (from slice to slice), and what stands there
//! is read out above the chart — in words a screen reader hears too; the pointer over it does the same. The first
//! series wears the ink, the others the palette's series colours ([`Palette::series`]); the accent is never a series.
//! Under reduced motion nothing in a chart moves anyway: it is drawn as it stands.

use std::cell::Cell;
use std::f32::consts::PI;
use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{EDGE, focus_of, grown};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// A chart's height unless asked otherwise, px.
const CHART_HEIGHT: f32 = 200.;
/// The width of the column of values at a chart's left, and the height of the row of labels under it, px.
const VALUES_WIDTH: f32 = 44.;
const LABELS_HEIGHT: f32 = 22.;
/// How many round values a chart's side aims for.
const TICKS: usize = 4;
/// The thickness of a series' line, of a sparkline's, and the side of the dot where the pointer is, px.
const LINE_WIDTH: f32 = 2.;
const SPARK_WIDTH: f32 = 1.5;
const DOT: f32 = 8.;
/// How strongly an area under a line shows.
const AREA_WASH: f32 = 0.12;
/// How much of its room a bar takes; the rest is air between bars.
const BAR_SHARE: f32 = 0.6;
/// How strongly the other bars show while one is lit.
const BAR_DIM: f32 = 0.55;
/// The room between a pie and its legend, px.
const PIE_GAP_BELOW: f32 = 12.;
/// The most labels a line chart writes under itself, and the room each has, px.
const LABELS_MOST: usize = 8;
const LABEL_WIDTH: f32 = 56.;
/// Half the height of a value's words, px: a value stands centred on its line.
const LABEL_HALF: f32 = 8.;
/// A bar's corner, px.
const BAR_CORNER: f32 = 6.;
/// The room between a chart's parts, and the side of a legend's dot, px.
const CHART_GAP: f32 = 8.;
const LEGEND_DOT: f32 = 8.;
/// A pie's side unless asked otherwise, the thickness of its ring, and the gap between slices, px and radians.
const PIE_SIDE: f32 = 160.;
const PIE_RING: f32 = 22.;
const PIE_GAP: f32 = 0.025;
/// How finely an arc of the pie is drawn: pieces for a whole circle.
const PIE_PIECES: f32 = 120.;
/// How much thicker the slice under the pointer or the keys stands, px.
const PIE_LIFT: f32 = 4.;
/// The side of a scatter chart's dot, and of the one lit, px.
const SCATTER_DOT: f32 = 8.;
const SCATTER_LIT: f32 = 12.;
/// How far from a dot the pointer still lights it, px.
const SCATTER_REACH: f32 = 24.;
/// The rim of the card's colour round the lit dot, px.
const SCATTER_RING: f32 = 2.;
/// A heatmap's row height, the gap between its cells and their corner, px; the column of row names, px.
const HEAT_ROW: f32 = 24.;
const HEAT_GAP: f32 = 2.;
const HEAT_CORNER: f32 = 4.;
const HEAT_NAMES: f32 = 72.;
/// How strongly the least of a heatmap's values shows, so that no cell vanishes; the most shows in the full ink.
const HEAT_LEAST: f32 = 0.08;
/// The steps of a heatmap's scale under it, and the side of each, px.
const HEAT_STEPS: usize = 5;
const HEAT_STEP: f32 = 16.;
/// The ring round the cell lit — in the card's colour, neutral as a selection is —, px.
const HEAT_RING: f32 = 2.;
/// A sparkline's size unless asked otherwise, px.
const SPARK_WIDTH_PX: f32 = 96.;
const SPARK_HEIGHT: f32 = 28.;

type Format = Rc<dyn Fn(f32) -> SharedString>;
/// What place a position in a plot (from its upper left corner, in a plot of that size) is over.
type Placed = Rc<dyn Fn(Point<f32>, Size<f32>) -> Option<usize>>;

/// A series of a chart: its name, and a value per label.
#[derive(Clone, Debug)]
pub struct Series {
    name: SharedString,
    values: Vec<f32>,
}

impl Series {
    /// A series named `name` ("Erwähnungen") of `values`, one per label.
    pub fn new(name: impl Into<SharedString>, values: impl IntoIterator<Item = f32>) -> Self {
        Self {
            name: name.into(),
            values: values.into_iter().collect(),
        }
    }
}

/// Round values from at most `low` to at least `high`, about [`TICKS`] of them, a step of 1, 2 or 5 times a power of
/// ten apart: where a chart draws its faint lines.
pub(crate) fn ticks(low: f32, high: f32) -> Vec<f32> {
    let (low, high) = (f64::from(low), f64::from(high));
    let (low, high) = if high > low {
        (low, high)
    } else {
        (low, low + 1.)
    };
    let rough = (high - low) / TICKS as f64;
    // A power of ten, to the whole: 0.1 is 1 / 10, never a float a hair below it.
    let exponent = rough.log10().floor() as i32;
    let power = if exponent >= 0 {
        10f64.powi(exponent)
    } else {
        1. / 10f64.powi(-exponent)
    };
    let factor = [1., 2., 5., 10.]
        .into_iter()
        .find(|factor| factor * power >= rough)
        .unwrap_or(10.);
    let step = factor * power;
    let decimals = (-exponent).max(0) + i32::from(factor == 2.5);
    let round = |value: f64| {
        let scale = 10f64.powi(decimals);
        (value * scale).round() / scale
    };
    let first = (low / step).floor();
    // Up to the first round value at or above the highest: the plot holds every value.
    let mut ticks = Vec::new();
    let mut k = 0.;
    loop {
        let tick = round((first + k) * step);
        ticks.push(if tick == 0. { 0. } else { tick as f32 });
        // Compared as the values were given: 0.3 as an f32 is a hair above 0.3, and must not ask for one more line.
        if tick as f32 >= high as f32 || !tick.is_finite() || ticks.len() > TICKS * 4 {
            break;
        }
        k += 1.;
    }
    ticks
}

/// The place among `count` labels laid evenly across `width` nearest to `x` (from the left).
pub(crate) fn nearest(x: f32, width: f32, count: usize) -> Option<usize> {
    if count == 0 || width <= 0. {
        return None;
    }
    if count == 1 {
        return Some(0);
    }
    let step = width / (count - 1) as f32;
    Some(((x / step).round().max(0.) as usize).min(count - 1))
}

/// The place among `count` bars across `width` that `x` falls on.
fn bar_at(x: f32, width: f32, count: usize) -> Option<usize> {
    if count == 0 || width <= 0. {
        return None;
    }
    Some(((x / width * count as f32).floor().max(0.) as usize).min(count - 1))
}

/// What a chart keeps from frame to frame: the label under the pointer or the keys, and where the plot stands.
#[derive(Default)]
struct ChartState {
    lit: Option<usize>,
    /// Whether the keys lit it: the pointer leaving then leaves it lit.
    by_keys: bool,
    plot: Rc<Cell<Bounds<Pixels>>>,
}

/// The column of round values at a chart's left, each beside its faint line.
fn values_column(ticks: &[f32], format: &Format, palette: &Palette, height: f32) -> Div {
    let (low, high) = (
        ticks.first().copied().unwrap_or(0.),
        ticks.last().copied().unwrap_or(1.),
    );
    let span = if high > low { high - low } else { 1. };
    div()
        .relative()
        .flex_none()
        .w(grown(VALUES_WIDTH))
        .h(grown(height))
        .text_xs()
        .text_color(palette.quiet)
        .children(ticks.iter().map(|tick| {
            div()
                .absolute()
                .right(grown(CHART_GAP))
                .top(relative(1. - (tick - low) / span))
                .mt(grown(-LABEL_HALF))
                .child(format(*tick))
        }))
}

/// Faint lines at `ticks` across the plot.
fn paint_grid(
    bounds: Bounds<Pixels>,
    ticks: &[f32],
    low: f32,
    high: f32,
    colour: Hsla,
    window: &mut Window,
) {
    for tick in ticks {
        let y = bounds.bottom() - bounds.size.height * ((tick - low) / (high - low));
        window.paint_quad(fill(
            Bounds::new(point(bounds.left(), y), size(bounds.size.width, px(1.))),
            colour,
        ));
    }
}

/// A line through `points`, `width` thick.
fn paint_line(points: &[Point<Pixels>], width: f32, colour: Hsla, window: &mut Window) {
    let Some((first, rest)) = points.split_first() else {
        return;
    };
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(*first);
    for at in rest {
        path.line_to(*at);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// The area between `points` and the plot's foot.
fn paint_area(points: &[Point<Pixels>], foot: Pixels, colour: Hsla, window: &mut Window) {
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return;
    };
    let mut path = PathBuilder::fill();
    path.move_to(point(first.x, foot));
    for at in points {
        path.line_to(*at);
    }
    path.line_to(point(last.x, foot));
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// A legend: a dot and a name per series.
fn legend(names: &[SharedString], palette: &Palette) -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap(grown(CHART_GAP * 2.))
        .text_xs()
        .text_color(palette.quiet)
        .children(names.iter().enumerate().map(|(index, name)| {
            div()
                .flex()
                .items_center()
                .gap(grown(CHART_GAP / 2.))
                .child(
                    div()
                        .size(grown(LEGEND_DOT))
                        .rounded_full()
                        .bg(palette.series(index)),
                )
                .child(name.clone())
        }))
}

/// What an arrow, Home or End lights from `lit` among `count`: ← → one on, ↑ ↓ a row of `columns` where there are
/// rows. With nothing lit, ← and ↑ start at the end, → and ↓ at the start. None for another key.
fn stepped_to(
    lit: Option<usize>,
    count: usize,
    columns: Option<usize>,
    key: &str,
) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (key, columns) {
        ("left", _) => lit.map_or(last, |lit| lit.saturating_sub(1)),
        ("right", _) => lit.map_or(0, |lit| (lit + 1).min(last)),
        ("up", Some(columns)) => lit.map_or(last, |lit| lit.checked_sub(columns).unwrap_or(lit)),
        ("down", Some(columns)) => lit.map_or(0, |lit| {
            if lit + columns <= last {
                lit + columns
            } else {
                lit
            }
        }),
        ("home", _) => 0,
        ("end", _) => last,
        _ => return None,
    })
}

/// The frame every chart shares: its name for a screen reader, one stop for the Tab key where ← → move what is lit
/// among `count` — and ↑ ↓ a row of `columns`, where what is lit lies in rows —, the pointer over the plot lighting
/// what it is over (`at` turns a place in the plot into one), and what is lit read out above it.
#[allow(clippy::too_many_arguments)]
fn frame(
    id: &ElementId,
    name: SharedString,
    count: usize,
    columns: Option<usize>,
    state: &Entity<ChartState>,
    readout: SharedString,
    at: Option<Placed>,
    body: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let palette = Palette::of(cx);
    let focus = focus_of(id, window, cx);
    let focused = focus.is_focused(window);
    let (keyed, hovered, left, plot) = (
        state.clone(),
        state.clone(),
        state.clone(),
        Rc::clone(&state.read(cx).plot),
    );
    div()
        .id(id.clone())
        .role(Role::Figure)
        // What is lit is part of its name: a screen reader tells it as the keys move.
        .aria_label(if readout.is_empty() {
            name
        } else {
            SharedString::from(format!("{name}: {readout}"))
        })
        .track_focus(&focus.clone().tab_stop(true))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            window.focus(&focus, cx);
        })
        .flex()
        .flex_col()
        .gap(grown(CHART_GAP))
        .on_key_down(move |event, _, cx| {
            if event.keystroke.modifiers.modified() || count == 0 {
                return;
            }
            let lit = keyed.read(cx).lit;
            let Some(to) = stepped_to(lit, count, columns, event.keystroke.key.as_str()) else {
                return;
            };
            cx.stop_propagation();
            keyed.update(cx, |state, cx| {
                state.lit = Some(to);
                state.by_keys = true;
                cx.notify();
            });
        })
        .when_some(at, |chart, at| {
            chart.on_mouse_move(move |event, _, cx| {
                let bounds = plot.get();
                if !bounds.contains(&event.position) {
                    return;
                }
                let offset = event.position - bounds.origin;
                let to = at(
                    point(f32::from(offset.x), f32::from(offset.y)),
                    size(f32::from(bounds.size.width), f32::from(bounds.size.height)),
                );
                if hovered.read(cx).lit != to {
                    hovered.update(cx, |state, cx| {
                        state.lit = to;
                        state.by_keys = false;
                        cx.notify();
                    });
                }
            })
        })
        .on_hover(move |over, _, cx| {
            if !*over && !left.read(cx).by_keys {
                left.update(cx, |state, cx| {
                    state.lit = None;
                    cx.notify();
                });
            }
        })
        .keyed_ring(focused, window, cx)
        .child(
            div()
                .h(grown(LABELS_HEIGHT))
                .truncate()
                .text_sm()
                .text_color(palette.ink)
                .child(readout),
        )
        .child(body)
}

/// Series over the same labels, as lines.
#[derive(IntoElement)]
pub struct LineChart {
    id: ElementId,
    name: SharedString,
    labels: Vec<SharedString>,
    series: Vec<Series>,
    area: bool,
    height: f32,
    format: Format,
}

impl LineChart {
    /// A chart named `name` for a screen reader ("Erwähnungen je Tag") of `series` over `labels`.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
        series: impl IntoIterator<Item = Series>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            labels: labels.into_iter().map(Into::into).collect(),
            series: series.into_iter().collect(),
            area: false,
            height: CHART_HEIGHT,
            format: Rc::new(|value| SharedString::from(crate::formats::current().figure(value))),
        }
    }

    /// Each line with a wash of its colour under it.
    pub fn area(mut self) -> Self {
        self.area = true;
        self
    }

    /// The plot's height, px.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// How a value is written, on the side and in the readout ("1.284", "48 %").
    pub fn format(mut self, format: impl Fn(f32) -> SharedString + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }
}

impl RenderOnce for LineChart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state =
            window.use_keyed_state((self.id.clone(), "chart"), cx, |_, _| ChartState::default());
        let count = self.labels.len();
        let all = self
            .series
            .iter()
            .flat_map(|series| series.values.iter().take(count).copied());
        let (low, high) = all.fold((0f32, f32::MIN), |(low, high), value| {
            (low.min(value), high.max(value))
        });
        // The foot is never above 0 and the top never below it: the zero line is in sight.
        let ticks = ticks(low, high.max(0.));
        let (low, high) = (
            ticks.first().copied().unwrap_or(0.),
            ticks.last().copied().unwrap_or(1.),
        );
        let lit = state.read(cx).lit.filter(|lit| *lit < count);
        let format = Rc::clone(&self.format);
        let readout: SharedString = match lit {
            Some(lit) => {
                let values: Vec<String> = self
                    .series
                    .iter()
                    .filter_map(|series| {
                        series
                            .values
                            .get(lit)
                            .map(|value| format!("{} {}", series.name, format(*value)))
                    })
                    .collect();
                format!("{}: {}", self.labels[lit], values.join(", ")).into()
            }
            None => SharedString::default(),
        };
        let series: Vec<(Vec<f32>, Hsla)> = self
            .series
            .iter()
            .enumerate()
            .map(|(index, series)| (series.values.clone(), palette.series(index)))
            .collect();
        let (area, grid_colour, noted) = (
            self.area,
            palette.ink.opacity(EDGE / 2.),
            Rc::clone(&state.read(cx).plot),
        );
        let ticks_painted = ticks.clone();
        let plot = canvas(
            move |bounds, _, _| noted.set(bounds),
            move |bounds, (), window, _| {
                paint_grid(bounds, &ticks_painted, low, high, grid_colour, window);
                let place = |index: usize, value: f32| {
                    let x = if count > 1 {
                        bounds.left() + bounds.size.width * (index as f32 / (count - 1) as f32)
                    } else {
                        bounds.left() + bounds.size.width / 2.
                    };
                    point(
                        x,
                        bounds.bottom() - bounds.size.height * ((value - low) / (high - low)),
                    )
                };
                for (values, colour) in &series {
                    let points: Vec<Point<Pixels>> = values
                        .iter()
                        .take(count)
                        .enumerate()
                        .map(|(index, value)| place(index, *value))
                        .collect();
                    if area {
                        paint_area(&points, bounds.bottom(), colour.opacity(AREA_WASH), window);
                    }
                    paint_line(&points, LINE_WIDTH, *colour, window);
                    if let Some(at) = lit.and_then(|lit| points.get(lit)) {
                        let dot = Bounds::centered_at(*at, size(px(DOT), px(DOT)));
                        window.paint_quad(fill(dot, *colour).corner_radii(px(DOT / 2.)));
                    }
                }
                if let Some(lit) = lit {
                    let x = place(lit, low).x;
                    window.paint_quad(fill(
                        Bounds::new(point(x, bounds.top()), size(px(1.), bounds.size.height)),
                        grid_colour,
                    ));
                }
            },
        )
        .flex_1()
        .h(grown(self.height));
        // Every label under its point while they fit; more, and every so many — the readout names each.
        let every = count.div_ceil(LABELS_MOST).max(1);
        let shown_labels: Vec<AnyElement> = self
            .labels
            .iter()
            .enumerate()
            .filter(|(index, _)| index % every == 0 || *index + 1 == count)
            .map(|(index, label)| {
                let x = if count > 1 {
                    index as f32 / (count - 1) as f32
                } else {
                    0.5
                };
                div()
                    .absolute()
                    .left(relative(x))
                    .w(grown(LABEL_WIDTH))
                    .ml(grown(-LABEL_WIDTH / 2.))
                    .flex()
                    .justify_center()
                    .truncate()
                    .child(label.clone())
                    .into_any_element()
            })
            .collect();
        let names: Vec<SharedString> = self
            .series
            .iter()
            .map(|series| series.name.clone())
            .collect();
        let body = div()
            .flex()
            .flex_col()
            .gap(grown(CHART_GAP))
            .child(
                div()
                    .flex()
                    .child(values_column(&ticks, &self.format, &palette, self.height))
                    .child(plot),
            )
            .child(
                div().pl(grown(VALUES_WIDTH)).child(
                    div()
                        .relative()
                        .h(grown(LABELS_HEIGHT))
                        .text_xs()
                        .text_color(palette.quiet)
                        .children(shown_labels),
                ),
            )
            .when(names.len() > 1, |body| body.child(legend(&names, &palette)));
        frame(
            &self.id,
            self.name,
            count,
            None,
            &state,
            readout,
            Some(Rc::new(move |at: Point<f32>, room: Size<f32>| {
                nearest(at.x, room.width, count)
            })),
            body,
            window,
            cx,
        )
    }
}

/// A value per label, as bars standing on 0: a value below 0 has no bar, and the readout still tells it.
#[derive(IntoElement)]
pub struct BarChart {
    id: ElementId,
    name: SharedString,
    labels: Vec<SharedString>,
    values: Vec<f32>,
    height: f32,
    format: Format,
}

impl BarChart {
    /// A chart named `name` for a screen reader ("Aufnahmen je Monat") of a value per label.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
        values: impl IntoIterator<Item = f32>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            labels: labels.into_iter().map(Into::into).collect(),
            values: values.into_iter().collect(),
            height: CHART_HEIGHT,
            format: Rc::new(|value| SharedString::from(crate::formats::current().figure(value))),
        }
    }

    /// The plot's height, px.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// How a value is written, on the side and in the readout.
    pub fn format(mut self, format: impl Fn(f32) -> SharedString + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }
}

impl RenderOnce for BarChart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state =
            window.use_keyed_state((self.id.clone(), "chart"), cx, |_, _| ChartState::default());
        let count = self.labels.len().min(self.values.len());
        let high = self.values.iter().copied().fold(0f32, f32::max);
        let ticks = ticks(0., high);
        let top = ticks.last().copied().unwrap_or(1.);
        let lit = state.read(cx).lit.filter(|lit| *lit < count);
        let readout: SharedString = lit
            .map(|lit| format!("{}: {}", self.labels[lit], (self.format)(self.values[lit])).into())
            .unwrap_or_default();
        let values = self.values.clone();
        let (ink, faint, grid_colour) = (
            palette.series(0),
            palette.series(0).opacity(BAR_DIM),
            palette.ink.opacity(EDGE / 2.),
        );
        let (noted, ticks_painted) = (Rc::clone(&state.read(cx).plot), ticks.clone());
        let plot = canvas(
            move |bounds, _, _| noted.set(bounds),
            move |bounds, (), window, _| {
                paint_grid(bounds, &ticks_painted, 0., top, grid_colour, window);
                if count == 0 {
                    return;
                }
                let room = bounds.size.width / count as f32;
                let width = room * BAR_SHARE;
                for (index, value) in values.iter().take(count).enumerate() {
                    let tall = bounds.size.height * (value.max(0.) / top);
                    let left = bounds.left() + room * index as f32 + (room - width) / 2.;
                    let bar = Bounds::new(point(left, bounds.bottom() - tall), size(width, tall));
                    // A bar rounded only at its top: it stands on the foot of the plot.
                    let corner = px(BAR_CORNER).min(tall / 2.);
                    let colour = if lit.is_none() || lit == Some(index) {
                        ink
                    } else {
                        faint
                    };
                    window.paint_quad(fill(bar, colour).corner_radii(Corners {
                        top_left: corner,
                        top_right: corner,
                        bottom_left: Pixels::ZERO,
                        bottom_right: Pixels::ZERO,
                    }));
                }
            },
        )
        .flex_1()
        .h(grown(self.height));
        let labels = self.labels.iter().take(count).cloned().map(|label| {
            div()
                .flex_1()
                .flex()
                .justify_center()
                .truncate()
                .child(label)
        });
        let body = div()
            .flex()
            .flex_col()
            .gap(grown(CHART_GAP))
            .child(
                div()
                    .flex()
                    .child(values_column(&ticks, &self.format, &palette, self.height))
                    .child(plot),
            )
            .child(
                div()
                    .pl(grown(VALUES_WIDTH))
                    .flex()
                    .text_xs()
                    .text_color(palette.quiet)
                    .children(labels),
            );
        frame(
            &self.id,
            self.name,
            count,
            None,
            &state,
            readout,
            Some(Rc::new(move |at: Point<f32>, room: Size<f32>| {
                bar_at(at.x, room.width, count)
            })),
            body,
            window,
            cx,
        )
    }
}

/// The slice of a pie at `angle` (radians clockwise from the top) among slices of `shares` that sum to 1.
pub(crate) fn slice_at(angle: f32, shares: &[f32]) -> Option<usize> {
    let whole: f32 = shares.iter().sum();
    if !whole.is_finite() || whole <= 0. {
        return None;
    }
    let turn = angle.rem_euclid(2. * PI) / (2. * PI);
    let mut start = 0.;
    for (index, share) in shares.iter().enumerate() {
        if turn < start + share {
            return Some(index);
        }
        start += share;
    }
    shares.len().checked_sub(1)
}

/// Shares of a whole.
#[derive(IntoElement)]
pub struct PieChart {
    id: ElementId,
    name: SharedString,
    slices: Vec<(SharedString, f32)>,
    side: f32,
    format: Format,
}

impl PieChart {
    /// A pie named `name` for a screen reader ("Speicher nach Art") of `slices`, each a name and its amount.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        slices: impl IntoIterator<Item = (impl Into<SharedString>, f32)>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            slices: slices
                .into_iter()
                .map(|(name, amount)| (name.into(), amount.max(0.)))
                .collect(),
            side: PIE_SIDE,
            format: Rc::new(|value| SharedString::from(crate::formats::current().figure(value))),
        }
    }

    /// Its side, px.
    pub fn side(mut self, side: f32) -> Self {
        self.side = side;
        self
    }

    /// How an amount is written, in its middle and in the readout.
    pub fn format(mut self, format: impl Fn(f32) -> SharedString + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }
}

impl RenderOnce for PieChart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state =
            window.use_keyed_state((self.id.clone(), "chart"), cx, |_, _| ChartState::default());
        let count = self.slices.len();
        let total: f32 = self.slices.iter().map(|(_, amount)| amount).sum();
        let shares: Vec<f32> = self
            .slices
            .iter()
            .map(|(_, amount)| if total > 0. { amount / total } else { 0. })
            .collect();
        let lit = state.read(cx).lit.filter(|lit| *lit < count);
        let middle = match lit {
            Some(lit) => (self.format)(self.slices[lit].1),
            None => (self.format)(total),
        };
        let readout: SharedString = lit
            .map(|lit| {
                let (name, amount) = &self.slices[lit];
                format!(
                    "{name}: {} ({:.0} %)",
                    (self.format)(*amount),
                    shares[lit] * 100.
                )
                .into()
            })
            .unwrap_or_default();
        let colours: Vec<Hsla> = (0..count).map(|index| palette.series(index)).collect();
        let (painted, noted) = (shares.clone(), Rc::clone(&state.read(cx).plot));
        let ring = canvas(
            move |bounds, _, _| noted.set(bounds),
            move |bounds, (), window, _| {
                let centre = bounds.center();
                let radius =
                    bounds.size.width.min(bounds.size.height) / 2. - px(PIE_RING / 2. + PIE_LIFT);
                let mut start = -PI / 2.;
                for (index, share) in painted.iter().enumerate() {
                    let sweep = share * 2. * PI;
                    // A slice too thin for its gap is still drawn as a sliver.
                    let gap = PIE_GAP.min(sweep / 4.);
                    let (from, to) = (start + gap, start + sweep - gap);
                    start += sweep;
                    if to <= from {
                        continue;
                    }
                    let lifted = lit == Some(index);
                    let mut path =
                        PathBuilder::stroke(px(PIE_RING + if lifted { PIE_LIFT } else { 0. }));
                    let pieces = ((to - from) / (2. * PI) * PIE_PIECES).ceil().max(1.) as usize;
                    for piece in 0..=pieces {
                        let angle = from + (to - from) * piece as f32 / pieces as f32;
                        let at = point(
                            centre.x + radius * angle.cos(),
                            centre.y + radius * angle.sin(),
                        );
                        if piece == 0 {
                            path.move_to(at);
                        } else {
                            path.line_to(at);
                        }
                    }
                    if let Ok(path) = path.build() {
                        window.paint_path(path, colours[index]);
                    }
                }
            },
        )
        .absolute()
        .inset_0();
        let names: Vec<SharedString> = self.slices.iter().map(|(name, _)| name.clone()).collect();
        let side = self.side;
        let body = div()
            .flex()
            .flex_col()
            .gap(grown(PIE_GAP_BELOW))
            .child(
                div()
                    .relative()
                    .size(grown(side))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(ring)
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(middle),
                    ),
            )
            .child(legend(&names, &palette));
        // Over a pie, the pointer's angle round the middle finds the slice (below), not its place across.
        frame(
            &self.id, self.name, count, None, &state, readout, None, body, window, cx,
        )
        .on_mouse_move({
            let (state, plot, shares) = (state.clone(), Rc::clone(&state.read(cx).plot), shares);
            move |event, _, cx| {
                let bounds = plot.get();
                let offset = event.position - bounds.center();
                let (dx, dy) = (f32::from(offset.x), f32::from(offset.y));
                let outer = f32::from(bounds.size.width.min(bounds.size.height)) / 2.;
                let distance = (dx * dx + dy * dy).sqrt();
                let to = (distance <= outer && distance >= outer - PIE_RING - 2. * PIE_LIFT)
                    .then(|| slice_at(dx.atan2(-dy), &shares))
                    .flatten();
                // Off the ring the pointer lights nothing, and leaves what the keys lit.
                let keys_hold = to.is_none() && state.read(cx).by_keys;
                if state.read(cx).lit != to && !keys_hold {
                    state.update(cx, |state, cx| {
                        state.lit = to;
                        state.by_keys = false;
                        cx.notify();
                    });
                }
            }
        })
    }
}

/// A series as a small line, beside a figure.
#[derive(IntoElement)]
pub struct Sparkline {
    values: Vec<f32>,
    width: f32,
    height: f32,
    index: usize,
}

impl Sparkline {
    /// A sparkline of `values`.
    pub fn new(values: impl IntoIterator<Item = f32>) -> Self {
        Self {
            values: values.into_iter().collect(),
            width: SPARK_WIDTH_PX,
            height: SPARK_HEIGHT,
            index: 0,
        }
    }

    /// Its size, px.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Which series' colour it wears ([`Palette::series`]); unless told, the ink.
    pub fn series(mut self, index: usize) -> Self {
        self.index = index;
        self
    }
}

impl RenderOnce for Sparkline {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colour = Palette::of(cx).series(self.index);
        let values = self.values;
        // It only shows a shape beside words that say the same: a screen reader hears those.
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let (low, high) = values
                    .iter()
                    .fold((f32::MAX, f32::MIN), |(low, high), value| {
                        (low.min(*value), high.max(*value))
                    });
                let count = values.len();
                let inner = bounds.size.height - px(SPARK_WIDTH);
                // A flat series runs through the middle.
                let (low, span) = if high > low {
                    (low, high - low)
                } else {
                    (low - 1., 2.)
                };
                let points: Vec<Point<Pixels>> = values
                    .iter()
                    .enumerate()
                    .map(|(index, value)| {
                        let x = if count > 1 {
                            bounds.left() + bounds.size.width * (index as f32 / (count - 1) as f32)
                        } else {
                            bounds.left()
                        };
                        point(
                            x,
                            bounds.bottom() - px(SPARK_WIDTH / 2.) - inner * ((value - low) / span),
                        )
                    })
                    .collect();
                paint_line(&points, SPARK_WIDTH, colour, window);
            },
        )
        .flex_none()
        .w(grown(self.width))
        .h(grown(self.height))
    }
}

/// Points of a scatter chart: their name, and each an x and a y.
#[derive(Clone, Debug)]
pub struct Points {
    name: SharedString,
    points: Vec<(f32, f32)>,
}

impl Points {
    /// Points named `name` ("Sprecherinnen"), each `(x, y)`.
    pub fn new(
        name: impl Into<SharedString>,
        points: impl IntoIterator<Item = (f32, f32)>,
    ) -> Self {
        Self {
            name: name.into(),
            points: points.into_iter().collect(),
        }
    }
}

/// The places of every point of `series` in the order the keys take them: from left to right, and where two stand
/// over each other from the bottom up. Each is its series and its place in it; a point that is no number is left out.
fn scatter_order(series: &[Points]) -> Vec<(usize, usize)> {
    let mut order: Vec<(usize, usize)> = series
        .iter()
        .enumerate()
        .flat_map(|(at, points)| (0..points.points.len()).map(move |index| (at, index)))
        // A point that is no number has no place: it is left out.
        .filter(|&(at, index)| {
            let (x, y) = series[at].points[index];
            x.is_finite() && y.is_finite()
        })
        .collect();
    order.sort_by(|a, b| {
        let (pa, pb) = (series[a.0].points[a.1], series[b.0].points[b.1]);
        pa.0.total_cmp(&pb.0).then(pa.1.total_cmp(&pb.1))
    });
    order
}

/// Which of `spots` (where the points stand in the plot, px) is nearest to `at`, within `reach`.
fn nearest_spot(at: Point<f32>, spots: &[Point<f32>], reach: f32) -> Option<usize> {
    spots
        .iter()
        .enumerate()
        .map(|(index, spot)| (index, (spot.x - at.x).hypot(spot.y - at.y)))
        .filter(|(_, distance)| *distance <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

/// Where a value stands between `low` and `high`, 0 to 1: the middle where there is no span.
fn share_between(value: f32, low: f32, high: f32) -> f32 {
    if high > low {
        (value - low) / (high - low)
    } else {
        0.5
    }
}

/// Points by two measures each, as dots: x across, y up.
#[derive(IntoElement)]
pub struct ScatterChart {
    id: ElementId,
    name: SharedString,
    series: Vec<Points>,
    axes: Option<(SharedString, SharedString)>,
    height: f32,
    format_x: Format,
    format_y: Format,
}

impl ScatterChart {
    /// A chart named `name` for a screen reader ("Länge und Wörter je Aufnahme") of the points of `series`.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        series: impl IntoIterator<Item = Points>,
    ) -> Self {
        let plain: Format =
            Rc::new(|value| SharedString::from(crate::formats::current().figure(value)));
        Self {
            id: id.into(),
            name: name.into(),
            series: series.into_iter().collect(),
            axes: None,
            height: CHART_HEIGHT,
            format_x: plain.clone(),
            format_y: plain,
        }
    }

    /// The names of its measures, across and up ("Länge", "Wörter"): the readout names each value.
    pub fn axes(mut self, across: impl Into<SharedString>, up: impl Into<SharedString>) -> Self {
        self.axes = Some((across.into(), up.into()));
        self
    }

    /// The plot's height, px.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// How a value across and a value up are written, under it, at its side and in the readout.
    pub fn format(
        mut self,
        across: impl Fn(f32) -> SharedString + 'static,
        up: impl Fn(f32) -> SharedString + 'static,
    ) -> Self {
        self.format_x = Rc::new(across);
        self.format_y = Rc::new(up);
        self
    }
}

impl RenderOnce for ScatterChart {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state =
            window.use_keyed_state((self.id.clone(), "chart"), cx, |_, _| ChartState::default());
        let order = scatter_order(&self.series);
        let count = order.len();
        let all = || {
            self.series
                .iter()
                .flat_map(|series| series.points.iter().copied())
                .filter(|(x, y)| x.is_finite() && y.is_finite())
        };
        let bounds_of = |values: &mut dyn Iterator<Item = f32>| {
            values.fold((f32::MAX, f32::MIN), |(low, high), value| {
                (low.min(value), high.max(value))
            })
        };
        let (x_low, x_high) = bounds_of(&mut all().map(|point| point.0));
        let (y_low, y_high) = bounds_of(&mut all().map(|point| point.1));
        let (x_ticks, y_ticks) = if count == 0 {
            (ticks(0., 1.), ticks(0., 1.))
        } else {
            (ticks(x_low, x_high), ticks(y_low, y_high))
        };
        let span = |ticks: &[f32]| {
            (
                ticks.first().copied().unwrap_or(0.),
                ticks.last().copied().unwrap_or(1.),
            )
        };
        let ((x_low, x_high), (y_low, y_high)) = (span(&x_ticks), span(&y_ticks));
        let lit = state.read(cx).lit.filter(|lit| *lit < count);
        let readout: SharedString = lit
            .map(|lit| {
                let (series, index) = order[lit];
                let (x, y) = self.series[series].points[index];
                let (x, y) = ((self.format_x)(x), (self.format_y)(y));
                let values = match &self.axes {
                    Some((across, up)) => format!("{across} {x}, {up} {y}"),
                    None => format!("{x}, {y}"),
                };
                format!("{}: {values}", self.series[series].name).into()
            })
            .unwrap_or_default();
        // Each point as a share of the plot, in the keys' order: the canvas and the pointer both place them so.
        let shares: Rc<Vec<(Point<f32>, Hsla)>> = Rc::new(
            order
                .iter()
                .map(|&(series, index)| {
                    let (x, y) = self.series[series].points[index];
                    (
                        point(
                            share_between(x, x_low, x_high),
                            1. - share_between(y, y_low, y_high),
                        ),
                        palette.series(series),
                    )
                })
                .collect(),
        );
        let (painted, placed) = (Rc::clone(&shares), Rc::clone(&shares));
        let (grid_colour, noted, ring) = (
            palette.ink.opacity(EDGE / 2.),
            Rc::clone(&state.read(cx).plot),
            palette.card,
        );
        let (y_painted, x_painted) = (y_ticks.clone(), x_ticks.clone());
        let plot = canvas(
            move |bounds, _, _| noted.set(bounds),
            move |bounds, (), window, _| {
                paint_grid(bounds, &y_painted, y_low, y_high, grid_colour, window);
                for tick in &x_painted {
                    let x = bounds.left() + bounds.size.width * share_between(*tick, x_low, x_high);
                    window.paint_quad(fill(
                        Bounds::new(point(x, bounds.top()), size(px(1.), bounds.size.height)),
                        grid_colour,
                    ));
                }
                let spot = |share: Point<f32>| {
                    point(
                        bounds.left() + bounds.size.width * share.x,
                        bounds.top() + bounds.size.height * share.y,
                    )
                };
                for (index, (share, colour)) in painted.iter().enumerate() {
                    if Some(index) == lit {
                        continue;
                    }
                    let dot =
                        Bounds::centered_at(spot(*share), size(px(SCATTER_DOT), px(SCATTER_DOT)));
                    window.paint_quad(fill(dot, *colour).corner_radii(px(SCATTER_DOT / 2.)));
                }
                // The lit dot last, larger, in a rim of the card: over every other.
                if let Some((share, colour)) = lit.and_then(|lit| painted.get(lit)) {
                    let dot =
                        Bounds::centered_at(spot(*share), size(px(SCATTER_LIT), px(SCATTER_LIT)));
                    window.paint_quad(
                        fill(dot, *colour)
                            .corner_radii(px(SCATTER_LIT / 2.))
                            .border_widths(px(SCATTER_RING))
                            .border_color(ring),
                    );
                }
            },
        )
        .flex_1()
        .h(grown(self.height));
        let labels: Vec<AnyElement> = x_ticks
            .iter()
            .map(|tick| {
                div()
                    .absolute()
                    .left(relative(share_between(*tick, x_low, x_high)))
                    .w(grown(LABEL_WIDTH))
                    .ml(grown(-LABEL_WIDTH / 2.))
                    .flex()
                    .justify_center()
                    .truncate()
                    .child((self.format_x)(*tick))
                    .into_any_element()
            })
            .collect();
        let names: Vec<SharedString> = self
            .series
            .iter()
            .map(|series| series.name.clone())
            .collect();
        let body = div()
            .flex()
            .flex_col()
            .gap(grown(CHART_GAP))
            .child(
                div()
                    .flex()
                    .child(values_column(
                        &y_ticks,
                        &self.format_y,
                        &palette,
                        self.height,
                    ))
                    .child(plot),
            )
            .child(
                div().pl(grown(VALUES_WIDTH)).child(
                    div()
                        .relative()
                        .h(grown(LABELS_HEIGHT))
                        .text_xs()
                        .text_color(palette.quiet)
                        .children(labels),
                ),
            )
            .when(names.len() > 1, |body| body.child(legend(&names, &palette)));
        frame(
            &self.id,
            self.name,
            count,
            None,
            &state,
            readout,
            Some(Rc::new(move |at: Point<f32>, room: Size<f32>| {
                let spots: Vec<Point<f32>> = placed
                    .iter()
                    .map(|(share, _)| point(share.x * room.width, share.y * room.height))
                    .collect();
                nearest_spot(at, &spots, SCATTER_REACH)
            })),
            body,
            window,
            cx,
        )
    }
}

/// Values in rows and columns, each cell as strong as its value: the least faint, the most in the full ink.
#[derive(IntoElement)]
pub struct Heatmap {
    id: ElementId,
    name: SharedString,
    rows: Vec<SharedString>,
    columns: Vec<SharedString>,
    values: Vec<Vec<f32>>,
    format: Format,
}

impl Heatmap {
    /// A heatmap named `name` for a screen reader ("Aufnahmen je Wochentag und Stunde") of `values`, a row of them
    /// for each of `rows` ("Mo") with one for each of `columns` ("9 Uhr"). A row short of values leaves its last
    /// cells empty.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        rows: impl IntoIterator<Item = impl Into<SharedString>>,
        columns: impl IntoIterator<Item = impl Into<SharedString>>,
        values: impl IntoIterator<Item = impl IntoIterator<Item = f32>>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            rows: rows.into_iter().map(Into::into).collect(),
            columns: columns.into_iter().map(Into::into).collect(),
            values: values
                .into_iter()
                .map(|row| row.into_iter().collect())
                .collect(),
            format: Rc::new(|value| SharedString::from(crate::formats::current().figure(value))),
        }
    }

    /// How a value is written, in the readout and at the ends of the scale.
    pub fn format(mut self, format: impl Fn(f32) -> SharedString + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }
}

/// How strongly a cell of `value` shows between the heatmap's `low` and `high`.
fn heat(value: f32, low: f32, high: f32) -> f32 {
    HEAT_LEAST + (1. - HEAT_LEAST) * share_between(value, low, high).clamp(0., 1.)
}

/// The cell among `rows` × `columns` a place in the grid of cells (of `room`) stands over.
fn cell_at(at: Point<f32>, room: Size<f32>, rows: usize, columns: usize) -> Option<usize> {
    if rows == 0 || columns == 0 || room.width <= 0. || room.height <= 0. {
        return None;
    }
    if at.x < 0. || at.y < 0. || at.x >= room.width || at.y >= room.height {
        return None;
    }
    let column = ((at.x / room.width * columns as f32) as usize).min(columns - 1);
    let row = ((at.y / room.height * rows as f32) as usize).min(rows - 1);
    Some(row * columns + column)
}

impl RenderOnce for Heatmap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state =
            window.use_keyed_state((self.id.clone(), "chart"), cx, |_, _| ChartState::default());
        let (rows, columns) = (self.rows.len(), self.columns.len());
        let count = rows * columns;
        // A cell without a value, or with one that is no number, is empty.
        let value_of = |cell: usize| {
            self.values
                .get(cell / columns.max(1))
                .and_then(|row| row.get(cell % columns))
                .filter(|value| value.is_finite())
        };
        let (low, high) = (0..count)
            .filter_map(value_of)
            .fold((f32::MAX, f32::MIN), |(low, high), value| {
                (low.min(*value), high.max(*value))
            });
        let (low, high) = if low <= high { (low, high) } else { (0., 1.) };
        let lit = state.read(cx).lit.filter(|lit| *lit < count);
        let format = Rc::clone(&self.format);
        let readout: SharedString = lit
            .map(|lit| {
                let value =
                    value_of(lit).map_or_else(|| SharedString::from("–"), |value| format(*value));
                format!(
                    "{}, {}: {value}",
                    self.rows[lit / columns],
                    self.columns[lit % columns]
                )
                .into()
            })
            .unwrap_or_default();
        let noted = Rc::clone(&state.read(cx).plot);
        let grid = div()
            .relative()
            .flex_1()
            .flex()
            .flex_col()
            .gap(grown(HEAT_GAP))
            .children((0..rows).map(|row| {
                div()
                    .flex()
                    .gap(grown(HEAT_GAP))
                    .h(grown(HEAT_ROW))
                    .children((0..columns).map(|column| {
                        let cell = row * columns + column;
                        div()
                            .flex_1()
                            .h_full()
                            .rounded(grown(HEAT_CORNER))
                            .map(|tile| match value_of(cell) {
                                Some(value) => {
                                    tile.bg(palette.ink.opacity(heat(*value, low, high)))
                                }
                                None => tile.bg(palette.well),
                            })
                            .when(lit == Some(cell), |tile| {
                                tile.border(grown(HEAT_RING)).border_color(palette.card)
                            })
                    }))
            }))
            .child(
                canvas(move |bounds, _, _| noted.set(bounds), |_, (), _, _| {})
                    .absolute()
                    .inset_0(),
            );
        let names = div()
            .flex_none()
            .w(grown(HEAT_NAMES))
            .flex()
            .flex_col()
            .gap(grown(HEAT_GAP))
            .text_xs()
            .text_color(palette.quiet)
            .children(self.rows.iter().map(|name| {
                div()
                    .h(grown(HEAT_ROW))
                    .flex()
                    .items_center()
                    .truncate()
                    .child(name.clone())
            }));
        // Every column's name while they fit; more, and every so many — the readout names each.
        let every = columns.div_ceil(LABELS_MOST).max(1);
        let heads = div()
            .pl(grown(HEAT_NAMES))
            .flex()
            .gap(grown(HEAT_GAP))
            .text_xs()
            .text_color(palette.quiet)
            .children(self.columns.iter().enumerate().map(|(index, name)| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .justify_center()
                    .truncate()
                    .when(index % every == 0, |head| head.child(name.clone()))
            }));
        let scale = div()
            .flex()
            .items_center()
            .gap(grown(CHART_GAP / 2.))
            .text_xs()
            .text_color(palette.quiet)
            .child((self.format)(low))
            .children((0..HEAT_STEPS).map(|step| {
                let strength =
                    HEAT_LEAST + (1. - HEAT_LEAST) * step as f32 / (HEAT_STEPS - 1) as f32;
                div()
                    .size(grown(HEAT_STEP))
                    .rounded(grown(HEAT_CORNER))
                    .bg(palette.ink.opacity(strength))
            }))
            .child((self.format)(high));
        let body = div()
            .flex()
            .flex_col()
            .gap(grown(CHART_GAP))
            .child(div().flex().child(names).child(grid))
            .child(heads)
            .child(scale);
        frame(
            &self.id,
            self.name,
            count,
            Some(columns),
            &state,
            readout,
            Some(Rc::new(move |at: Point<f32>, room: Size<f32>| {
                cell_at(at, room, rows, columns)
            })),
            body,
            window,
            cx,
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{point, size};

    use super::{
        HEAT_LEAST, Points, bar_at, cell_at, heat, nearest, nearest_spot, scatter_order, slice_at,
        stepped_to, ticks,
    };

    #[test]
    fn the_keys_step_along_and_from_row_to_row() {
        assert_eq!(stepped_to(None, 6, None, "right"), Some(0));
        assert_eq!(stepped_to(None, 6, None, "left"), Some(5));
        assert_eq!(stepped_to(Some(5), 6, None, "right"), Some(5));
        assert_eq!(stepped_to(Some(2), 6, None, "up"), None, "no rows, no ↑");
        assert_eq!(stepped_to(Some(4), 6, Some(3), "up"), Some(1));
        assert_eq!(
            stepped_to(Some(1), 6, Some(3), "up"),
            Some(1),
            "the top row stays"
        );
        assert_eq!(stepped_to(Some(1), 6, Some(3), "down"), Some(4));
        assert_eq!(
            stepped_to(Some(4), 6, Some(3), "down"),
            Some(4),
            "the last row stays"
        );
        assert_eq!(stepped_to(Some(3), 6, None, "end"), Some(5));
        assert_eq!(stepped_to(None, 0, None, "right"), None);
    }

    #[test]
    fn a_scatter_chart_goes_from_left_to_right_and_lights_the_dot_nearest() {
        let series = [
            Points::new("a", [(3., 1.), (1., 5.)]),
            Points::new("b", [(2., 0.), (1., 2.)]),
        ];
        assert_eq!(scatter_order(&series), vec![(1, 1), (0, 1), (1, 0), (0, 0)]);
        let holed = [Points::new("a", [(1., f32::NAN), (2., 2.)])];
        assert_eq!(
            scatter_order(&holed),
            vec![(0, 1)],
            "a point that is no number has no place"
        );
        let spots = [point(10., 10.), point(50., 10.)];
        assert_eq!(nearest_spot(point(40., 12.), &spots, 24.), Some(1));
        assert_eq!(
            nearest_spot(point(30., 60.), &spots, 24.),
            None,
            "too far from both"
        );
    }

    #[test]
    fn a_heatmap_finds_its_cell_and_shows_the_least_faintly() {
        let room = size(300., 100.);
        assert_eq!(cell_at(point(0., 0.), room, 2, 3), Some(0));
        assert_eq!(cell_at(point(250., 80.), room, 2, 3), Some(5));
        assert_eq!(cell_at(point(150., 20.), room, 2, 3), Some(1));
        assert_eq!(cell_at(point(301., 20.), room, 2, 3), None);
        assert_eq!(cell_at(point(10., 10.), room, 0, 3), None);
        assert_eq!(heat(0., 0., 10.), HEAT_LEAST);
        assert_eq!(heat(10., 0., 10.), 1.);
        assert!(
            (heat(5., 5., 5.) - (HEAT_LEAST + (1. - HEAT_LEAST) / 2.)).abs() < 1e-6,
            "no span: the middle"
        );
    }

    #[test]
    fn ticks_are_round_and_cover_the_values() {
        assert_eq!(ticks(0., 100.), vec![0., 50., 100.]);
        assert_eq!(ticks(0., 97.), vec![0., 50., 100.]);
        assert_eq!(ticks(0., 350.), vec![0., 100., 200., 300., 400.]);
        assert_eq!(ticks(-5., 5.), vec![-5., 0., 5.]);
        assert_eq!(ticks(0., 0.3), vec![0., 0.1, 0.2, 0.3]);
        assert_eq!(ticks(0., 10.), vec![0., 5., 10.]);
        assert_eq!(ticks(3., 3.), vec![3., 3.5, 4.]);
    }

    #[test]
    fn the_pointer_finds_the_nearest_label_bar_and_slice() {
        assert_eq!(nearest(0., 100., 5), Some(0));
        assert_eq!(nearest(30., 100., 5), Some(1));
        assert_eq!(nearest(100., 100., 5), Some(4));
        assert_eq!(nearest(10., 100., 0), None);
        assert_eq!(bar_at(99., 100., 4), Some(3));
        assert_eq!(slice_at(0.1, &[0.5, 0.5]), Some(0));
        assert_eq!(slice_at(std::f32::consts::PI + 0.1, &[0.5, 0.5]), Some(1));
        assert_eq!(
            slice_at(0.1, &[0., 0.]),
            None,
            "a pie of nothing lights nothing"
        );
    }
}
