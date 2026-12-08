//! Showing more. The gauge: how full something is, as an arc of three quarters of a circle with its value in the
//! middle — the faint ink for the arc's track, the ink for how far it goes. The carousel: a few slides of which one is
//! shown, sliding to the next; keys to the slide before and after at its sides, and a dot per slide under it. It is one
//! stop for the Tab key where ← → go from slide to slide; under reduced motion a slide is there at once.

use std::f32::consts::PI;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::{Spring, spring};
use gpui_kit::*;

use super::{Key, focus_of, grown};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// A gauge's value is told to a screen reader in percent.
const PERCENT: f32 = 100.;
/// A gauge's side unless asked otherwise, and the thickness of its arc, px.
const GAUGE_SIDE: f32 = 120.;
const GAUGE_STROKE: f32 = 10.;
/// The arc runs three quarters of a circle, opening downwards: from 135° to 405°, clockwise.
const ARC_START: f32 = 0.75 * PI;
const ARC_SWEEP: f32 = 1.5 * PI;
/// How finely the arc is drawn: so many straight pieces for the whole sweep.
const ARC_PIECES: usize = 96;
/// How a carousel's slides glide: quick, without a swing.
const SLIDE: Spring = Spring::new(std::time::Duration::from_millis(420)).with_damping(1.);
/// A carousel's height unless asked otherwise, the room between its slides and its dots, and a dot's side, px.
const CAROUSEL_HEIGHT: f32 = 220.;
const DOTS_GAP: f32 = 8.;
const DOT: f32 = 8.;
/// How far the keys stand in from the carousel's sides, px.
const SIDE_INSET: f32 = 8.;
/// A slide's corner, px.
const SLIDE_CORNER: f32 = 16.;

type Picked = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The points of an arc of a circle at `centre` with `radius`, from the start of the sweep to `share` of it.
pub(crate) fn arc(centre: Point<Pixels>, radius: Pixels, share: f32) -> Vec<Point<Pixels>> {
    let pieces = ((ARC_PIECES as f32 * share.clamp(0., 1.)).ceil() as usize).max(1);
    (0..=pieces)
        .map(|piece| {
            let angle = ARC_START + ARC_SWEEP * share.clamp(0., 1.) * piece as f32 / pieces as f32;
            point(
                centre.x + radius * angle.cos(),
                centre.y + radius * angle.sin(),
            )
        })
        .collect()
}

/// How full something is.
#[derive(IntoElement)]
pub struct Gauge {
    id: ElementId,
    name: SharedString,
    value: f32,
    shown: SharedString,
    side: f32,
}

impl Gauge {
    /// A gauge named `name` for a screen reader ("Speicher"), full to `value` (0–1), showing `shown` in its middle
    /// ("72 %").
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        value: f32,
        shown: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            // A value that is no number shows an empty gauge, not a broken one.
            value: if value.is_nan() {
                0.
            } else {
                value.clamp(0., 1.)
            },
            shown: shown.into(),
            side: GAUGE_SIDE,
        }
    }

    /// Its side, px.
    pub fn side(mut self, side: f32) -> Self {
        self.side = side;
        self
    }
}

impl RenderOnce for Gauge {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let (track, ink, value) = (
            palette.ink.opacity(palette.edge),
            palette.chosen,
            self.value,
        );
        div()
            .id(self.id)
            .role(Role::Meter)
            .aria_label(self.name)
            .aria_value(self.shown.clone())
            .aria_numeric_value(f64::from(value * PERCENT))
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(f64::from(PERCENT))
            .relative()
            .flex_none()
            .size(grown(self.side))
            .flex()
            .items_center()
            .justify_center()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        let radius =
                            bounds.size.width.min(bounds.size.height) / 2. - px(GAUGE_STROKE / 2.);
                        let centre = bounds.center();
                        for (share, colour) in [(1., track), (value, ink)] {
                            if share <= 0. {
                                continue;
                            }
                            let mut path = PathBuilder::stroke(px(GAUGE_STROKE));
                            let points = arc(centre, radius, share);
                            path.move_to(points[0]);
                            for at in &points[1..] {
                                path.line_to(*at);
                            }
                            if let Ok(path) = path.build() {
                                window.paint_path(path, colour);
                            }
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.ink)
                    .child(self.shown),
            )
    }
}

/// A few slides, one shown.
#[derive(IntoElement)]
pub struct Carousel {
    id: ElementId,
    name: SharedString,
    slides: Vec<AnyElement>,
    shown: usize,
    height: f32,
    previous: SharedString,
    next: SharedString,
    slide_name: Option<Rc<dyn Fn(usize) -> SharedString>>,
    pick: Option<Picked>,
}

impl Carousel {
    /// A carousel named `name` for a screen reader ("Bilder") of `slides`, the first shown; `previous` and `next` name
    /// the keys at its sides ("Voriges Bild").
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        slides: impl IntoIterator<Item = AnyElement>,
        previous: impl Into<SharedString>,
        next: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            slides: slides.into_iter().collect(),
            shown: 0,
            height: CAROUSEL_HEIGHT,
            previous: previous.into(),
            next: next.into(),
            slide_name: None,
            pick: None,
        }
    }

    /// The slide shown.
    pub fn shown(mut self, shown: usize) -> Self {
        self.shown = shown;
        self
    }

    /// Its height, px.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// What a screen reader hears for a slide's dot, from the slide counted from 1 ("Bild 2"); unless told, its
    /// number.
    pub fn slide_name(mut self, name: impl Fn(usize) -> SharedString + 'static) -> Self {
        self.slide_name = Some(Rc::new(name));
        self
    }

    /// Called with the slide a key, a dot or an arrow asks for.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

