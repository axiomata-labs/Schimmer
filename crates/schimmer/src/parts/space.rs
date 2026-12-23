//! Room. A scroll area with Schimmer's own scrollbar: a thin pill of the faint ink at the edge, shown while the area
//! scrolls or the pointer is over the bar, wider while held; it is gpui-base's scrollbar, dressed. The area is a stop
//! for the Tab key where ↑ ↓ (← → across), Page Up, Page Down, Home and End scroll it. A frame of a fixed shape
//! (aspect ratio): what it holds keeps its width to its height however wide it is drawn. A studio's areas with tabs
//! are [`super::Panes`].
//!
//! A scroll area may follow its end ([`ScrollArea::follow_end`]), as a chat or a log does: while the reader stands at
//! the end, what is added below comes into view; scrolled away, the reader stays where they are and a key brings
//! the end back. An app that keeps the area's handle ([`ScrollArea::track`]) scrolls to a place in it, and one that
//! listens ([`ScrollArea::on_end`]) knows whether the reader stands at the end.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::{Scrollbar, ScrollbarMode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{CONTROL_HEIGHT, Key, grown, grown_px};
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
pub(super) const SCROLL_STEP: f32 = 40.;
/// How near the end a reader still stands at it, px: the layout rounds, so the end is a little wide.
const END_SLACK: f32 = 1.;
/// How far over the bottom the key that brings the end back stands, px.
const END_KEY_INSET: f32 = 12.;
/// The least height of an area that shows that key: the key and as much again to read, px.
const END_KEY_LEAST: f32 = 2. * (CONTROL_HEIGHT + END_KEY_INSET);
/// How far from an area's edges a place is seen well, of its height.
const SIGHT_SHARE: f32 = 0.125;

/// An area that scrolls, with Schimmer's scrollbar.
#[derive(IntoElement)]
pub struct ScrollArea {
    id: ElementId,
    content: AnyElement,
    across: bool,
    height: Height,
    name: SharedString,
    follow_end: Option<SharedString>,
    track: Option<ScrollHandle>,
    on_end: Option<Told>,
}

/// How high a scroll area is, px at the words' own size.
#[derive(Clone, Copy)]
enum Height {
    /// As high as what holds it.
    Full,
    Fixed(f32),
    /// As high as its content, at most this.
    Most(f32),
}

