//! The room a picture is drawn on in: the light box's own, with the tools under the picture, the steps back and
//! forward and the ways out over it.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::ImageMarkup;
use super::hand::{Hand, Kept};
use super::marks::{MarkColour, MarkShape, Markup};
use super::outline::Sizes;
use super::sight::{Sight, on_screen, paint, paint_cross};
use super::sign::CLEAR;
use super::stage::{Drawn, Stage, Tool};
use crate::formats;
use crate::parts::intercept::intercept_keys;
use crate::parts::light_box::{
    self, AROUND, BoxState, EDGE, Fitting, KEY, Keys, Named, ROOM, WORDS_PAD, framed_room, room_of,
    zooming,
};
use crate::parts::picture::{Fit, Shown, framed};
use crate::parts::popover::turned;
use crate::parts::reading::{interface, interface_px};
use crate::parts::sign::{Sign, TOOL_SIGN};
use crate::parts::{CONTROL_HEIGHT, TextField, grown};
use crate::shell::{Palette, SLAB_RADIUS, hold_still};
use crate::undo::{Redo, Undo};

/// The key context of the room: its steps back and forward come before the app's.
const CONTEXT: &str = "ImageMarkup";
/// The room between two bars, px.
const BARS_GAP: f32 = 8.;
/// The side of a colour on its key, px.
const COLOUR: f32 = 16.;
/// The field for words: its width, the room round it in its card, and from the words it writes, px.
const FIELD: f32 = 240.;
const FIELD_PAD: f32 = 4.;
const FIELD_GAP: f32 = 6.;
/// The line round a picture that has the focus, px.
const FOCUS_LINE: f32 = 2.;
/// A share as per cent.
const PER_CENT: f32 = 100.;

/// Marks that the room's keys are bound.
struct Bound;

impl Global for Bound {}

/// Binds the steps back and forward in the room, once for the app: a field in it keeps its own.
fn bind_keys(cx: &mut App) {
    if cx.has_global::<Bound>() {
        return;
    }
    cx.set_global(Bound);
    let room = Some(CONTEXT);
    if cx.platform_info().is_mac() {
        cx.bind_keys([
            KeyBinding::new("cmd-z", Undo, room),
            KeyBinding::new("cmd-shift-z", Redo, room),
        ]);
    } else {
        cx.bind_keys([
            KeyBinding::new("ctrl-z", Undo, room),
            KeyBinding::new("ctrl-y", Redo, room),
            KeyBinding::new("ctrl-shift-z", Redo, room),
        ]);
    }
}

impl RenderOnce for ImageMarkup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        bind_keys(cx);
        let stage = window
            .use_keyed_state((self.id.clone(), "stage"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let (overlay, shown) = turned(&self.id, self.open, Some(stage.clone()), window, cx);
        let looks =
            window.use_keyed_state((self.id.clone(), "look"), cx, |_, _| BoxState::default());
        let kept = window.use_keyed_state((self.id.clone(), "kept"), cx, |_, _| {
            Kept::of(&Markup::default())
        });
        let shows = self.open || shown > 0.;
        let focus = overlay.read(cx).focus.clone();
        let picture = Shown {
            source: self.source.clone(),
            name: self.name.clone(),
            caption: None,
        };
        let asked = self.open.then_some((0, &picture));
        // Opened, or on another picture, it begins with what the app gave; gone, it forgets what was drawn.
        if looks.update(cx, |looks, _| looks.follows(asked, shows)) {
            kept.update(cx, |kept, _| *kept = Kept::of(&self.markup));
        } else if !shows && !kept.read(cx).stage.marks().is_empty() {
            kept.update(cx, |kept, _| *kept = Kept::of(&Markup::default()));
        }
        // In the page's flow it takes no room: a gap between its neighbours stays one gap.
        div().absolute().size_0().children(
            shows.then(|| self.room(shown, &picture, (looks, kept), (stage, focus), window, cx)),
        )
    }
}