impl RenderOnce for Carousel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let count = self.slides.len();
        let shown = self.shown.min(count.saturating_sub(1));
        let target = shown as f32;
        let at = if cx.reduce_motion() {
            target
        } else {
            spring((self.id.clone(), "slide"), target, SLIDE, window, cx)
        };
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        // A key that reaches the first or the last slide is no way on: the focus goes to the slides, not stays on a
        // key that cannot be pressed.
        let go = |to: Option<usize>, pick: Option<Picked>| {
            let focus = focus.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                if let (Some(to), Some(pick)) = (to, &pick) {
                    if to == 0 || to + 1 == count {
                        window.focus(&focus, cx);
                    }
                    pick(to, window, cx);
                }
            }
        };
        let before = shown.checked_sub(1);
        let after = (shown + 1 < count).then_some(shown + 1);
        // Only the slides in sight, or on their way into it, are drawn: what lies beyond takes no focus nor clicks.
        let slides = self
            .slides
            .into_iter()
            .enumerate()
            .filter(|(index, _)| (*index as f32 - at).abs() < 1.)
            .map(|(index, slide)| {
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .w_full()
                    .left(relative(index as f32 - at))
                    .rounded(grown(SLIDE_CORNER))
                    .overflow_hidden()
                    .child(slide)
            });
        let dots: Vec<AnyElement> = (0..count)
            .map(|index| {
                let name = self.slide_name.as_ref().map_or_else(
                    || SharedString::from((index + 1).to_string()),
                    |name| name(index + 1),
                );
                let pick = self.pick.clone();
                div()
                    .id((self.id.clone(), SharedString::from(format!("dot-{index}"))))
                    .role(Role::Button)
                    .aria_label(name)
                    .aria_selected(index == shown)
                    .size(grown(DOT))
                    .rounded_full()
                    .bg(if index == shown {
                        palette.ink
                    } else {
                        palette.ink.opacity(palette.mark_edge)
                    })
                    .cursor_pointer()
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        if let Some(pick) = &pick {
                            pick(index, window, cx);
                        }
                    })
                    .into_any_element()
            })
            .collect();
        let keyed = self.pick.clone();
        div()
            .id(self.id.clone())
            .role(Role::Group)
            .aria_label(self.name.clone())
            .w_full()
            .flex()
            .flex_col()
            .gap(grown(DOTS_GAP))
            .child(
                div()
                    .id((self.id.clone(), "slides"))
                    .role(Role::Group)
                    .aria_label(self.name.clone())
                    .aria_value(SharedString::from(format!("{} / {count}", shown + 1)))
                    .track_focus(&focus.clone().tab_stop(true))
                    .on_key_down(move |event, window, cx| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        let to = match event.keystroke.key.as_str() {
                            "left" => before,
                            "right" => after,
                            _ => return,
                        };
                        cx.stop_propagation();
                        if let (Some(to), Some(pick)) = (to, &keyed) {
                            pick(to, window, cx);
                        }
                    })
                    .relative()
                    .w_full()
                    .h(grown(self.height))
                    .overflow_hidden()
                    .rounded(grown(SLIDE_CORNER))
                    .keyed_ring(focused, window, cx)
                    .children(slides)
                    .child(
                        div()
                            .absolute()
                            .left(grown(SIDE_INSET))
                            .top_0()
                            .bottom_0()
                            .flex()
                            .items_center()
                            .child(
                                Key::icon_only(
                                    (self.id.clone(), "previous"),
                                    IconName::ChevronLeft,
                                    self.previous,
                                )
                                .disabled(before.is_none())
                                .on_click(go(before, self.pick.clone())),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .right(grown(SIDE_INSET))
                            .top_0()
                            .bottom_0()
                            .flex()
                            .items_center()
                            .child(
                                Key::icon_only(
                                    (self.id.clone(), "next"),
                                    IconName::ChevronRight,
                                    self.next,
                                )
                                .disabled(after.is_none())
                                .on_click(go(after, self.pick)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .justify_center()
                    .gap(grown(DOTS_GAP))
                    .children(dots),
            )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{point, px};

    use super::arc;

    #[test]
    fn the_arc_starts_bottom_left_and_a_full_one_ends_bottom_right() {
        let points = arc(point(px(0.), px(0.)), px(10.), 1.);
        let (first, last) = (points[0], points[points.len() - 1]);
        assert!(first.x < px(0.) && first.y > px(0.), "{first:?}");
        assert!(last.x > px(0.) && last.y > px(0.), "{last:?}");
        assert!((f32::from(first.y) - f32::from(last.y)).abs() < 0.01);
        assert_eq!(arc(point(px(0.), px(0.)), px(10.), 0.).len(), 2);
    }
}
