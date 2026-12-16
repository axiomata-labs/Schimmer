//! Where a window stood, so it opens there again: read from the window ([`Place::of`]), told to the app once it
//! stands still ([`keep_place`]), and given back to the next [`super::Opening`] ([`super::Opening::at`]). Where it is
//! kept is the app's: a [`Place`] goes into its settings file through serde.

use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::*;
use serde::{Deserialize, Serialize};

/// How long a window stands still before its place is told: a drag tells one place, not one for each step.
const STILL: Duration = Duration::from_millis(500);

/// How much of the window's head must lie on the screen, px: with less of it the owner could not pull it back.
const REACH: (f32, f32) = (120., 40.);

/// The digits of a screen's UUID, without its hyphens.
const UUID_DIGITS: usize = 32;

/// Where a window stood and how large it was, in whole points, and on which screen: macOS counts a window's place
/// from the corner of the screen it stands on, so without the screen it would be ambiguous.
///
/// In a file it is `x`, `y`, `width`, `height` and `screen`, the screen's UUID as 32 hex digits. A UUID with hyphens
/// is read too, fractions are rounded, and other fields are passed over. A place without a screen, or with a text
/// there that is no UUID, is taken for one on the main screen; a place without one of its four numbers is an error —
/// an app whose file may hold half a place reads it apart from the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    #[serde(deserialize_with = "whole_number")]
    x: i32,
    #[serde(deserialize_with = "whole_number")]
    y: i32,
    #[serde(deserialize_with = "whole_number")]
    width: i32,
    #[serde(deserialize_with = "whole_number")]
    height: i32,
    /// The screen's UUID; `None` where the system does not name its screens.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "write_screen",
        deserialize_with = "read_screen"
    )]
    screen: Option<u128>,
}

impl Place {
    /// A place on the main screen, in points from its top left corner.
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
            screen: None,
        }
    }

    /// Where `window` stands now. From full screen, or maximized on Windows and Linux, it is the place the window
    /// goes back to. A window zoomed on macOS is one of the zoomed size: the system tells no more of it.
    pub fn of(window: &Window, cx: &App) -> Self {
        let Bounds { origin, size } = window.window_bounds().get_bounds();
        Self {
            x: whole(origin.x.into()),
            y: whole(origin.y.into()),
            width: whole(size.width.into()),
            height: whole(size.height.into()),
            screen: window.display(cx).and_then(|display| uuid(&*display)),
        }
    }

    /// Has the window of `options` open here, for an app that makes its own; [`super::Opening::at`] does it for the
    /// rest. On its screen it is never larger than that and never smaller than the least `options` give. Where the
    /// screen is gone, or would not show enough of the window's head to take hold of, it opens in its size in the
    /// middle of the main screen.
    ///
    /// On Wayland only the size counts: there no app says where its window stands.
    pub fn apply(self, options: &mut WindowOptions, cx: &App) {
        let least = options.window_min_size.unwrap_or_default();
        let kept = match self.screen {
            Some(screen) => cx
                .displays()
                .into_iter()
                .find(|display| uuid(&**display) == Some(screen)),
            None => cx.primary_display(),
        };
        let there =
            kept.and_then(|display| Some((display.id(), self.on(display.bounds(), least)?)));
        let (display, bounds) = match there {
            Some((display, bounds)) => (Some(display), bounds),
            None => {
                let main = cx.primary_display().map(|display| display.id());
                let size = self.bounds().size.max(&least);
                (main, Bounds::centered(main, size, cx))
            }
        };
        options.display_id = display;
        // Never `Maximized`: macOS would toggle the zoom, and a window kept in its zoomed size would shrink.
        options.window_bounds = Some(WindowBounds::Windowed(bounds));
    }

    /// The window's bounds on a screen of `screen`, no larger than it and no smaller than `least`; `None` where its
    /// head would be out of reach.
    fn on(self, screen: Bounds<Pixels>, least: Size<Pixels>) -> Option<Bounds<Pixels>> {
        let Bounds { origin, size } = self.bounds();
        let size = size.min(&screen.size).max(&least);
        let (across, down) = (px(REACH.0), px(REACH.1));
        let reached = origin.x + size.width >= screen.left() + across
            && origin.x <= screen.right() - across
            && origin.y >= screen.top()
            && origin.y <= screen.bottom() - down;
        reached.then_some(Bounds::new(origin, size))
    }

    fn bounds(self) -> Bounds<Pixels> {
        Bounds::new(
            point(px(self.x as f32), px(self.y as f32)),
            size(px(self.width as f32), px(self.height as f32)),
        )
    }
}

