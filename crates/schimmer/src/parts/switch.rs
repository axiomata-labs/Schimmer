//! The switch: a well with a round thumb that crosses it. On, the well fills with the ink and the thumb wears the
//! ink's opposite — what is on is chosen, and what is chosen wears the ink (Q14). The thumb travels on a spring, at
//! once where motion is to be spared.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::base::{Spring, Switch as BaseSwitch, SwitchTrack, spring};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{DISABLED, HALFWAY, Inert as _, focus_of, grown, track};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The track, px.
const WIDTH: f32 = 44.;
const HEIGHT: f32 = 26.;
/// The room between the track's edge and the thumb, px.
const INSET: f32 = 3.;
const THUMB: f32 = HEIGHT - 2. * INSET;
/// How far the thumb travels, px.
const TRAVEL: f32 = WIDTH - 2. * INSET - THUMB;
/// The thumb's way across: quick, a little past its place and back.
const GLIDE: Spring = Spring::new(Duration::from_millis(280)).with_damping(0.78);

type Asked = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A switch. Controlled: `on_click` gets the value asked for; the owner of the state keeps it and draws again.
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    on: bool,
    disabled: bool,
    name: SharedString,
    on_click: Option<Asked>,
}

impl Switch {
    /// A switch named `name` for a screen reader — it shows no text itself; its label stands beside it.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            on: false,
            disabled: false,
            name: name.into(),
            on_click: None,
        }
    }

    /// Whether it is on.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Whether it cannot be switched: it shows where it stands, fainter.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the value a click, Enter or Space asks for: the part's change, named `on_click` as gpui-kit's own
    /// and in every part that is turned on and off (`Switch`, `Check`, `Chip`). It keeps no value of its own: the app
    /// sets the one it was told.
    pub fn on_click(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let target = if self.on { TRAVEL } else { 0. };
        let left = spring((self.id.clone(), "thumb"), target, GLIDE, window, cx).clamp(0., TRAVEL);
        let lit = left / TRAVEL;
        let usable = !self.disabled;
        // The well fills with the ink as the thumb arrives; the thumb turns from the card's colour to the ink's
        // opposite.
        let track = if lit > HALFWAY {
            palette.chosen
        } else {
            track(&palette)
        };
        let thumb = if lit > HALFWAY {
            palette.chosen_ink
        } else {
            palette.card
        };
        BaseSwitch::new(self.id.clone())
            .checked(self.on)
            .disabled(self.disabled)
            .accessibility_label(self.name)
            .when_some(self.on_click.filter(|_| usable), |switch, on_click| {
                // A switch's click is its own: nothing under it gets it too.
                switch.on_change(move |next, _, window, cx| {
                    cx.stop_propagation();
                    on_click(&next, window, cx);
                })
            })
            .track_focus(&focus)
            .flex_none()
            .when(usable, |switch| switch.cursor_pointer())
            .when(!usable, |switch| {
                switch.inert().cursor_not_allowed().opacity(DISABLED)
            })
            .child(
                SwitchTrack::new((self.id.clone(), "track"))
                    .checked(self.on)
                    .disabled(self.disabled)
                    .relative()
                    .w(grown(WIDTH))
                    .h(grown(HEIGHT))
                    .rounded_full()
                    .bg(track)
                    // Off, the well alone would hardly show on a light slab: its edge says where it is.
                    .when(lit <= HALFWAY, |track| {
                        track
                            .border_1()
                            .border_color(palette.ink.opacity(palette.mark_edge))
                    })
                    .keyed_ring(focused, window, cx)
                    .child(
                        div()
                            .absolute()
                            .top(grown(INSET))
                            .left(grown(INSET + left))
                            .size(grown(THUMB))
                            .rounded_full()
                            .bg(thumb)
                            .shadow(palette.float_shadow()),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{HEIGHT, INSET, THUMB, TRAVEL, WIDTH};

    #[test]
    fn the_thumb_fits_the_track_at_both_ends() {
        const { assert!(TRAVEL > 0.) };
        assert!((2. * INSET + THUMB + TRAVEL - WIDTH).abs() < f32::EPSILON);
        assert!((2. * INSET + THUMB - HEIGHT).abs() < f32::EPSILON);
    }
}