pub(super) type Told = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Whether a reader at `offset` (GPUI's: zero at the top, more negative further down) stands at the end, where the
/// area could scroll as far as `most`.
pub(super) fn at_end(offset: Pixels, most: Pixels) -> bool {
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
            height: Height::Full,
            name: name.into(),
            follow_end: None,
            track: None,
            on_end: None,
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
        self.height = Height::Fixed(height);
        self
    }

    /// As high as its content, at most `most` px: beyond that it scrolls. In place of [`Self::height`]; for an area
    /// that scrolls up and down.
    pub fn max_height(mut self, most: f32) -> Self {
        self.height = Height::Most(most);
        self
    }

    /// Scrolls by `handle`, which the app keeps, in place of one of its own: the app reads where the reader stands
    /// and scrolls to a place in the content. What [`Self::follow_end`] does stays the same.
    pub fn track(mut self, handle: &ScrollHandle) -> Self {
        self.track = Some(handle.clone());
        self
    }

    /// Called when the reader comes to the end (`true`) or leaves it (`false`), after the frame that shows it; first
    /// once the area has been laid out. An area that has nothing to scroll is at its end.
    pub fn on_end(mut self, told: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_end = Some(Rc::new(told));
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

/// Scrolls `area` as `key` asks — ↑ ↓ (← → where it goes `across`), Page Up, Page Down, Home and End —, and says
/// whether it was one of them.
pub(super) fn scrolled_by(area: &ScrollHandle, across: bool, key: &str) -> bool {
    let (offset, most) = (area.offset(), area.max_offset());
    let page = area.bounds().size;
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
    let to = match key {
        _ if key == back => now - px(SCROLL_STEP),
        _ if key == on => now + px(SCROLL_STEP),
        "pageup" => now - page,
        "pagedown" => now + page,
        "home" => Pixels::ZERO,
        "end" => end,
        _ => return false,
    };
    let to = -to.clamp(Pixels::ZERO, end);
    area.set_offset(if across {
        point(to, offset.y)
    } else {
        point(offset.x, to)
    });
    true
}

/// Brings `place`, given in the window, into sight in the area that scrolls by `scroll` ([`ScrollArea::track`]): to its
/// middle, where it is not to be seen well already. Says whether it scrolled; the next frame shows it. Called while the
/// content is laid out ([`super::Sought::on_place`]) or from a handler, once for each place an app goes to.
pub fn into_sight(
    scroll: &ScrollHandle,
    place: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let before = scroll.offset();
    let most = scroll.max_offset().y.max(Pixels::ZERO);
    let Some(down) = offset_showing(scroll.bounds(), place, before.y, most) else {
        return false;
    };
    scroll.set_offset(point(before.x, down));
    window.defer(cx, |window, _| window.refresh());
    true
}

/// Whether `place` stands in `area` and not close to its edges.
pub(super) fn seen_well(area: Bounds<Pixels>, place: Bounds<Pixels>) -> bool {
    let room = area.size.height * SIGHT_SHARE;
    place.top() >= area.top() + room && place.bottom() <= area.bottom() - room
}

/// The offset that brings `place` to the middle of `area`, whose offset is `now` and which scrolls as far as `most`;
/// none where the place is seen well already or the area cannot scroll nearer to it.
pub(super) fn offset_showing(
    area: Bounds<Pixels>,
    place: Bounds<Pixels>,
    now: Pixels,
    most: Pixels,
) -> Option<Pixels> {
    if seen_well(area, place) {
        return None;
    }
    let down = (now + area.center().y - place.center().y).clamp(-most, Pixels::ZERO);
    (down != now).then_some(down)
}

/// The name a test finds the key by that brings the end back.
pub(super) const END_KEY: &str = "to-the-end";

/// Whether an area `height` high has room for the key that brings its end back: in a lower one it would lie over most
/// of what there is to read.
pub(super) fn has_room_for_the_end_key(height: Pixels, window: &Window) -> bool {
    height >= grown_px(END_KEY_LEAST, window)
}

/// The key over the bottom of the area `id`, named `name`, that brings its end back as `goes` does.
pub(super) fn end_key(id: &ElementId, name: SharedString, goes: impl Fn() + 'static) -> AnyElement {
    div()
        .debug_selector(|| END_KEY.into())
        .absolute()
        .bottom(grown(END_KEY_INSET))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(
            Key::icon_only((id.clone(), "end"), IconName::ArrowDown, name).on_click(
                move |_, window, cx| {
                    cx.stop_propagation();
                    goes();
                    window.refresh();
                },
            ),
        )
        .into_any_element()
}

/// Tells `told` once the area `id` has been laid out with its reader at the end or away from it, as `at_end` says then,
/// where that changed.
pub(super) fn telling_the_end(
    id: &ElementId,
    at_end: impl Fn() -> bool + 'static,
    told: Told,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let last = window
        .use_keyed_state((id.clone(), "told"), cx, |_, _| {
            Rc::new(Cell::new(None::<bool>))
        })
        .read(cx)
        .clone();
    // Laid out after what scrolls: the offset and the end are this frame's.
    canvas(
        move |_, window, cx| {
            let now = at_end();
            if last.replace(Some(now)) != Some(now) {
                window.defer(cx, move |window, cx| told(now, window, cx));
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_0()
    .into_any_element()
}

impl RenderOnce for ScrollArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let own = window
            .use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        let handle = self.track.unwrap_or(own);
        let told = self.on_end.map(|told| {
            let (handle, across) = (handle.clone(), self.across);
            let now = move || {
                let (offset, most) = (handle.offset(), handle.max_offset());
                if across {
                    at_end(offset.x, most.x)
                } else {
                    at_end(offset.y, most.y)
                }
            };
            telling_the_end(&self.id, now, told, window, cx)
        });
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
        let height = handle.bounds().size.height;
        let roomy = has_room_for_the_end_key(height, window);
        // The key goes by the height the area had: another one asks for another look.
        let settling = follow_end.is_some().then(|| {
            let handle = handle.clone();
            canvas(
                move |_, window, cx| {
                    let height = handle.bounds().size.height;
                    if has_room_for_the_end_key(height, window) != roomy {
                        window.defer(cx, |window, _| window.refresh());
                    }
                },
                |_, (), _, _| {},
            )
            .absolute()
            .size_0()
        });
        let away = follow_end.and_then(|end_name| {
            if at_end(handle.offset().y, handle.max_offset().y) {
                handle.scroll_to_bottom();
                None
            } else {
                Some(end_name)
            }
        });
        let away = away.filter(|_| roomy);
        let end_key = away.map(|end_name| {
            let back = handle.clone();
            end_key(&self.id, end_name, move || back.scroll_to_bottom())
        });
        let focus = super::focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let (scrolled, across) = (handle.clone(), self.across);
        div()
            .relative()
            .w_full()
            .map(|frame| match self.height {
                Height::Full => frame.h_full(),
                Height::Fixed(height) => frame.h(grown(height)),
                Height::Most(most) => frame.flex().flex_col().max_h(grown(most)),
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
                        if scrolled_by(&scrolled, across, event.keystroke.key.as_str()) {
                            cx.stop_propagation();
                            window.refresh();
                        }
                    })
                    .keyed_ring(focused, window, cx)
                    .map(|area| match self.height {
                        Height::Most(_) => area.w_full().min_h_0(),
                        Height::Full | Height::Fixed(_) => area.size_full(),
                    })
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
            .children(told)
            .children(settling)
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
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement,
        ParentElement as _, Pixels, Render, ScrollHandle, Styled as _, TestAppContext,
        VisualTestContext, Window, WindowOptions, div, point, px, size,
    };

    use super::{ScrollArea, at_end, into_sight};
    use crate::testing::Opened as _;

    /// A line's height, and the most the area is high, px.
    const LINE: f32 = 20.;
    const MOST: f32 = 100.;

    struct Page {
        lines: usize,
        handle: ScrollHandle,
        told: Rc<RefCell<Vec<bool>>>,
        follows: bool,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let lines = div().children((0..self.lines).map(|_| div().h(px(LINE))));
            let told = Rc::clone(&self.told);
            let area = ScrollArea::new("area", "Verlauf", lines)
                .max_height(MOST)
                .track(&self.handle)
                .on_end(move |at_end, _, _| told.borrow_mut().push(at_end));
            let area = if self.follows {
                area.follow_end("Zum Neuesten")
            } else {
                area
            };
            div()
                .w(px(200.))
                .child(div().debug_selector(|| "area".into()).child(area))
        }
    }

    fn opened(lines: usize, cx: &mut TestAppContext) -> (VisualTestContext, Entity<Page>) {
        let made: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
        let making = Rc::clone(&made);
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    let page = cx.new(|_| Page {
                        lines,
                        handle: ScrollHandle::new(),
                        told: Rc::default(),
                        follows: false,
                    });
                    *making.borrow_mut() = Some(page.clone());
                    page
                })
            })
            .opened(cx)
            .0;
        let visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        (visual, made.take().expect("the page is made"))
    }

    fn height(visual: &mut VisualTestContext) -> Pixels {
        let area = visual.debug_bounds("area").expect("it is drawn");
        area.size.height
    }

    #[gpui_kit::test]
    fn an_area_with_a_greatest_height_is_as_high_as_its_content_until_then(
        cx: &mut TestAppContext,
    ) {
        let (mut visual, page) = opened(2, cx);
        assert_eq!(height(&mut visual), px(2. * LINE));
        visual.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.lines = 40;
                cx.notify();
            })
        });
        visual.run_until_parked();
        assert_eq!(height(&mut visual), px(MOST));
        let most = visual.update(|_, cx| page.read(cx).handle.max_offset().y);
        assert_eq!(
            most,
            px(40. * LINE - MOST),
            "the app's own handle scrolls it"
        );
    }

    #[gpui_kit::test]
    fn a_place_the_app_scrolls_to_is_not_taken_back_to_the_end(cx: &mut TestAppContext) {
        let (mut visual, page) = opened(40, cx);
        let grow = |page: &mut Page, cx: &mut Context<Page>| {
            page.follows = true;
            page.lines += 1;
            cx.notify();
        };
        visual.update(|_, cx| {
            page.update(cx, |page, cx| {
                page.handle.scroll_to_bottom();
                cx.notify();
            })
        });
        visual.run_until_parked();
        let handle = visual.update(|_, cx| page.read(cx).handle.clone());
        // At the end, one more line is followed.
        visual.update(|_, cx| page.update(cx, grow));
        visual.run_until_parked();
        assert_eq!(handle.offset().y, -handle.max_offset().y);
        // The app goes to a place, and more comes: the place stays.
        handle.set_offset(point(px(0.), px(-120.)));
        visual.update(|_, cx| page.update(cx, grow));
        visual.run_until_parked();
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
        assert_eq!(handle.offset().y, px(-120.));
    }

    #[gpui_kit::test]
    fn a_place_out_of_sight_comes_to_the_middle_and_one_in_sight_stays(cx: &mut TestAppContext) {
        let (mut visual, page) = opened(40, cx);
        let handle = visual.update(|_, cx| page.read(cx).handle.clone());
        // The line that many lines down, where it stands in the window now.
        let mut goes_to = |line: f32| {
            let area = handle.bounds();
            let top = area.top() + handle.offset().y + px(line * LINE);
            let place = Bounds::new(point(area.left(), top), size(px(30.), px(LINE)));
            let scrolled = visual.update(|window, cx| into_sight(&handle, place, window, cx));
            (scrolled, handle.offset().y)
        };
        assert_eq!(goes_to(2.), (false, px(0.)), "seen well");
        // Its middle to the middle of the area.
        assert_eq!(goes_to(20.), (true, px(-(20.5 * LINE - MOST / 2.))));
        assert_eq!(
            goes_to(39.),
            (true, px(-(40. * LINE - MOST))),
            "no further than the end"
        );
        assert_eq!(goes_to(39.), (false, px(-(40. * LINE - MOST))));
        assert_eq!(goes_to(0.), (true, px(0.)));
    }

    #[gpui_kit::test]
    fn the_app_is_told_once_as_the_reader_comes_to_the_end_or_leaves_it(cx: &mut TestAppContext) {
        let (mut visual, page) = opened(40, cx);
        let (handle, told) = visual.update(|_, cx| {
            let page = page.read(cx);
            (page.handle.clone(), Rc::clone(&page.told))
        });
        assert_eq!(told.take(), [false], "it opens at its top");
        for (y, expected) in [
            (-50., vec![]),
            (-700., vec![true]),
            (-700., vec![]),
            (-600., vec![false]),
        ] {
            handle.set_offset(point(px(0.), px(y)));
            visual.update(|window, _| window.refresh());
            visual.run_until_parked();
            assert_eq!(told.take(), expected, "at {y}");
        }
    }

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