/// The screen's UUID, where the system names it.
fn uuid(display: &dyn PlatformDisplay) -> Option<u128> {
    display.uuid().ok().map(|uuid| uuid.as_u128())
}

/// `length` in whole points; one past the type's end is the end.
fn whole(length: f64) -> i32 {
    length.round() as i32
}

fn whole_number<'de, D: serde::Deserializer<'de>>(from: D) -> Result<i32, D::Error> {
    f64::deserialize(from).map(whole)
}

fn write_screen<S: serde::Serializer>(screen: &Option<u128>, to: S) -> Result<S::Ok, S::Error> {
    screen.map(|screen| format!("{screen:032x}")).serialize(to)
}

fn read_screen<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<u128>, D::Error> {
    let written = Option::<String>::deserialize(from)?;
    Ok(written.and_then(|written| {
        let digits = written.replace('-', "");
        (digits.len() == UUID_DIGITS)
            .then(|| u128::from_str_radix(&digits, 16).ok())
            .flatten()
    }))
}

/// What is told of a place.
type Told = Box<dyn FnMut(Place, &mut App)>;

/// Watches one window's place until the window is closed.
struct Keeper {
    /// Where the window stood when it was last looked at.
    seen: Place,
    /// The place the app knows.
    known: Place,
    keep: Told,
    /// Runs out once the window has stood still; started anew with each move.
    settling: Option<Task<()>>,
    _moves: Subscription,
}

impl Keeper {
    fn moved(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.seen = Place::of(window, cx);
        let window = window.window_handle();
        self.settling = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(STILL).await;
            // Looked at once more: on its way into full screen a window can tell its last step as a plain place.
            let seen = window.update(cx, |_, window, cx| Place::of(window, cx));
            this.update(cx, |this, cx| {
                if let Ok(seen) = seen {
                    this.seen = seen;
                }
                this.tell(cx);
            })
            .ok();
        }));
    }

    /// Tells the app where the window stands, unless it knows.
    fn tell(&mut self, cx: &mut App) {
        if self.seen != self.known {
            self.known = self.seen;
            (self.keep)(self.seen, cx);
        }
    }
}

/// The windows whose place is kept.
#[derive(Default)]
struct Keepers(HashMap<WindowId, Entity<Keeper>>);

impl Global for Keepers {}

