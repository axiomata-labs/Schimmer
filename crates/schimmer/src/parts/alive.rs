//! A thing where something lives — a card whose task runs, a job at work — drawn with the accent round its edge and a
//! glow that breathes slowly. The same orange as a slab where something lives ([`crate::shell::Palette::alive_edge`]),
//! for a part the size of a card. Under reduced motion it glows still, at full strength.
//!
//! The thing itself is drawn as it is: the edge lies over it and the glow round it, in rings rather than a shadow, so a
//! ground that is not quite opaque shows no orange through it. Neither takes a click, a key or room of its own.
//!
//! The glow says "at work" to the eye only: an app says it in words too, in what the card holds or its name. It
//! stands in what it is put in as a block — a height or a flex given to the thing is given to `Alive`'s box by the app.

use std::time::Duration;

use gpui_kit::*;

use super::{CARD_CORNER, grown_px};
use crate::shell::Palette;

/// How long one breath of the glow takes: slow, so it says "at work" without calling for the eye.
const BREATH: Duration = Duration::from_millis(2600);
/// The faintest the glow and the edge are drawn halfway through a breath, of their full strength.
const FAINTEST: f32 = 0.4;

/// `content` with the accent round its edge and a slow glow, while [`Alive::on`].
///
/// ```ignore
/// Alive::new("task-42", card).on(task.running).rounded(12.)
/// ```
#[derive(IntoElement)]
pub struct Alive {
    id: ElementId,
    content: AnyElement,
    on: bool,
    corner: f32,
}

impl Alive {
    /// `content`, glowing once it is [`Alive::on`]; `id` keeps its breath from frame to frame.
    pub fn new(id: impl Into<ElementId>, content: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            on: false,
            corner: CARD_CORNER,
        }
    }

    /// Whether something lives in it: only then it glows.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// The corner of what it holds, px at the words' own size: the edge follows it. A [`super::Card`]'s by default.
    pub fn rounded(mut self, corner: f32) -> Self {
        self.corner = corner;
        self
    }
}

impl RenderOnce for Alive {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Alive {
            id,
            content,
            on,
            corner,
        } = self;
        if !on {
            return div().relative().child(content).into_any_element();
        }
        let palette = Palette::of(cx);
        let corner = grown_px(corner, window);
        // The edge lies over the thing, the rings of the glow round it: each as far out as it is round.
        let ring = |out: Pixels, colour: Hsla| {
            div()
                .absolute()
                .top(-out)
                .left(-out)
                .right(-out)
                .bottom(-out)
                .rounded(corner + out)
                .border_1()
                .border_color(colour)
        };
        let glow = palette
            .alive_halo()
            .fold(div().absolute().inset_0(), |glow, (out, colour)| {
                glow.child(ring(out, colour))
            });
        let edge = ring(px(0.), palette.alive_edge());
        let still = cx.reduce_motion();
        let breathing = |layer: Div, part: &'static str| -> AnyElement {
            if still {
                layer.into_any_element()
            } else {
                layer
                    .with_animation(
                        (id.clone(), part),
                        Animation::new(BREATH).repeat(),
                        |layer, delta| layer.opacity(breath(delta)),
                    )
                    .into_any_element()
            }
        };
        div()
            .relative()
            .child(content)
            .child(breathing(glow, "glow"))
            .child(breathing(edge, "edge"))
            .into_any_element()
    }
}

/// How strongly it glows at `delta` (0–1) of a breath: fully at the start and the end, [`FAINTEST`] halfway.
fn breath(delta: f32) -> f32 {
    let swing = (delta * std::f32::consts::TAU).cos() * 0.5 + 0.5;
    FAINTEST + (1. - FAINTEST) * swing
}

#[cfg(test)]
mod tests {
    use super::{FAINTEST, breath};

    #[test]
    fn the_glow_breathes_from_full_to_faint_and_back() {
        assert!((breath(0.) - 1.).abs() < 1e-6);
        assert!((breath(0.5) - FAINTEST).abs() < 1e-6);
        assert!((breath(1.) - 1.).abs() < 1e-6);
        assert!(
            (0..=100).all(|step| (FAINTEST..=1.).contains(&breath(step as f32 / 100.))),
            "never brighter than full, never fainter than the faintest"
        );
    }
}
