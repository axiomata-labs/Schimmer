//! An app's windows in the floating look: the first one, more of the same kind, and the settings window. Each opens
//! with the shell's frame — its three buttons where the rail or the first slab has room for them, the system's blur
//! or nothing behind the slabs, no ground of gpui-kit's under the view —, so a second window looks like the first
//! without the app repeating what Schimmer knows. A window an app wants once — its settings — is opened with
//! [`open_once`]: asked again, the one standing comes to the front instead of a twin. A window opens again where the
//! owner left it once the app keeps its [`Place`] ([`keep_place`]) and gives it back ([`Opening::at`]).
//!
//! A window opens on the app's next turn, as GPUI opens every window: [`open`] and [`open_once`] give back a task
//! that ends once it stands. Detach it where nothing waits for the window (`.detach_and_log_err(cx)`); a pending task
//! dropped takes the window back before it opens.

mod place;

use std::collections::HashMap;
use std::rc::{Rc, Weak};

use gpui_kit::*;

use crate::shell::{self, Look, Side};
use crate::theme::{self, Glass};

pub use place::{Place, keep_place};

/// The settings window's size unless the app asks for another, px: room for a column of settings and their labels.
const SETTINGS_SIZE: (f32, f32) = (640., 520.);
/// The least a settings window may shrink to, px: one setting with its label still fits a row.
const SETTINGS_LEAST: (f32, f32) = (480., 360.);
/// The least a main window may shrink to unless the app asks for another, px: the rail and one slab still fit.
const MAIN_LEAST: (f32, f32) = (480., 360.);

/// How a window of the app opens: its size, the least it shrinks to, and where its rail lies — the window's three
/// buttons go where that leaves room for them.
#[derive(Clone, Debug)]
pub struct Opening {
    size: Size<Pixels>,
    least: Size<Pixels>,
    side: Side,
    /// Whether the navigation is a dock ([`shell::Shell::dock`]) rather than a rail.
    docked: bool,
    title: Option<SharedString>,
    /// Where it stood last, instead of its size in the middle of the main screen.
    place: Option<Place>,
}

impl Opening {
    /// A main window of `width` × `height` px with its rail on the left.
    pub fn main(width: f32, height: f32) -> Self {
        Self {
            size: size(px(width), px(height)),
            least: size(px(MAIN_LEAST.0), px(MAIN_LEAST.1)),
            side: Side::Left,
            docked: false,
            title: None,
            place: None,
        }
    }

    /// The settings window: smaller, without a rail — its three buttons sit in the first slab's head, which the shell
    /// keeps free for them.
    pub fn settings() -> Self {
        Self {
            size: size(px(SETTINGS_SIZE.0), px(SETTINGS_SIZE.1)),
            least: size(px(SETTINGS_LEAST.0), px(SETTINGS_LEAST.1)),
            side: Side::Bottom,
            docked: false,
            title: None,
            place: None,
        }
    }

