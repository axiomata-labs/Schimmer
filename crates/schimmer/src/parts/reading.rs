//! What is read rather than used — a conversation, a file's changes, a page of Markdown — in a typeface and a size of
//! its own ([`Reading`]): an app's setting for its content, apart from the ones for its interface
//! ([`crate::font::choose`], [`crate::shell::set_text_scale`]).
//!
//! Every length of a part grows with the words ([`super::grown`]), and GPUI lets their size be another one below an
//! element. So a whole tree of parts stands in its own size, its rooms and signs with it — the rows of a list too,
//! which are made only as the list is laid out. What opens out of it is the interface again: a menu, a popover, a
//! dialog ([`interface`]) stand in the window's size and typeface wherever they open from.

use std::panic::Location;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use super::WORDS;
use crate::shell::readable_scale;

/// How words are set: their typeface, and the size every length grows with.
#[derive(Clone)]
struct Set {
    family: SharedString,
    rem: Pixels,
}

/// What stands round the parts drawn now.
#[derive(Clone)]
struct Read {
    /// The typeface told, where one is.
    family: Option<SharedString>,
    /// How the interface sets its words, outside every reading.
    interface: Set,
}

/// The readings round the parts drawn now, the innermost last; `None` where it is the interface again.
#[derive(Default)]
struct Around(Vec<Option<Read>>);

impl Global for Around {}

/// The reading the parts drawn now stand in, if they do.
fn reading(cx: &App) -> Option<&Read> {
    cx.try_global::<Around>()?.0.last()?.as_ref()
}

/// The typeface of the words drawn now: that of the [`Reading`] round them, else the interface's. For a part that
/// sets its typeface itself, whatever it stands in.
pub(super) fn family(cx: &App) -> SharedString {
    reading(cx)
        .and_then(|read| read.family.clone())
        .unwrap_or_else(|| cx.theme().font_family.clone())
}

/// `value` px at the words' own size, grown as the interface's words are: [`super::grown_px`] for what opens out of a
/// part and is the interface's ([`interface`]) wherever that part stands.
pub(super) fn interface_px(value: f32, window: &Window, cx: &App) -> Pixels {
    let rem = reading(cx).map_or_else(|| window.rem_size(), |read| read.interface.rem);
    rem * (value / WORDS)
}

enum Whose {
    Reading {
        family: Option<SharedString>,
        scale: Option<f32>,
    },
    Interface,
}

/// What holds while the child is drawn: what the parts in it are told, and what GPUI is.
struct Held {
    around: Option<Read>,
    family: Option<SharedString>,
    rem: Option<Pixels>,
}

/// What it holds, in a typeface and a size of its own. Without either it is as if it were not there: it takes no room,
/// and what stands in it follows the interface.
///
/// Code keeps the app's typeface for code ([`crate::font::choose_mono`]), in the size told here. A menu, a popover, a
/// dialog that opens out of it is the interface's; a list of suggestions stays with the field it hangs from.
///
/// An app whose setting changes draws its windows anew (`App::refresh_windows`): a view kept from the last frame
/// (`Entity::cached`) does not notice by itself.
pub struct Reading {
    whose: Whose,
    child: AnyElement,
    /// Found as the child is laid out, and held again as it is painted: what is drawn after the page (`deferred`) is
    /// painted when nothing stands round it any more.
    held: Option<Held>,
}

impl Reading {
    /// `child`, as the interface has it until told otherwise.
    pub fn new(child: impl IntoElement) -> Self {
        Self {
            whose: Whose::Reading {
                family: None,
                scale: None,
            },
            child: child.into_any_element(),
            held: None,
        }
    }

    /// Its words in `family`, a typeface the system has or the app loaded; `None` for the interface's, as an app's
    /// setting has it that was never set.
    pub fn family(mut self, family: impl Into<Option<SharedString>>) -> Self {
        if let Whose::Reading { family: own, .. } = &mut self.whose {
            *own = family.into();
        }
        self
    }

    /// Its words at `scale` times the look's own size, whatever the interface's scale is, within the same bounds as
    /// [`crate::shell::set_text_scale`]; `None` for the interface's.
    pub fn scale(mut self, scale: impl Into<Option<f32>>) -> Self {
        if let Whose::Reading { scale: own, .. } = &mut self.whose {
            *own = scale.into();
        }
        self
    }

    /// What holds for the child, by what stands round this.
    fn find(&self, window: &Window, cx: &App) -> Held {
        let outer = reading(cx);
        match &self.whose {
            Whose::Reading { family, scale } => Held {
                around: Some(Read {
                    // One in another keeps what it does not say itself.
                    family: family
                        .clone()
                        .or_else(|| outer.and_then(|read| read.family.clone())),
                    interface: outer.map_or_else(
                        || Set {
                            family: window.text_style().font_family,
                            rem: window.rem_size(),
                        },
                        |read| read.interface.clone(),
                    ),
                }),
                family: family.clone(),
                rem: scale.map(|scale| cx.theme().font_size * readable_scale(scale)),
            },
            // Out of no reading it is the interface's already.
            Whose::Interface => Held {
                around: None,
                family: outer.map(|read| read.interface.family.clone()),
                rem: outer.map(|read| read.interface.rem),
            },
        }
    }

