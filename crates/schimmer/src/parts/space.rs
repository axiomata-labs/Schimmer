//! Room. A scroll area with Schimmer's own scrollbar: a thin pill of the faint ink at the edge, shown while the area
//! scrolls or the pointer is over the bar, wider while held; it is gpui-base's scrollbar, dressed. The area is a stop
//! for the Tab key where ↑ ↓ (← → across), Page Up, Page Down, Home and End scroll it. A frame of a fixed shape
//! (aspect ratio): what it holds keeps its width to its height however wide it is drawn. A studio's areas with tabs
//! are [`super::Panes`].
//!
//! A scroll area may follow its end ([`ScrollArea::follow_end`]), as a chat or a log does: while the reader stands at
//! the end, what is added below comes into view; scrolled away, the reader stays where they are and a key brings
//! the end back.

use gpui_kit::base::{Scrollbar, ScrollbarMode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use gpui_kit::assets::IconName;

use super::{Key, grown};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The scrollbar's thumb: its width at rest and while held, how far it stays from the edge, px.
const THUMB: f32 = 6.;
const THUMB_HELD: f32 = 8.;
const THUMB_INSET: f32 = 3.;
/// How strongly the thumb shows at rest and under the pointer: the ink, faint.
const THUMB_REST: f32 = 0.24;
const THUMB_HOVER: f32 = 0.4;
/// How far an arrow scrolls a scroll area, px.
const SCROLL_STEP: f32 = 40.;
/// How near the end a reader still stands at it, px: the layout rounds, so the end is a little wide.
const END_SLACK: f32 = 1.;
/// How far over the bottom the key that brings the end back stands, px.
const END_KEY_INSET: f32 = 12.;

/// An area that scrolls, with Schimmer's scrollbar.
#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    content: AnyElement,
    across: bool,
    height: Option<f32>,
    name: SharedString,
    follow_end: Option<SharedString>,
}

/// Whether a reader at `offset` (GPUI's: zero at the top, more negative further down) stands at the end, where the
/// area could scroll as far as `most`.
fn at_end(offset: Pixels, most: Pixels) -> bool {
    most + offset <= px(END_SLACK)
}

impl ScrollArea {
    /// An area showing `content`, scrolled up and down, named `name` for a screen reader ("Verlauf"): it is a stop
    /// for the Tab key.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            content: content.into_any_element(),
            across: false,
            height: None,
            name: name.into(),
            follow_end: None,
        }
    }

    /// It follows its end, as a chat or a log does: it opens at the end, and while the reader stands there, what is
    /// added below — a message, the words of an answer as they come — comes into view. Scrolled away, the reader stays
    /// where they are, and a key named `end_name` ("Zum Neuesten") brings the end back. Up and down only.
    pub fn follow_end(mut self, end_name: impl Into<SharedString>) -> Self {
        self.follow_end = Some(end_name.into());
        self
    }

    /// Its height, px; unless told, as high as what holds it.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// It scrolls across instead.
    pub fn across(mut self) -> Self {
        self.across = true;
        self
    }
}