/// Calls `keep` with the window's new place each time it was moved or resized and then stood still for half a second,
/// and with a place not told yet as the window closes or the app quits — then `keep` must be done when it returns.
/// Where the window stands now is not told, so one the owner never moved keeps no place.
///
/// Call it once, as the window is built; it ends with the window. Called again for the same window, the last `keep`
/// counts.
pub fn keep_place(window: &mut Window, cx: &mut App, keep: impl FnMut(Place, &mut App) + 'static) {
    if !cx.has_global::<Keepers>() {
        cx.set_global(Keepers::default());
        cx.on_window_closed(|cx, window| {
            if let Some(keeper) = cx.global_mut::<Keepers>().0.remove(&window) {
                keeper.update(cx, |keeper, cx| keeper.tell(cx));
            }
        })
        .detach();
        cx.on_app_quit(|cx| {
            let keepers: Vec<_> = cx.global::<Keepers>().0.values().cloned().collect();
            for keeper in keepers {
                keeper.update(cx, |keeper, cx| keeper.tell(cx));
            }
            async {}
        })
        .detach();
    }
    let place = Place::of(window, cx);
    let keeper = cx.new(|cx| Keeper {
        seen: place,
        known: place,
        keep: Box::new(keep),
        settling: None,
        _moves: cx.observe_window_bounds(window, |this: &mut Keeper, window, cx| {
            this.moved(window, cx);
        }),
    });
    let window = window.window_handle().window_id();
    cx.global_mut::<Keepers>().0.insert(window, keeper);
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::{
        AnyWindowHandle, App, AppContext as _, Bounds, Context, IntoElement, Render,
        TestAppContext, Window, WindowBounds, div, point, px, size,
    };
    use serde_json::json;

    use super::{Place, STILL, keep_place, uuid};
    use crate::testing::Opened as _;
    use crate::window::{Opening, open};

    struct Empty;

    impl Render for Empty {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    /// The screen of the test platform has another UUID in every run.
    const GONE: u128 = 7;

    fn read(value: serde_json::Value) -> Option<Place> {
        serde_json::from_value(value).ok()
    }

    #[test]
    fn a_place_is_written_and_read_back() {
        for screen in [None, Some(GONE), Some(u128::MAX - 1)] {
            // A screen left of the main one, or above it, has places below zero on some systems.
            let place = Place {
                screen,
                ..Place::new(-1200, 38, 2100, 1300)
            };
            let written = serde_json::to_value(place).expect("written");
            assert_eq!(read(written), Some(place));
        }
        let written = serde_json::to_value(Place::new(1, 2, 3, 4)).expect("written");
        assert_eq!(written, json!({"x": 1, "y": 2, "width": 3, "height": 4}));
    }

    #[test]
    fn the_files_the_apps_wrote_before_are_read() {
        let plain = Place::new(-40, 60, 900, 640);
        let named = Place {
            screen: Some(0x37d8_832a_2d66_02ca_b9f7_8f30_a301_b230),
            ..plain
        };
        let glut = json!({"x": -40.0, "y": 60.0, "width": 900.0, "height": 640.0, "maximized": false,
            "screen": "37D8832A-2D66-02CA-B9F7-8F30A301B230"});
        let lohe = json!({"x": -40, "y": 60, "width": 900, "height": 640,
            "screen": "37d8832a2d6602cab9f78f30a301b230"});
        let lohe_unnamed = json!({"x": -40, "y": 60, "width": 900, "height": 640, "screen": null});
        let hauch =
            json!({"x": -40.25, "y": 59.5, "width": 900.0, "height": 640.0, "zoomed": true});
        let lirvel = json!({"x": -40, "y": 60, "width": 900, "height": 640, "maximized": true});
        assert_eq!(read(glut), Some(named));
        assert_eq!(read(lohe), Some(named));
        assert_eq!(read(lohe_unnamed), Some(plain));
        assert_eq!(read(hauch), Some(plain));
        assert_eq!(read(lirvel), Some(plain));
    }

    #[test]
    fn half_a_place_is_none_and_an_odd_screen_is_the_main_one() {
        assert_eq!(read(json!({"width": 900, "height": 640})), None);
        assert_eq!(read(json!(7)), None);
        for screen in ["", "a-screen", "37d8", "zzd8832a2d6602cab9f78f30a301b230"] {
            let odd = json!({"x": 1, "y": 2, "width": 3, "height": 4, "screen": screen});
            assert_eq!(read(odd), Some(Place::new(1, 2, 3, 4)), "{screen}");
        }
    }

    #[test]
    fn a_window_opens_where_its_head_can_be_reached() {
        let screen = Bounds::new(point(px(0.), px(0.)), size(px(1440.), px(900.)));
        let least = size(px(480.), px(360.));
        let on = |x, y, width, height| Place::new(x, y, width, height).on(screen, least);
        let inside = Place::new(100, 80, 900, 640);
        assert_eq!(inside.on(screen, least), Some(inside.bounds()));
        // Just enough of the head: 120 px across at either side, 40 px down at the foot.
        for (x, y) in [(-780, 80), (1320, 80), (100, 0), (100, 860)] {
            assert!(on(x, y, 900, 640).is_some(), "{x} {y}");
        }
        for (x, y) in [(-781, 80), (1321, 80), (100, -1), (100, 861)] {
            assert_eq!(on(x, y, 900, 640), None, "{x} {y}");
        }
        let larger = on(0, 0, 3000, 100).expect("reached");
        assert_eq!(larger.size, size(px(1440.), px(360.)));
        assert_eq!(on(0, 0, 100, 100).map(|bounds| bounds.size), Some(least));
    }

    /// The bounds `place` opens with, and whether on the main screen.
    fn opens(place: Place, cx: &App) -> (Bounds<gpui_kit::Pixels>, bool) {
        let options = Opening::main(800., 600.).at(place).options(cx);
        let Some(WindowBounds::Windowed(bounds)) = options.window_bounds else {
            panic!("never zoomed, never in full screen");
        };
        let main = cx.primary_display().expect("the test has a screen").id();
        (bounds, options.display_id == Some(main))
    }

    #[gpui_kit::test]
    fn a_window_opens_where_it_stood_or_in_the_middle_of_the_main_screen(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let main = cx.primary_display().expect("the test has a screen");
            let place = Place {
                screen: uuid(&*main),
                ..Place::new(300, 120, 900, 640)
            };
            assert!(place.screen.is_some());
            assert_eq!(opens(place, cx), (place.bounds(), true));
            let unnamed = Place {
                screen: None,
                ..place
            };
            assert_eq!(opens(unnamed, cx), (place.bounds(), true));

            let middle = Bounds::centered(Some(main.id()), place.bounds().size, cx);
            let gone = Place {
                screen: Some(GONE),
                ..place
            };
            assert_eq!(opens(gone, cx), (middle, true), "its screen is gone");
            let out = Place { x: 5000, ..place };
            assert_eq!(opens(out, cx), (middle, true), "its head is out of reach");

            // In the middle too, no larger than the screen and no smaller than the window may shrink to.
            let least = Opening::main(800., 600.).least;
            for (width, height, fits) in [(9000, 9000, main.bounds().size), (10, 10, least)] {
                let odd = Place {
                    width,
                    height,
                    ..gone
                };
                assert_eq!(opens(odd, cx).0.size, fits, "{width} × {height}");
            }

            let without = Opening::main(800., 600.).at(None).options(cx);
            let plain = Opening::main(800., 600.).options(cx);
            assert_eq!(without.window_bounds, plain.window_bounds);
        });
    }

    /// A window whose place is kept, and the places told.
    fn kept(cx: &mut TestAppContext) -> (AnyWindowHandle, Rc<RefCell<Vec<Place>>>) {
        let told = Rc::new(RefCell::new(Vec::new()));
        let tells = told.clone();
        let opening = Opening::main(800., 600.);
        let (window, _) = cx
            .update(|cx| {
                open(&opening, cx, move |window, cx| {
                    keep_place(window, cx, move |place, _| tells.borrow_mut().push(place));
                    cx.new(|_| Empty)
                })
            })
            .opened(cx);
        cx.run_until_parked();
        (window, told)
    }

    /// The widths told so far.
    fn widths(told: &RefCell<Vec<Place>>) -> Vec<i32> {
        told.borrow().iter().map(|place| place.width).collect()
    }

    #[gpui_kit::test]
    fn a_place_is_told_once_the_window_stands_still(cx: &mut TestAppContext) {
        let (window, told) = kept(cx);
        cx.executor().advance_clock(STILL * 2);
        assert!(told.borrow().is_empty(), "never moved");

        for width in [810., 820., 830.] {
            cx.simulate_window_resize(window, size(px(width), px(600.)));
            cx.executor().advance_clock(STILL / 2);
        }
        assert!(told.borrow().is_empty(), "still moving");
        cx.executor().advance_clock(STILL);
        assert_eq!(widths(&told), [830]);
        assert!(told.borrow()[0].screen.is_some());

        cx.simulate_window_resize(window, size(px(900.), px(600.)));
        cx.simulate_window_resize(window, size(px(830.), px(600.)));
        cx.executor().advance_clock(STILL * 2);
        assert_eq!(widths(&told), [830], "back where it was known");
    }

    #[gpui_kit::test]
    fn a_place_not_told_yet_is_told_as_the_window_closes(cx: &mut TestAppContext) {
        let (window, told) = kept(cx);
        cx.simulate_window_resize(window, size(px(820.), px(600.)));
        cx.update(|cx| window.update(cx, |_, window, _| window.remove_window()))
            .expect("the window stands until it is removed");
        cx.run_until_parked();
        assert_eq!(widths(&told), [820]);
        cx.executor().advance_clock(STILL * 2);
        assert_eq!(widths(&told), [820], "told once");
        assert!(cx.update(|cx| cx.global::<super::Keepers>().0.is_empty()));
    }

    #[gpui_kit::test]
    fn a_place_not_told_yet_is_told_as_the_app_quits(cx: &mut TestAppContext) {
        let (window, told) = kept(cx);
        cx.simulate_window_resize(window, size(px(820.), px(600.)));
        cx.update(App::shutdown);
        assert_eq!(widths(&told), [820]);
    }
}