impl ImageMarkup {
    /// The room over the window with the picture in it.
    fn room(
        self,
        shown: f32,
        picture: &Shown,
        (looks, kept): (Entity<BoxState>, Entity<Kept>),
        (stage, focus): (FocusHandle, FocusHandle),
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let open = self.open;
        let palette = Palette::of(cx);
        let ground = palette.rail_bottom.opacity(ROOM);
        let place = room_of(window);
        let frame = framed_room(place.size, interface_px(AROUND, window, cx));
        let data = light_box::loaded(&picture.source, window, cx);
        let fitting = data
            .as_ref()
            .map(|data| Fitting::of(data, frame, window, cx));
        let hand = Hand {
            id: self.id.clone(),
            open,
            kept,
            looks,
            stage,
            fitting,
            scale: window.scale_factor(),
            origin: place.origin,
            names: Rc::new(self.names),
            on_done: self.on_done,
            on_cancel: self.on_cancel,
        };
        hand.reads_letters(cx);
        let keys = Keys {
            id: self.id.clone(),
            open,
            palette,
            drawn: RefCell::default(),
        };
        let sight = hand.sight(cx);
        let zoom = keys.zoom(
            &hand.looks,
            sight.map(|sight| (sight.fitting, sight.view)),
            window,
            cx,
        );
        let (steps, ways_out) = (
            hand.steps_bar(&keys, window, cx),
            hand.ways_out(&keys, window, cx),
        );
        let tools = hand.tools(&keys, window, cx);
        let canvas = match (data, sight) {
            (Some(data), Some(sight)) => hand.canvas(&picture.name, data, sight, window, cx),
            _ => waiting(&hand, picture, frame, &palette),
        };
        let field = sight.and_then(|sight| hand.field(sight, place.size, &palette, window, cx));
        let said = hand.kept.read(cx).said.clone();
        hand.answers_in_field(window, cx);
        let (key_hand, undo, redo) = (hand.clone(), hand.clone(), hand.clone());
        let bars = || {
            div()
                .absolute()
                .left(grown(EDGE))
                .right(grown(EDGE))
                .flex()
                .flex_wrap()
                .gap(grown(BARS_GAP))
        };
        deferred(interface(
            anchored().position(place.origin).child(
                div()
                    .id((self.id.clone(), "room"))
                    .debug_selector(|| "image-markup".into())
                    .role(Role::Dialog)
                    .aria_label(self.name.clone())
                    .key_context(CONTEXT)
                    .occlude()
                    .relative()
                    .w(place.size.width)
                    .h(place.size.height)
                    .rounded(px(SLAB_RADIUS))
                    .bg(ground)
                    // Over the floats too, where they reach into the window's margin.
                    .child(crate::shell::floats_dimmed(ground))
                    .opacity(shown)
                    // A press on the dark does nothing: what is drawn is not lost by a slip of the hand.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        hold_still(cx);
                        cx.stop_propagation();
                    })
                    .map(|room| zooming(room, &hand.looks, fitting, place.origin, open))
                    .on_action(move |_: &Undo, _, cx| {
                        undo.steps(Stage::undo, &undo.names.undo, cx);
                    })
                    .on_action(move |_: &Redo, _, cx| {
                        redo.steps(Stage::redo, &redo.names.redo, cx);
                    })
                    .on_key_down(move |event, window, cx| {
                        if open && key_hand.key(event, window, cx) {
                            cx.stop_propagation();
                        }
                    })
                    .child(canvas)
                    .children(field)
                    .child(
                        bars()
                            .top(grown(EDGE))
                            .items_start()
                            .justify_between()
                            .child(steps)
                            .child(zoom)
                            .child(ways_out),
                    )
                    .child(bars().bottom(grown(EDGE)).justify_center().children(tools))
                    .child(
                        LiveRegion::new((self.id.clone(), "said"), said)
                            .absolute()
                            .size_0()
                            .overflow_hidden(),
                    )
                    // The Tab key goes round the picture and the keys: the page behind is out of reach.
                    .focus_trap((self.id.clone(), "trap"), &focus),
            ),
        ))
        .with_priority(2)
    }
}

/// The quiet frame of a picture that is still coming, or the sign of one that never will.
fn waiting(hand: &Hand, picture: &Shown, frame: Bounds<f32>, palette: &Palette) -> Div {
    let place = frame.map(px);
    let ratio = frame.size.width / frame.size.height;
    div().absolute().inset_0().child(
        div()
            .id((hand.id.clone(), "picture"))
            .role(Role::Image)
            .aria_label(picture.name.clone())
            .track_focus(&hand.stage)
            .absolute()
            .left(place.origin.x)
            .top(place.origin.y)
            .w(place.size.width)
            .h(place.size.height)
            .child(framed(picture, Fit::Contain, ratio, 0., palette.rail_quiet)),
    )
}

impl Hand {
    /// What the room answers while the focus is in the field, whose own keys would come first: Esc lets the words go,
    /// ⌘Enter is done with them.
    fn answers_in_field(&self, window: &mut Window, cx: &mut App) {
        let hand = self.clone();
        let id = (self.id.clone(), "keys");
        intercept_keys(
            ElementId::from(id),
            window,
            cx,
            move |keystroke, window, cx| {
                if !hand.open || !hand.is_in_field(window, cx) {
                    return false;
                }
                match keystroke.key.as_str() {
                    "escape" if !keystroke.modifiers.modified() => hand.gives_up(window, cx),
                    "enter" if keystroke.modifiers.secondary(cx) => hand.done(window, cx),
                    _ => return false,
                }
                true
            },
        );
    }

