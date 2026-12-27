//! Where the focus goes back to as something over the page closes: a dialog, a light box, a palette, a menu ([`Back`]).
//!
//! It is where the focus was as it opened. But that may be in something else over the page, which may close first, or
//! in the same frame: a dialog that asked over a sheet and closes with it, a room to draw in that takes a light box's
//! place, a finder opened over a popover, which closes once the focus has left it. The focus would go to something that
//! is drawn no more, and no key would reach anything. So whatever closes leads every way back that ends in it on to
//! where it had the focus from itself.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gpui_kit::*;

/// Where the focus was before something opened. What is made from another by `clone` is the same place.
#[derive(Clone, Default)]
pub(super) struct Back(Rc<RefCell<Option<FocusHandle>>>);

/// The ways back there are.
#[derive(Default)]
struct Ways {
    /// Those of all that is open, and of what closes in this frame.
    kept: Vec<Weak<RefCell<Option<FocusHandle>>>>,
    /// What closes in this frame: the focus of each and its own way back. Something that opens in this frame still
    /// finds the focus in it.
    closing: Vec<(FocusHandle, Back)>,
}

impl Global for Ways {}

impl Back {
    /// Something opens: keeps where the focus is.
    pub(super) fn opens(&self, window: &Window, cx: &mut App) {
        self.0.replace(window.focused(cx));
        self.joins(None, window, cx);
    }

    /// What has its focus in `held` closes: where the focus goes, to be asked ([`Self::place`]) as it goes there — once
    /// the frame is drawn, where others may close in the same one.
    pub(super) fn closes(&self, held: &FocusHandle, window: &Window, cx: &mut App) -> Self {
        // It may open again before anybody asks.
        let going = Self(Rc::new(RefCell::new(self.0.take())));
        going.joins(Some(held), window, cx);
        going
    }

    /// The place, if there was one.
    pub(super) fn place(&self) -> Option<FocusHandle> {
        self.0.borrow().clone()
    }

    fn is_in(&self, held: &FocusHandle, window: &Window) -> bool {
        self.0
            .borrow()
            .as_ref()
            .is_some_and(|back| held.contains(back, window))
    }

    /// Takes its place among the ways back, `held` being the focus of what closes. The frame drawn last still counts:
    /// everything that closes now stood in it.
    fn joins(&self, held: Option<&FocusHandle>, window: &Window, cx: &mut App) {
        let ways = cx.default_global::<Ways>();
        ways.kept.retain(|kept| kept.strong_count() > 0);
        let closed = ways
            .closing
            .iter()
            .find(|(closing, _)| self.is_in(closing, window));
        if let Some((_, beyond)) = closed {
            self.0.replace(beyond.place());
        }
        let own = Rc::downgrade(&self.0);
        if !ways.kept.iter().any(|kept| kept.ptr_eq(&own)) {
            ways.kept.push(own);
        }
        let Some(held) = held else {
            return;
        };
        let place = self.place();
        for back in ways.kept.iter().filter_map(Weak::upgrade).map(Self) {
            if back.is_in(held, window) {
                back.0.replace(place.clone());
            }
        }
        ways.closing.push((held.clone(), self.clone()));
        // Not the window's to defer: it may be gone by then, and what closed in it would be kept.
        cx.defer(|cx| cx.default_global::<Ways>().closing.clear());
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;

    use gpui_kit::component::input::InputState;
    use gpui_kit::{
        AnyElement, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _,
        IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext,
        VisualTestContext, Window, WindowOptions, div, point, px,
    };

    use crate::parts::{
        Command, CommandPalette, Dialog, Finder, Found, ImageMarkup, Key, LightBox, Picker,
        Popover, Sheet,
    };
    use crate::testing::Opened as _;

    /// What opens over a page and takes the focus.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Over {
        Dialog(usize),
        Sheet,
        Popover,
        LightBox,
        Markup,
        Palette,
        Finder,
    }

    const EACH: [Over; 7] = [
        Over::Dialog(0),
        Over::Sheet,
        Over::Popover,
        Over::LightBox,
        Over::Markup,
        Over::Palette,
        Over::Finder,
    ];

    /// A page with `drawn` over it, in this order, those in `open` open.
    struct Page {
        drawn: Vec<Over>,
        open: Vec<Over>,
        /// What has the focus before anything opens.
        behind: FocusHandle,
        commands: Entity<InputState>,
        files: Entity<InputState>,
    }