    /// Draws the child by `draw`, in the typeface and the size held.
    fn draw<T>(
        &mut self,
        window: &mut Window,
        cx: &mut App,
        draw: impl FnOnce(&mut AnyElement, &mut Window, &mut App) -> T,
    ) -> T {
        if self.held.is_none() {
            self.held = Some(self.find(window, cx));
        }
        let (around, family, rem) = self.held.as_ref().map_or((None, None, None), |held| {
            (held.around.clone(), held.family.clone(), held.rem)
        });
        let words = family.map(|family| TextStyleRefinement {
            font_family: Some(family),
            ..TextStyleRefinement::default()
        });
        let child = &mut self.child;
        window.with_rem_size(rem, |window| {
            window.with_text_style(words, |window| {
                cx.default_global::<Around>().0.push(around);
                let drawn = draw(child, window, cx);
                cx.default_global::<Around>().0.pop();
                drawn
            })
        })
    }
}

/// `child` as the interface's, also where it opens out of a [`Reading`]: in the size and typeface of what stands round
/// that. For what lies over the page.
pub(super) fn interface(child: impl IntoElement) -> Reading {
    Reading {
        whose: Whose::Interface,
        ..Reading::new(child)
    }
}

impl Element for Reading {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let layout = self.draw(window, cx, |child, window, cx| {
            child.request_layout(window, cx)
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.draw(window, cx, |child, window, cx| child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.draw(window, cx, |child, window, cx| child.paint(window, cx));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Context, IntoElement, ParentElement as _, Render, SharedString,
        Styled as _, TestAppContext, Window, WindowOptions, canvas, deferred, div, px,
        uniform_list,
    };

    use super::Reading;
    use crate::parts::{Popover, WORDS, words_at_own_size};
    use crate::testing::Opened as _;

    /// How the words stood where a probe was drawn, by its name: their typeface, and how much larger than their own
    /// size.
    type Seen = Rc<RefCell<HashMap<&'static str, (SharedString, f32)>>>;

    fn probe(name: &'static str, seen: &Seen) -> impl IntoElement + use<> {
        let seen = Rc::clone(seen);
        canvas(
            // As it is laid out: painting what is drawn later, GPUI knows no typeface any more.
            move |_, window, _| {
                let stood = (
                    window.text_style().font_family,
                    f32::from(window.rem_size()) / WORDS,
                );
                seen.borrow_mut().insert(name, stood);
            },
            |_, (), _, _| {},
        )
        .size(px(1.))
    }

    struct Page {
        seen: Seen,
        scale: Option<f32>,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let seen = &self.seen;
            let rows = Rc::clone(seen);
            div()
                .size_full()
                .font_family("Oberfläche")
                .child(probe("beside", seen))
                .child(Reading::new(probe("untold", seen)))
                .child(
                    Reading::new(
                        div()
                            .child(probe("in it", seen))
                            .child(Reading::new(probe("in it again", seen)).scale(0.5))
                            .child(
                                uniform_list("rows", 1, move |_, _, _| vec![probe("a row", &rows)])
                                    .h(px(20.)),
                            )
                            .child(
                                Popover::new(
                                    "over",
                                    "Mehr",
                                    probe("a popover's key", seen),
                                    div().child(probe("in a popover", seen)).child(
                                        Reading::new(probe("read in a popover", seen))
                                            .family(SharedString::from("Zweite")),
                                    ),
                                )
                                .open(true),
                            )
                            .child(deferred(probe("drawn later", seen))),
                    )
                    .family(SharedString::from("Inhalt"))
                    .scale(self.scale),
                )
        }
    }

    fn seen(
        scale: Option<f32>,
        cx: &mut TestAppContext,
    ) -> HashMap<&'static str, (SharedString, f32)> {
        let seen = Seen::default();
        let kept = Rc::clone(&seen);
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            words_at_own_size(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                cx.new(|_| Page { seen: kept, scale })
            })
        })
        .opened(cx);
        cx.run_until_parked();
        seen.take()
    }

    #[gpui_kit::test]
    fn a_reading_has_its_own_type_and_what_opens_out_of_it_the_interfaces(cx: &mut TestAppContext) {
        let seen = seen(Some(1.5), cx);
        let stood = |name: &str| {
            let (family, scale) = &seen[name];
            (family.as_ref(), *scale)
        };
        assert_eq!(stood("beside"), ("Oberfläche", 1.));
        assert_eq!(stood("untold"), ("Oberfläche", 1.));
        assert_eq!(stood("in it"), ("Inhalt", 1.5));
        assert_eq!(
            stood("a row"),
            ("Inhalt", 1.5),
            "made as the list is laid out"
        );
        assert_eq!(stood("a popover's key"), ("Inhalt", 1.5));
        assert_eq!(stood("drawn later"), ("Inhalt", 1.5));
        assert_eq!(stood("in a popover"), ("Oberfläche", 1.));
        assert_eq!(stood("read in a popover"), ("Zweite", 1.));
        // One in another keeps the typeface it is not told, and no words get smaller than can be read.
        assert_eq!(stood("in it again"), ("Inhalt", 0.75));
    }

    #[gpui_kit::test]
    fn a_reading_without_a_size_follows_the_interface(cx: &mut TestAppContext) {
        let seen = seen(None, cx);
        assert_eq!(seen["in it"], ("Inhalt".into(), 1.));
        assert_eq!(seen["in a popover"], ("Oberfläche".into(), 1.));
    }
}