    /// A key with a sign of the room's own.
    fn signed(
        &self,
        keys: &Keys,
        named: Named,
        sign: Sign,
        press: impl Fn(&Self, &mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let hand = self.clone();
        // The chosen one lies on the ink.
        let ink = if named.chosen == Some(true) {
            keys.palette.rail_bottom
        } else {
            keys.palette.rail_ink
        };
        keys.pressed(
            named,
            move |window, cx| press(&hand, window, cx),
            window,
            cx,
        )
        .size(grown(KEY))
        .child(sign.drawn(TOOL_SIGN, ink))
        .into_any_element()
    }

    /// The steps back and forward, and the one that takes everything away.
    fn steps_bar(&self, keys: &Keys, window: &mut Window, cx: &mut App) -> Div {
        let (back, forward, any) = {
            let stage = &self.kept.read(cx).stage;
            (
                stage.can_undo(),
                stage.can_redo(),
                !stage.marks().is_empty(),
            )
        };
        let redo_keys = if cfg!(target_os = "macos") {
            "cmd-shift-z"
        } else {
            "ctrl-y"
        };
        let (undo, redo) = (self.clone(), self.clone());
        keys.bar()
            .child(
                keys.key(
                    IconName::Undo2,
                    Named::new("undo", self.names.undo.clone())
                        .keys("secondary-z")
                        .usable(back),
                    move |_, cx| undo.steps(Stage::undo, &undo.names.undo, cx),
                    window,
                    cx,
                ),
            )
            .child(
                keys.key(
                    IconName::Redo2,
                    Named::new("redo", self.names.redo.clone())
                        .keys(redo_keys)
                        .usable(forward),
                    move |_, cx| redo.steps(Stage::redo, &redo.names.redo, cx),
                    window,
                    cx,
                ),
            )
            .child(self.signed(
                keys,
                Named::new("clear", self.names.clear.clone()).usable(any),
                CLEAR,
                |hand, _, cx| hand.steps(Stage::clear, &hand.names.clear, cx),
                window,
                cx,
            ))
    }

    /// The one primary action, and the way out without it.
    fn ways_out(&self, keys: &Keys, window: &mut Window, cx: &mut App) -> Div {
        let palette = &keys.palette;
        let (done, cancel) = (self.clone(), self.clone());
        let finish = keys
            .pressed(
                Named::new("done", self.names.done.clone()).keys("secondary-enter"),
                move |window, cx| done.done(window, cx),
                window,
                cx,
            )
            .h(grown(KEY))
            .px(grown(WORDS_PAD))
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(palette.accent_ink)
            .child(self.names.done.clone());
        div()
            .flex()
            .gap(grown(BARS_GAP))
            .child(keys.bar().bg(palette.accent).child(finish))
            .child(keys.bar().child(keys.key(
                IconName::Close,
                Named::new("close", self.names.cancel.clone()).keys("escape"),
                move |window, cx| cancel.closes(window, cx),
                window,
                cx,
            )))
    }

    /// The tools and the colours.
    fn tools(&self, keys: &Keys, window: &mut Window, cx: &mut App) -> [Stateful<Div>; 2] {
        let (tool, colour) = {
            let stage = &self.kept.read(cx).stage;
            (stage.tool, stage.colour)
        };
        let tools = Tool::ALL.map(|each| {
            self.signed(
                keys,
                Named::new(each.letter(), self.names.tool(each))
                    .keys(each.letter())
                    .chosen(tool == Some(each)),
                each.sign(),
                move |hand, window, cx| hand.choose(each, window, cx),
                window,
                cx,
            )
        });
        let colours = MarkColour::ALL.map(|each| {
            let hand = self.clone();
            keys.pressed(
                Named::new(format!("{each:?}"), self.names.colour(each)).chosen(colour == each),
                move |window, cx| hand.colours(each, window, cx),
                window,
                cx,
            )
            .size(grown(KEY))
            .child(
                div()
                    .size(grown(COLOUR))
                    .rounded_full()
                    .bg(on_screen(each.ink())),
            )
            .into_any_element()
        });
        [
            keys.bar()
                .id((self.id.clone(), "tools"))
                .role(Role::RadioGroup)
                .aria_label(self.names.tools.clone())
                .children(tools),
            keys.bar()
                .id((self.id.clone(), "colours"))
                .role(Role::RadioGroup)
                .aria_label(self.names.colours.clone())
                .children(colours),
        ]
    }

    /// The picture with what is drawn on it, and the pointer that draws.
    fn canvas(
        &self,
        name: &SharedString,
        data: std::sync::Arc<RenderImage>,
        sight: Sight,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let kept = self.kept.read(cx);
        let marks = kept.stage.marks().to_vec();
        let under_way = kept.stage.under_way.as_ref();
        let under_way = under_way.map(|under_way| Rc::new(Drawn::new(under_way.mark.clone())));
        let focused = self.stage.is_focused(window);
        let cross = kept
            .stage
            .cross
            .filter(|_| focused && kept.stage.tool.is_some());
        let tool = kept.stage.tool;
        let place = sight.fitting.place(sight.view);
        let (wider, higher) = sight.fitting.larger(sight.view);
        let held = self.looks.read(cx).held.is_some();
        let (drawing, pressing) = (self.clone(), self.clone());
        let painted = canvas(
            |_, _, _| {},
            move |room, (), window, _| {
                let whole = sight.place();
                let corners = light_box::corners(room, whole);
                // A picture too large for the graphics card shows as nothing; there is nobody to tell.
                let _ = window.paint_image(room, whole, corners, data, 0, false);
                let seen = ContentMask {
                    bounds: whole.intersect(&room),
                };
                window.with_content_mask(Some(seen), |window| {
                    for drawn in marks.iter().chain(&under_way) {
                        paint(drawn, sight, window);
                    }
                    if let Some(at) = cross {
                        paint_cross(sight.to_window(at), window);
                    }
                });
                if drawing.open {
                    light_box::dragged(&drawing.looks, sight.fitting, window);
                    drawing.listens(window);
                }
            },
        );
        let stage = div()
            .id((self.id.clone(), "picture"))
            .debug_selector(|| "image-markup-picture".into())
            .role(Role::Canvas)
            .aria_label(name.clone())
            .when_some(cross, |stage, at| {
                stage.aria_description(spoken(at, sight.picture()))
            })
            .track_focus(&self.stage)
            .tab_stop(true)
            .absolute()
            .left(place.origin.x)
            .top(place.origin.y)
            .w(place.size.width)
            .h(place.size.height)
            .map(|stage| match tool {
                Some(Tool::Words) => stage.cursor(CursorStyle::IBeam),
                Some(_) => stage.cursor(CursorStyle::Crosshair),
                None if held => stage.cursor(CursorStyle::ClosedHand),
                None if wider || higher => stage.cursor(CursorStyle::OpenHand),
                None => stage,
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                cx.stop_propagation();
                hold_still(cx);
                pressing.pressed(event, window, cx);
            })
            .when(focused && window.last_input_was_keyboard(), |stage| {
                stage.child(
                    div()
                        .absolute()
                        .inset(px(-FOCUS_LINE))
                        .border(px(FOCUS_LINE))
                        .border_color(Palette::of(cx).rail_ink),
                )
            });
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .child(painted.absolute().inset_0())
            .child(stage)
    }

    /// While the pointer draws: it moving anywhere draws on, the button coming up anywhere ends the mark.
    fn listens(&self, window: &mut Window) {
        let hand = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble && hand.drags(cx) {
                hand.follows(event, cx);
            }
        });
        let hand = self.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            let left = event.button == MouseButton::Left;
            if phase == DispatchPhase::Bubble && left && hand.drags(cx) {
                hand.lets_go(cx);
            }
        });
    }

    /// The field for the words under way, under them, or over them where there is no room.
    fn field(
        &self,
        sight: Sight,
        room: Size<Pixels>,
        palette: &Palette,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Div> {
        let kept = self.kept.read(cx);
        let input = kept.writing.as_ref()?.input.clone();
        let MarkShape::Words { at, .. } = &kept.stage.under_way.as_ref()?.mark.shape else {
            return None;
        };
        let line = Sizes::of(sight.picture()).words_line() / sight.scale;
        let at = sight.to_window(*at) - sight.origin;
        let [edge, wide, high, gap] = [
            EDGE,
            FIELD + 2. * FIELD_PAD,
            CONTROL_HEIGHT + 2. * FIELD_PAD,
            FIELD_GAP,
        ]
        .map(|length| interface_px(length, window, cx));
        let under = at.y + sight.view.scale(line) + gap;
        // The tools stand at the room's foot.
        let foot = room.height - edge * 2. - interface_px(KEY, window, cx) - high;
        let top = if under <= foot {
            under
        } else {
            at.y - gap - high
        };
        Some(
            div()
                .absolute()
                .left(at.x.min(room.width - wide - edge).max(edge))
                .top(top.min(foot).max(edge))
                .w(wide)
                .p(grown(FIELD_PAD))
                .rounded_full()
                .bg(palette.card)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(TextField::new(&input).name(self.names.text.clone())),
        )
    }
}