    /// Another size, px.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = size(px(width), px(height));
        self
    }

    /// The least it shrinks to, px.
    pub fn least(mut self, width: f32, height: f32) -> Self {
        self.least = size(px(width), px(height));
        self
    }

    /// Where its rail lies: the window's three buttons follow ([`shell::titlebar`]). A window without a rail takes
    /// [`Side::Bottom`]: they sit in the first slab's head, where the shell keeps room for them. After [`Self::dock`]
    /// it takes the rail back, as [`shell::Shell::rail`] does: the last said counts.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self.docked = false;
        self
    }

    /// Its navigation is a dock ([`shell::Shell::dock`]): the window's three buttons stand beside it
    /// ([`shell::dock_titlebar`]).
    pub fn dock(mut self) -> Self {
        self.docked = true;
        self
    }

    /// The window's title, which the system shows in its window menu and switcher — the window draws none itself.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Opens where it stood last, in the size it had then ([`Place::apply`] says what becomes of a place no screen
    /// shows any more); with `None` — nothing kept yet — in its own size in the middle of the main screen.
    pub fn at(mut self, place: impl Into<Option<Place>>) -> Self {
        self.place = place.into();
        self
    }

    /// The options GPUI opens the window with — where it stood last ([`Self::at`]), else centred on the main display —,
    /// with the glass the app chose ([`shell::dress`]).
    pub fn options(&self, cx: &App) -> WindowOptions {
        let glass = cx
            .try_global::<Look>()
            .map_or_else(Glass::default, |look| look.0);
        let mut titlebar = if self.docked {
            shell::dock_titlebar()
        } else {
            shell::titlebar(self.side)
        };
        titlebar.title = self.title.clone();
        let mut options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None, self.size, cx,
            ))),
            window_min_size: Some(self.least),
            titlebar: Some(titlebar),
            window_background: shell::background(glass),
            // Where the app may draw the frame, it does: the slabs float, and the shell draws the window's keys.
            window_decorations: shell::DRAWN_FRAME.then_some(WindowDecorations::Client),
            ..Default::default()
        };
        if let Some(place) = self.place {
            place.apply(&mut options, cx);
        }
        options
    }
}

/// Opens a window as `opening` says, its view built by `build`, and clears gpui-kit's ground under it: the view
/// paints its own slabs and the desktop shows between them. The task ends with the window and its view once it
/// stands.
///
/// # Errors
/// When the system gives no window — no display, the platform refused it, the app is quitting.
pub fn open<V: Render>(
    opening: &Opening,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) -> Task<gpui_kit::Result<(AnyWindowHandle, Entity<V>)>> {
    gpui_kit::open_window(opening.options(cx), cx, move |window, cx| {
        // gpui-kit's root, whose ground is cleared, is made after the view: deferred, the ground goes within the
        // same turn, before the system shows a frame.
        window.defer(cx, theme::clear_ground);
        build(window, cx)
    })
}

/// A window the app opens only once: on its way, or standing.
#[derive(Clone)]
enum Kept {
    /// On its way while the task that opens it lives: a task dropped before its end takes the window back, and the
    /// name is free again.
    Opening(Weak<()>),
    /// Opened: it stands as long as the app lists it.
    Standing(AnyWindowHandle),
}

/// The windows the app opens only once, by the name it gave them.
#[derive(Default)]
struct Once(HashMap<SharedString, Kept>);

impl Global for Once {}

