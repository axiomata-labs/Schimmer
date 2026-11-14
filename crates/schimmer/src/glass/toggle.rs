//! The switch: a well that fills with the accent when on, and a thumb of glass — a capsule, wider than tall — that
//! crosses it like a drop: it stretches on its way and gathers itself at rest, and it widens under a finger that
//! presses it. Focus, the keyboard and what a screen reader hears are gpui-base's.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::{Spring, Switch as BaseSwitch, SwitchTrack, spring};
use gpui_kit::component::ThemeStyled as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::surface::{Tone, mix};

/// The track's width and height, px.
const WIDTH: f32 = 46.;
const HEIGHT: f32 = 26.;
/// The room between the track's edge and the thumb, its border included.
const INSET: f32 = 3.;
/// The thumb at rest: a capsule.
const THUMB_WIDTH: f32 = 24.;
const THUMB: f32 = HEIGHT - 2. * INSET;
/// How far the thumb travels.
const TRAVEL: f32 = WIDTH - 2. * INSET - THUMB_WIDTH;
/// How much the thumb widens while it is pressed.
const PRESSED: f32 = 4.;
/// The name the switch is known by to its thumb, which widens when the switch is pressed.
const GROUP: &str = "switch";

/// The thumb's edge ahead: quick, a little past its place and back.
const LEAD: Spring = Spring::new(Duration::from_millis(260)).with_damping(0.72);
/// The thumb's edge behind, and the colour that fills the track.
const TRAIL: Spring = Spring::new(Duration::from_millis(420)).with_damping(0.95);

/// Where the thumb's left edge is and how wide it is, with its two edges at `lead` and `trail` of its travel: it
/// stretches between them, and never leaves the track however the springs swing.
fn thumb_span(lead: f32, trail: f32) -> (f32, f32) {
    let left = lead.min(trail).clamp(0., TRAVEL);
    let right = (lead.max(trail).clamp(0., TRAVEL) + THUMB_WIDTH).min(TRAVEL + THUMB_WIDTH);
    (left, right - left)
}

/// What is called with the value a click or the keyboard asks for.
type Asked = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A switch. Controlled: `on_click` gets the value asked for, the owner of the state keeps it and draws again.
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    checked: bool,
    disabled: bool,
    label: Option<SharedString>,
    on_click: Option<Asked>,
}

impl Switch {
    /// A switch that is off.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            checked: false,
            disabled: false,
            label: None,
            on_click: None,
        }
    }

    /// Whether it is on.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Whether it can be switched: while it cannot, it shows where it stands, fainter.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// What a screen reader calls it: the switch itself shows no text.
    pub fn named(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Called with the value a click or the keyboard asks for.
    pub fn on_click(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tone = Tone::of(cx);
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let focused = focus.is_focused(window);

        let target = if self.checked { TRAVEL } else { 0. };
        let lead = spring((self.id.clone(), "lead"), target, LEAD, window, cx);
        let trail = spring((self.id.clone(), "trail"), target, TRAIL, window, cx);
        // The accent fills the track as the thumb's slower edge arrives.
        let on = (trail / TRAVEL).clamp(0., 1.);
        let (left, width) = thumb_span(lead, trail);
        // Pressed, the thumb widens towards the side it would go to.
        let pressed_left = if self.checked {
            (left - PRESSED).max(0.)
        } else {
            left
        };

        let well = tone.well();
        let lit = tone.accent;
        let dim = if self.disabled { 0.45 } else { 1.0 };
        let fill = linear_gradient(
            180.,
            linear_color_stop(
                mix(well.top, lit.blend(hsla(0., 0., 1., 0.14)), on).opacity(dim),
                0.,
            ),
            linear_color_stop(mix(well.bottom, lit, on).opacity(dim), 1.),
        );
        let thumb = tone.thumb(on);
        let usable = !self.disabled;

        BaseSwitch::new(self.id.clone())
            .checked(self.checked)
            .disabled(self.disabled)
            .when_some(self.label, |this, label| this.accessibility_label(label))
            .when_some(self.on_click, |this, on_click| {
                // A switch's click is its own: nothing under it gets it too.
                this.on_change(move |next, _, window, cx| {
                    cx.stop_propagation();
                    on_click(&next, window, cx);
                })
            })
            .track_focus(&focus)
            .group(GROUP)
            .flex_none()
            .when(!usable, |this| this.cursor_not_allowed())
            .when(usable, |this| this.cursor_pointer())
            .child(
                SwitchTrack::new((self.id.clone(), "track"))
                    .checked(self.checked)
                    .disabled(self.disabled)
                    .w(px(WIDTH))
                    .h(px(HEIGHT))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .border_1()
                    .border_color(mix(well.edge, lit.opacity(0.6), on).opacity(dim))
                    .p(px(INSET - 1.))
                    .bg(fill)
                    .shadow(well.shadows)
                    .when(usable, |track| {
                        track.hover(|style| style.border_color(tone.ink.opacity(0.28)))
                    })
                    .when(focused, |this| this.focus_ring_style(window, cx))
                    .child(
                        thumb.on(div()
                            .id((self.id.clone(), "thumb"))
                            .relative()
                            .flex_none()
                            .rounded_full()
                            .h(px(THUMB))
                            .w(px(width))
                            .left(px(left))
                            .when(!usable, |thumb| thumb.opacity(0.7))
                            .when(usable, |thumb| {
                                thumb.group_active(GROUP, |style| {
                                    style.w(px(width + PRESSED)).left(px(pressed_left))
                                })
                            })),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{INSET, THUMB_WIDTH, TRAVEL, WIDTH, thumb_span};

    #[test]
    fn the_thumb_fits_the_track_at_both_ends() {
        const { assert!(TRAVEL > 0.) };
        assert!((2. * INSET + THUMB_WIDTH + TRAVEL - WIDTH).abs() < f32::EPSILON);
        assert_eq!(thumb_span(0., 0.), (0., THUMB_WIDTH));
        assert_eq!(thumb_span(TRAVEL, TRAVEL), (TRAVEL, THUMB_WIDTH));
    }

    #[test]
    fn on_its_way_the_thumb_stretches_but_never_leaves_the_track() {
        let (left, width) = thumb_span(TRAVEL, 4.);
        assert_eq!(left, 4.);
        assert!(width > THUMB_WIDTH, "its edge ahead has run off");
        // A spring swinging past either end is held at the track's inside.
        for (lead, trail) in [(TRAVEL + 3., TRAVEL), (-2., 0.), (TRAVEL + 5., -5.)] {
            let (left, width) = thumb_span(lead, trail);
            assert!(left >= 0. && left + width <= TRAVEL + THUMB_WIDTH);
        }
    }
}