/// Where the crosshair is `at` on the `picture`, as a screen reader hears it: how far from its left, and from its top.
fn spoken(at: Point<f32>, picture: Size<f32>) -> SharedString {
    let formats = formats::current();
    let share = |at: f32, of: f32| formats.percent(f64::from((at / of * PER_CENT).round()), 0);
    format!(
        "{} · {}",
        share(at.x, picture.width),
        share(at.y, picture.height)
    )
    .into()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Bounds, Context, Entity, FocusHandle, InteractiveElement as _,
        IntoElement, Modifiers, MouseButton, ParentElement as _, Pixels, Point, Render,
        Styled as _, TestAppContext, VisualTestContext, Window, WindowOptions, div, point, px,
        size,
    };

    use crate::parts::{Dialog, ImageMarkup, Key, Mark, MarkColour, MarkShape, Markup};
    use crate::testing::Opened as _;

    /// The sample picture's size in pixels; a page of the web shows it at one on each px.
    const PICTURE: (f32, f32) = (480., 320.);

    /// A page that opens the room and keeps what it is told.
    struct Page {
        open: bool,
        given: Markup,
        done: Rc<RefCell<Vec<Markup>>>,
        cancelled: Rc<RefCell<Vec<bool>>>,
        /// What has the focus before the room opens.
        behind: FocusHandle,
        /// Whether it asks before what is drawn is lost.
        asks: bool,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let file =
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/pictures/dunes.png");
            let (done, cancelled) = (Rc::clone(&self.done), Rc::clone(&self.cancelled));
            let page = cx.entity();
            div()
                .size_full()
                .child(div().id("behind").track_focus(&self.behind))
                .child(
                    ImageMarkup::new("draw", file, "Dunes")
                        .open(self.open)
                        .markup(self.given.clone())
                        .on_done(move |markup, _, _| done.borrow_mut().push(markup))
                        .on_cancel(move |lost, _, _| cancelled.borrow_mut().push(lost)),
                )
                .child(Dialog::new("ask", "Discard?").open(self.asks).key(
                    Key::new("discard", "Discard").on_click(move |_, _, cx| {
                        page.update(cx, |page, cx| {
                            (page.open, page.asks) = (false, false);
                            cx.notify();
                        });
                    }),
                ))
        }
    }

    fn page(given: Markup, cx: &mut TestAppContext) -> (VisualTestContext, Entity<Page>) {
        let made: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
        let making = Rc::clone(&made);
        // The picture is read from its file, off the test's own thread.
        cx.executor().allow_parking();
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                cx.set_reduce_motion(true);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    let page = cx.new(|cx| Page {
                        open: true,
                        given,
                        done: Rc::default(),
                        cancelled: Rc::default(),
                        behind: cx.focus_handle(),
                        asks: false,
                    });
                    *making.borrow_mut() = Some(page.clone());
                    page
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.simulate_resize(size(px(900.), px(700.)));
        redrawn(&mut visual);
        (visual, made.take().expect("the page is made"))
    }

    fn redrawn(visual: &mut VisualTestContext) {
        visual.run_until_parked();
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
    }

    fn pressed(keys: &str, visual: &mut VisualTestContext) {
        for key in keys.split(' ') {
            visual.simulate_keystrokes(key);
            redrawn(visual);
        }
    }

    fn picture(visual: &mut VisualTestContext) -> Bounds<Pixels> {
        visual
            .debug_bounds("image-markup-picture")
            .expect("a picture is shown")
    }

    /// Where the picture's pixel `x`, `y` is seen while it is shown at one on each px.
    fn at(x: f32, y: f32, visual: &mut VisualTestContext) -> Point<Pixels> {
        picture(visual).origin + point(px(x), px(y))
    }

    fn dragged(from: Point<Pixels>, to: Point<Pixels>, visual: &mut VisualTestContext) {
        visual.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        redrawn(visual);
        visual.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        redrawn(visual);
        visual.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        redrawn(visual);
    }

    fn click(selector: &'static str, visual: &mut VisualTestContext) {
        let at = visual
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} is drawn"))
            .center();
        visual.simulate_click(at, Modifiers::none());
        redrawn(visual);
    }

    /// What a screen reader is told of what happened last.
    fn said(visual: &mut VisualTestContext) -> String {
        let tree = visual
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("a tree is built");
        let tree: serde_json::Value = serde_json::from_str(&tree).expect("it is JSON");
        let nodes = tree["nodes"].as_object().expect("nodes");
        let status = nodes.values().find(|node| node["aria"]["role"] == "Status");
        let said = status.and_then(|node| node["aria"]["value"].as_str());
        said.unwrap_or_else(|| panic!("{tree:#}")).to_owned()
    }

    /// What is drawn, as the app gets it with ⌘Enter; the room stays, for the page leaves it open.
    fn drawn(visual: &mut VisualTestContext, page: &Entity<Page>) -> Vec<Mark> {
        pressed("secondary-enter", visual);
        page.read_with(visual, |page, _| {
            let markup = page.done.borrow_mut().pop().expect("it is handed over");
            markup.marks().to_vec()
        })
    }

    #[gpui_kit::test]
    fn the_pointer_draws_in_the_pictures_pixels_at_every_zoom(cx: &mut TestAppContext) {
        let (mut visual, page) = page(Markup::default(), cx);
        assert_eq!(
            picture(&mut visual).size,
            size(px(PICTURE.0), px(PICTURE.1))
        );
        let (from, to) = (at(100., 80., &mut visual), at(200., 160., &mut visual));
        dragged(from, to, &mut visual);
        pressed("a", &mut visual);
        dragged(from, to, &mut visual);
        click("light-box-key:r", &mut visual);
        click("light-box-key:Blue", &mut visual);
        pressed("+", &mut visual);
        let near = picture(&mut visual);
        let share = |x: f32, y: f32| {
            near.origin
                + point(
                    near.size.width * (x / PICTURE.0),
                    near.size.height * (y / PICTURE.1),
                )
        };
        dragged(share(240., 160.), share(300., 200.), &mut visual);
        let marks = drawn(&mut visual, &page);
        let near = |at: Point<f32>, x: f32, y: f32| (at.x - x).abs() < 1. && (at.y - y).abs() < 1.;
        let [line, arrow, rectangle] = &marks[..] else {
            panic!("three marks: {marks:?}");
        };
        assert!(
            matches!(&line.shape, MarkShape::Line(places)
                if near(places[0], 100., 80.) && near(places[1], 200., 160.)),
            "{line:?}"
        );
        assert!(
            matches!(arrow.shape, MarkShape::Arrow { from, to }
                if near(from, 100., 80.) && near(to, 200., 160.)),
            "{arrow:?}"
        );
        assert_eq!(arrow.colour, MarkColour::Red);
        assert!(
            matches!(rectangle.shape, MarkShape::Rectangle { from, to }
                if near(from, 240., 160.) && near(to, 300., 200.)),
            "{rectangle:?}"
        );
        assert_eq!(rectangle.colour, MarkColour::Blue);
    }

    #[gpui_kit::test]
    fn words_are_written_in_a_field_and_set_by_enter_or_a_press_beside(cx: &mut TestAppContext) {
        let (mut visual, page) = page(Markup::default(), cx);
        pressed("t", &mut visual);
        let place = at(60., 40., &mut visual);
        visual.simulate_click(place, Modifiers::none());
        redrawn(&mut visual);
        // The letters of the tools are written here, and choose none.
        visual.simulate_input("part");
        redrawn(&mut visual);
        pressed("enter", &mut visual);
        visual.simulate_click(place, Modifiers::none());
        redrawn(&mut visual);
        visual.simulate_input("two");
        redrawn(&mut visual);
        let beside = at(300., 250., &mut visual);
        visual.simulate_click(beside, Modifiers::none());
        redrawn(&mut visual);
        let marks = drawn(&mut visual, &page);
        let words: Vec<&str> = marks
            .iter()
            .map(|mark| match &mark.shape {
                MarkShape::Words { words, .. } => words.as_str(),
                other => panic!("words: {other:?}"),
            })
            .collect();
        assert_eq!(
            words,
            ["part", "two"],
            "and the press beside began no third"
        );
    }

    #[gpui_kit::test]
    fn done_from_the_field_takes_its_words_along(cx: &mut TestAppContext) {
        let (mut visual, page) = page(Markup::default(), cx);
        pressed("t space", &mut visual);
        visual.simulate_input("last");
        redrawn(&mut visual);
        assert_eq!(drawn(&mut visual, &page).len(), 1);
    }

    #[gpui_kit::test]
    fn a_press_on_a_key_over_a_large_picture_draws_nothing(cx: &mut TestAppContext) {
        let (mut visual, page) = page(Markup::default(), cx);
        pressed("+ + + + +", &mut visual);
        let key = visual
            .debug_bounds("light-box-key:a")
            .expect("a tool's key");
        assert!(
            picture(&mut visual).contains(&key.center()),
            "it lies over the picture"
        );
        click("light-box-key:a", &mut visual);
        assert!(drawn(&mut visual, &page).is_empty());
    }

    #[gpui_kit::test]
    fn escape_lets_go_what_is_under_way_and_then_asks_to_close(cx: &mut TestAppContext) {
        let (mut visual, page) = page(Markup::default(), cx);
        pressed("t space", &mut visual);
        visual.simulate_input("gone");
        redrawn(&mut visual);
        pressed("escape", &mut visual);
        let cancelled = page.read_with(&visual, |page, _| Rc::clone(&page.cancelled));
        assert!(cancelled.borrow().is_empty(), "only the words went");
        // Begun by the keys, a mark goes too.
        pressed("a space right escape", &mut visual);
        assert!(cancelled.borrow().is_empty());
        pressed("escape", &mut visual);
        assert_eq!(*cancelled.borrow(), [false], "nothing is lost");
        let (from, to) = (at(10., 10., &mut visual), at(90., 90., &mut visual));
        dragged(from, to, &mut visual);
        pressed("escape", &mut visual);
        click("light-box-key:close", &mut visual);
        assert_eq!(*cancelled.borrow(), [false, true, true]);
        pressed("secondary-z escape", &mut visual);
        assert_eq!(cancelled.borrow().last(), Some(&false), "taken back");
    }

    #[gpui_kit::test]
    fn its_key_asks_to_close_and_says_that_words_would_be_lost(cx: &mut TestAppContext) {
        let (mut visual, page) = page(Markup::default(), cx);
        pressed("t space", &mut visual);
        visual.simulate_input("half a sent");
        redrawn(&mut visual);
        click("light-box-key:close", &mut visual);
        let cancelled = page.read_with(&visual, |page, _| Rc::clone(&page.cancelled));
        assert_eq!(*cancelled.borrow(), [true]);
        // The app asks, and the owner goes on: the words are still there.
        assert_eq!(drawn(&mut visual, &page).len(), 1);
    }

    #[gpui_kit::test]
    fn closed_from_a_dialog_over_it_the_focus_goes_back_to_the_page(cx: &mut TestAppContext) {
        let (mut visual, page) = page(Markup::default(), cx);
        let behind = page.read_with(&visual, |page, _| page.behind.clone());
        let turn = |open: bool, asks: bool, visual: &mut VisualTestContext| {
            page.update(visual, |page, cx| {
                (page.open, page.asks) = (open, asks);
                cx.notify();
            });
            redrawn(visual);
        };
        turn(false, false, &mut visual);
        visual.update(|window, cx| window.focus(&behind, cx));
        turn(true, false, &mut visual);
        turn(true, true, &mut visual);
        turn(true, false, &mut visual);
        let inside = visual.update(|window, cx| window.focused(cx));
        assert!(
            inside.is_some_and(|focus| focus != behind),
            "back in the room"
        );
        turn(true, true, &mut visual);
        turn(false, false, &mut visual);
        assert!(visual.update(|window, cx| window.focused(cx)) == Some(behind));
    }

    #[gpui_kit::test]
    fn what_is_done_twice_is_said_twice(cx: &mut TestAppContext) {
        let (mut visual, _) = page(Markup::default(), cx);
        visual.simulate_accessibility_activation();
        redrawn(&mut visual);
        let mut heard = Vec::new();
        for keys in ["a space right space", "space right space", "t space"] {
            pressed(keys, &mut visual);
            heard.push(said(&mut visual));
        }
        visual.simulate_input("Hier");
        pressed("enter", &mut visual);
        heard.push(said(&mut visual));
        for _ in 0..2 {
            pressed("secondary-z", &mut visual);
            heard.push(said(&mut visual));
        }
        let words = crate::lang::words();
        let expected = [
            (words.arrow, 1),
            (words.arrow, 2),
            (words.arrow, 2),
            (words.text, 3),
            (words.undo, 2),
            (words.undo, 1),
        ]
        .map(|(name, marks)| format!("{name} · {marks}"));
        assert_eq!(heard, expected);
    }

    #[gpui_kit::test]
    fn the_keys_draw_with_a_crosshair(cx: &mut TestAppContext) {
        let (mut visual, page) = page(Markup::default(), cx);
        // It begins in the middle of what is seen.
        pressed("space right right down space", &mut visual);
        pressed("r space shift-right shift-down enter", &mut visual);
        let marks = drawn(&mut visual, &page);
        assert_eq!(marks.len(), 2);
        let MarkShape::Line(places) = &marks[0].shape else {
            panic!("a line: {marks:?}");
        };
        let (first, last) = (places[0], places[places.len() - 1]);
        assert!((first.x - PICTURE.0 / 2.).abs() <= 1. && (first.y - PICTURE.1 / 2.).abs() <= 1.);
        assert_eq!(places.len(), 4);
        assert!(last.x > first.x && last.y > first.y);
        let MarkShape::Rectangle { from, to } = marks[1].shape else {
            panic!("a rectangle: {marks:?}");
        };
        assert_eq!(from, last, "from where the line ended");
        assert!(to.x - from.x > 2. * (last.x - first.x), "⇧ goes further");
    }

    #[gpui_kit::test]
    fn steps_go_back_and_forward_by_keys_and_by_the_rooms_own(cx: &mut TestAppContext) {
        let (mut visual, page) = page(Markup::default(), cx);
        for x in [50., 100.] {
            let (from, to) = (at(x, 10., &mut visual), at(x, 90., &mut visual));
            dragged(from, to, &mut visual);
        }
        pressed("secondary-z", &mut visual);
        assert_eq!(drawn(&mut visual, &page).len(), 1);
        let redo = if cfg!(target_os = "macos") {
            "cmd-shift-z"
        } else {
            "ctrl-y"
        };
        pressed(redo, &mut visual);
        assert_eq!(drawn(&mut visual, &page).len(), 2);
        click("light-box-key:clear", &mut visual);
        assert!(drawn(&mut visual, &page).is_empty());
        click("light-box-key:undo", &mut visual);
        assert_eq!(drawn(&mut visual, &page).len(), 2);
    }

    #[gpui_kit::test]
    fn with_no_tool_the_hand_moves_the_picture(cx: &mut TestAppContext) {
        let (mut visual, page) = page(Markup::default(), cx);
        pressed("+ + + + + p", &mut visual);
        let near = picture(&mut visual);
        let from = point(px(450.), px(350.));
        dragged(from, from + point(px(30.), px(20.)), &mut visual);
        assert_eq!(
            picture(&mut visual).origin - near.origin,
            point(px(30.), px(20.))
        );
        assert!(drawn(&mut visual, &page).is_empty());
    }

    #[gpui_kit::test]
    fn it_begins_with_what_the_app_gave_and_anew_each_time_it_opens(cx: &mut TestAppContext) {
        let given: Markup = [Mark::new(
            MarkShape::Line(vec![point(1., 1.), point(9., 9.)]),
            MarkColour::Green,
        )]
        .into_iter()
        .collect();
        let (mut visual, page) = page(given.clone(), cx);
        let (from, to) = (at(10., 10., &mut visual), at(90., 90., &mut visual));
        dragged(from, to, &mut visual);
        assert_eq!(drawn(&mut visual, &page).len(), 2);
        for open in [false, true] {
            page.update(&mut visual, |page, cx| {
                page.open = open;
                cx.notify();
            });
            redrawn(&mut visual);
            assert_eq!(visual.debug_bounds("image-markup").is_some(), open);
        }
        assert_eq!(drawn(&mut visual, &page), given.marks());
    }

    #[gpui_kit::test]
    fn a_press_on_the_dark_neither_closes_nor_draws(cx: &mut TestAppContext) {
        let (mut visual, page) = page(Markup::default(), cx);
        let beside = at(-60., 100., &mut visual);
        visual.simulate_click(beside, Modifiers::none());
        redrawn(&mut visual);
        assert!(drawn(&mut visual, &page).is_empty());
        page.read_with(&visual, |page, _| {
            assert!(page.cancelled.borrow().is_empty())
        });
    }

    #[gpui_kit::test]
    fn a_screen_reader_hears_the_tools_where_the_crosshair_is_and_what_was_done(
        cx: &mut TestAppContext,
    ) {
        let (mut visual, _) = page(Markup::default(), cx);
        visual.simulate_accessibility_activation();
        pressed("a space right space", &mut visual);
        let tree = visual
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("a tree is built");
        let words = crate::lang::words();
        let place = format!("{} · ", crate::formats::current().percent(52., 0));
        for said in [
            "Dunes",
            words.tools,
            words.pen,
            words.arrow,
            words.rectangle,
            words.text,
            words.colours,
            words.red,
            words.undo,
            words.clear_all,
            words.finish,
            words.cancel,
            &place,
        ] {
            assert!(tree.contains(said), "{said} in {tree}");
        }
    }
}