/// Opens the window the app knows as `name` — its settings, say — unless it stands already: then that one comes to
/// the front and `build` is not called. Closed by the user, it is opened anew the next time.
///
/// # Errors
/// When the system gives no window ([`open`]), and when it is asked again while it is still on its way: no twin
/// opens, and there is no window yet to give back.
pub fn open_once<V: Render>(
    name: impl Into<SharedString>,
    opening: &Opening,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) -> Task<gpui_kit::Result<AnyWindowHandle>> {
    let name = name.into();
    let kept = cx
        .try_global::<Once>()
        .and_then(|once| once.0.get(&name).cloned());
    match kept {
        Some(Kept::Opening(on_its_way)) if on_its_way.upgrade().is_some() => {
            return Task::ready(Err(anyhow::anyhow!("the window {name} is still opening")));
        }
        // A handle outlives its window: whether the window still stands is asked of the app's list, not learned by
        // reaching it — the window handling the event that asks (its own key, ⌘,) is out of reach while it does,
        // and would be taken for closed.
        Some(Kept::Standing(window)) if cx.windows().contains(&window) => {
            // Out of reach only while it handles the event that asked, and then it is in front already.
            window
                .update(cx, |_, window, _| window.activate_window())
                .ok();
            return Task::ready(Ok(window));
        }
        _ => {}
    }
    let on_its_way = Rc::new(());
    cx.default_global::<Once>()
        .0
        .insert(name.clone(), Kept::Opening(Rc::downgrade(&on_its_way)));
    let opened = open(opening, cx, build);
    cx.spawn(async move |cx| {
        // Held as long as the task: dropped with it, the window is no longer on its way.
        let _on_its_way = on_its_way;
        let opened = opened.await;
        cx.update(|cx| {
            let once = &mut cx.default_global::<Once>().0;
            match &opened {
                Ok((window, _)) => once.insert(name, Kept::Standing(*window)),
                Err(_) => once.remove(&name),
            };
        });
        opened.map(|(window, _)| window)
    })
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AppContext as _, Context, IntoElement, Render, TestAppContext, Window, div};

    use super::{Opening, Side, open_once};
    use crate::testing::Opened as _;

    struct Empty;

    impl Render for Empty {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }

    #[test]
    fn the_settings_window_opens_no_smaller_than_it_may_shrink_to_and_without_a_rail() {
        let settings = Opening::settings();
        assert!(settings.least.width <= settings.size.width);
        assert!(settings.least.height <= settings.size.height);
        assert_eq!(settings.side, Side::Bottom);
    }

    #[gpui_kit::test]
    fn a_window_opened_once_comes_to_the_front_instead_of_a_twin(cx: &mut TestAppContext) {
        let opening = Opening::settings().title("Einstellungen");
        let built = std::rc::Rc::new(std::cell::Cell::new(0));
        let open = |cx: &mut TestAppContext| {
            let built = built.clone();
            cx.update(|cx| {
                open_once("settings", &opening, cx, move |_, cx| {
                    built.set(built.get() + 1);
                    cx.new(|_| Empty)
                })
            })
            .opened(cx)
        };
        let first = open(cx);
        let again = open(cx);
        assert_eq!(first, again);
        assert_eq!(built.get(), 1);

        // Asked from inside itself — its own key, ⌘, while it is in front —, it is out of reach but stands.
        let built_inside = built.clone();
        let inside = cx
            .update(|cx| {
                first.update(cx, |_, _, cx| {
                    open_once("settings", &opening, cx, move |_, cx| {
                        built_inside.set(built_inside.get() + 1);
                        cx.new(|_| Empty)
                    })
                })
            })
            .expect("the window stands")
            .opened(cx);
        assert_eq!(inside, first);
        assert_eq!(built.get(), 1, "no twin opened from inside");

        cx.update(|cx| first.update(cx, |_, window, _| window.remove_window()))
            .expect("the window stands until it is removed");
        cx.run_until_parked();
        let anew = open(cx);
        assert_ne!(first, anew);
        assert_eq!(built.get(), 2);
    }

    #[gpui_kit::test]
    fn a_window_asked_for_again_on_its_way_opens_no_twin(cx: &mut TestAppContext) {
        let opening = Opening::settings();
        let built = std::rc::Rc::new(std::cell::Cell::new(0));
        let ask = |cx: &mut TestAppContext| {
            let built = built.clone();
            cx.update(|cx| {
                open_once("settings", &opening, cx, move |_, cx| {
                    built.set(built.get() + 1);
                    cx.new(|_| Empty)
                })
            })
        };
        // Both asked within one turn: the first is still on its way when the second comes.
        let (first, second) = (ask(cx), ask(cx));
        let window = first.opened(cx);
        assert!(
            cx.foreground_executor().block_test(second).is_err(),
            "nothing to give back yet"
        );
        assert_eq!(built.get(), 1, "no twin");
        assert_eq!(
            ask(cx).opened(cx),
            window,
            "once it stands, it is given back"
        );
    }

    #[gpui_kit::test]
    fn a_window_whose_task_was_dropped_on_its_way_can_be_asked_for_again(cx: &mut TestAppContext) {
        let opening = Opening::settings();
        let ask = |cx: &mut TestAppContext| {
            cx.update(|cx| open_once("settings", &opening, cx, |_, cx| cx.new(|_| Empty)))
        };
        drop(ask(cx));
        cx.run_until_parked();
        let window = ask(cx).opened(cx);
        assert!(cx.update(|cx| cx.windows().contains(&window)));
    }
}