/// `bar` in Schimmer's dress: a thin pill of the faint ink, shown while its area scrolls or the pointer is over it,
/// wider while held — for every part that scrolls.
pub(super) fn dressed(bar: Scrollbar, palette: &Palette) -> Scrollbar {
    let thumb = palette.ink.opacity(THUMB_REST);
    let hovered = palette.ink.opacity(THUMB_HOVER);
    bar.mode(ScrollbarMode::Hover).styles(move |styles| {
        styles
            // The track is as wide as the held thumb: a press beside it is the content's.
            .track(|track| {
                track
                    .bg(gpui_kit::transparent_black())
                    .width(px(THUMB_HELD + 2. * THUMB_INSET))
            })
            .thumb(|bar| {
                bar.bg(thumb)
                    .width(px(THUMB))
                    .inset(px(THUMB_INSET))
                    .radius(px(THUMB / 2.))
            })
            .thumb_hover(|bar| bar.bg(hovered))
            .thumb_active(|bar| {
                bar.bg(hovered)
                    .width(px(THUMB_HELD))
                    .radius(px(THUMB_HELD / 2.))
            })
    })
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let handle = window
            .use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        let bar = dressed(
            if self.across {
                Scrollbar::horizontal(&handle)
            } else {
                Scrollbar::vertical(&handle)
            },
            &palette,
        )
        .id((self.id.clone(), "bar"));
        // Whether the reader stood at the end: the offset as the reader left it, against the end as it was last laid
        // out. Content added since is beyond that end, so a reader there is taken along to the new one, before this
        // frame's layout.
        let follow_end = self.follow_end.filter(|_| !self.across);
        let away = follow_end.and_then(|end_name| {
            if at_end(handle.offset().y, handle.max_offset().y) {
                handle.scroll_to_bottom();
                None
            } else {
                Some(end_name)
            }
        });
        let end_key = away.map(|end_name| {
            let back = handle.clone();
            div()
                .absolute()
                .bottom(grown(END_KEY_INSET))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    Key::icon_only((self.id.clone(), "end"), IconName::ArrowDown, end_name)
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            back.scroll_to_bottom();
                            window.refresh();
                        }),
                )
        });
        let focus = super::focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let (scrolled, across) = (handle.clone(), self.across);
        div()
            .relative()
            .w_full()
            .map(|frame| match self.height {
                Some(height) => frame.h(grown(height)),
                None => frame.h_full(),
            })
            .child(
                div()
                    .id(self.id)
                    .role(Role::ScrollView)
                    .aria_label(self.name)
                    .track_focus(&focus.tab_stop(true))
                    .on_key_down(move |event, window, cx| {
                        if event.keystroke.modifiers.modified() {
                            return;
                        }
                        let (offset, most) = (scrolled.offset(), scrolled.max_offset());
                        let page = scrolled.bounds().size;
                        let (now, end, page) = if across {
                            (-offset.x, most.x, page.width)
                        } else {
                            (-offset.y, most.y, page.height)
                        };
                        let (back, on) = if across {
                            ("left", "right")
                        } else {
                            ("up", "down")
                        };
                        let key = event.keystroke.key.as_str();
                        let to = match key {
                            _ if key == back => now - px(SCROLL_STEP),
                            _ if key == on => now + px(SCROLL_STEP),
                            "pageup" => now - page,
                            "pagedown" => now + page,
                            "home" => Pixels::ZERO,
                            "end" => end,
                            _ => return,
                        };
                        cx.stop_propagation();
                        let to = -to.clamp(Pixels::ZERO, end);
                        scrolled.set_offset(if across {
                            point(to, offset.y)
                        } else {
                            point(offset.x, to)
                        });
                        window.refresh();
                    })
                    .keyed_ring(focused, window, cx)
                    .size_full()
                    .map(|area| {
                        if self.across {
                            area.overflow_x_scroll()
                        } else {
                            area.overflow_y_scroll()
                        }
                    })
                    .track_scroll(&handle)
                    .child(self.content),
            )
            .child(div().absolute().inset_0().child(bar))
            .children(end_key)
    }
}

/// A frame of a fixed shape.
#[derive(IntoElement)]
pub struct AspectRatio {
    ratio: f32,
    content: AnyElement,
}

impl AspectRatio {
    /// A frame as wide as what holds it and `ratio` times as wide as it is high (16 / 9), holding `content`, which
    /// fills it.
    pub fn new(ratio: f32, content: impl IntoElement) -> Self {
        Self {
            // A frame of no shape, or a shape inside out, would have no layout: a square stands in.
            ratio: if ratio.is_finite() && ratio > 0. {
                ratio
            } else {
                1.
            },
            content: content.into_any_element(),
        }
    }
}

impl RenderOnce for AspectRatio {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .relative()
            .w_full()
            .aspect_ratio(self.ratio)
            .overflow_hidden()
            .child(div().absolute().inset_0().child(self.content))
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::at_end;

    #[test]
    fn a_reader_stands_at_the_end_where_the_offset_reaches_it_or_nothing_scrolls() {
        assert!(
            at_end(px(0.), px(0.)),
            "an area that does not scroll is at its end"
        );
        assert!(at_end(px(-200.), px(200.)));
        assert!(
            at_end(px(-199.5), px(200.)),
            "the layout's rounding still counts"
        );
        assert!(!at_end(px(-150.), px(200.)), "scrolled away");
        assert!(at_end(px(-200.), px(120.)), "past an end that shrank");
    }
}