    impl Page {
        fn over(&self, over: Over) -> AnyElement {
            let open = self.open.contains(&over);
            let picture =
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/pictures/dunes.png");
            match over {
                Over::Dialog(at) => Dialog::new(("dialog", at), "Go on?")
                    .key(Key::new(("on", at), "Go on"))
                    .open(open)
                    .into_any_element(),
                Over::Sheet => Sheet::new("sheet", "Export")
                    .key(Key::new("export", "Export"))
                    .open(open)
                    .into_any_element(),
                Over::Popover => Popover::new("popover", "More", div().child("More"), "A little")
                    .open(open)
                    .into_any_element(),
                Over::LightBox => LightBox::new("light-box")
                    .picture(picture, "Dunes", None)
                    .open(open)
                    .into_any_element(),
                Over::Markup => ImageMarkup::new("markup", picture, "Dunes")
                    .open(open)
                    .into_any_element(),
                Over::Palette => {
                    let commands = [Command::new("Draw")];
                    CommandPalette::new("palette", &self.commands, "Commands", commands, "None")
                        .open(open)
                        .into_any_element()
                }
                Over::Finder => {
                    let found = [Found::new("main.rs")];
                    Finder::new("finder", &self.files, "Open", found, "None")
                        .open(open)
                        .into_any_element()
                }
            }
        }
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(div().id("behind").track_focus(&self.behind).child("Page"))
                .child(
                    div().debug_selector(|| "picker".into()).child(
                        Picker::new("picker", "Size", ["Small", "Large"]).on_pick(|_, _, _| {}),
                    ),
                )
                .children(self.drawn.iter().map(|over| self.over(*over)))
        }
    }

    /// A page that draws `drawn`, nothing of it open.
    fn page(drawn: &[Over], cx: &mut TestAppContext) -> (VisualTestContext, Entity<Page>) {
        let made: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
        let making = Rc::clone(&made);
        let drawn = drawn.to_vec();
        // The pictures are read from their file, off the test's own thread.
        cx.executor().allow_parking();
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                // There and gone at once, as after the wait until one is gone.
                cx.set_reduce_motion(true);
                gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                    let behind = cx.focus_handle();
                    window.focus(&behind, cx);
                    let commands = cx.new(|cx| InputState::new(window, cx));
                    let files = cx.new(|cx| InputState::new(window, cx));
                    let page = cx.new(|_| Page {
                        drawn,
                        open: Vec::new(),
                        behind,
                        commands,
                        files,
                    });
                    *making.borrow_mut() = Some(page.clone());
                    page
                })
            })
            .opened(cx)
            .0;
        let page = made.take().expect("the page is made");
        let visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        (visual, page)
    }

    /// Opens what `open` names over `page` and closes the rest, all in one frame: what has the focus then.
    fn turn(
        open: &[Over],
        page: &Entity<Page>,
        visual: &mut VisualTestContext,
    ) -> Option<FocusHandle> {
        page.update(visual, |page, cx| {
            page.open = open.to_vec();
            cx.notify();
        });
        visual.run_until_parked();
        visual.update(|window, cx| window.focused(cx))
    }

    /// Turns a page that draws `drawn` as each of `steps` says, then closes everything. The focus is in what is open
    /// after each step, and behind it in the end.
    fn goes_back(drawn: &[Over], steps: &[&[Over]], cx: &mut TestAppContext) {
        let told = format!("{steps:?}, drawn {drawn:?}");
        let (mut visual, page) = page(drawn, cx);
        let behind = page.read_with(&visual, |page, _| page.behind.clone());
        for open in steps {
            let focused = turn(open, &page, &mut visual);
            assert!(
                focused.is_some_and(|focused| focused != behind),
                "in {open:?}: {told}"
            );
        }
        let last = turn(&[], &page, &mut visual);
        assert!(last == Some(behind), "back to the page: {told}");
    }

    #[gpui_kit::test]
    fn what_opens_as_another_closes_gives_the_focus_back_to_the_page(cx: &mut TestAppContext) {
        for first in EACH {
            for then in EACH.into_iter().filter(|then| *then != first) {
                for drawn in [[first, then], [then, first]] {
                    goes_back(&drawn, &[&[first], &[then]], cx);
                }
            }
        }
    }

    #[gpui_kit::test]
    fn what_lay_under_it_may_close_before_it(cx: &mut TestAppContext) {
        for under in EACH {
            for over in EACH.into_iter().filter(|over| *over != under) {
                for drawn in [[under, over], [over, under]] {
                    goes_back(&drawn, &[&[under], &[under, over], &[over]], cx);
                }
            }
        }
    }

    #[gpui_kit::test]
    fn a_finder_opened_over_a_menu_goes_back_to_where_the_menu_would(cx: &mut TestAppContext) {
        let (mut visual, page) = page(&[Over::Finder], cx);
        let ask = |visual: &mut VisualTestContext| {
            let picker = visual.debug_bounds("picker").expect("it is drawn");
            // The well is narrower than the row it stands in.
            let on_it = picker.origin + point(px(10.), px(10.));
            visual.simulate_click(on_it, Modifiers::none());
            visual.run_until_parked();
            assert!(visual.debug_bounds("menu-sheet").is_some(), "it is open");
        };
        ask(&mut visual);
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        let before = visual.update(|window, cx| window.focused(cx));
        assert!(before.is_some());
        ask(&mut visual);
        turn(&[Over::Finder], &page, &mut visual);
        assert_eq!(visual.debug_bounds("menu-sheet"), None, "it gave way");
        assert!(turn(&[], &page, &mut visual) == before);
    }

    #[gpui_kit::test]
    fn however_many_lie_over_each_other_it_goes_back_to_the_page(cx: &mut TestAppContext) {
        let [a, b, c] = [0, 1, 2].map(Over::Dialog);
        let orders = [
            [a, b, c],
            [a, c, b],
            [b, a, c],
            [b, c, a],
            [c, a, b],
            [c, b, a],
        ];
        for drawn in orders {
            // One after the other in the same place.
            goes_back(&drawn, &[&[a], &[b], &[c]], cx);
            // Two that lie over each other give way to a third.
            goes_back(&drawn, &[&[a], &[a, b], &[c]], cx);
            // All three close at once.
            goes_back(&drawn, &[&[a], &[a, b], &[a, b, c]], cx);
        }
    }
}
