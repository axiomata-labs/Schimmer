//! Menus. The picker: one choice among many, a well that shows what is chosen, and under it — on a click, Enter,
//! Space or an arrow key — a sheet with the options, unrolling from it and rolling back. The context menu: what can be
//! done with a thing, at the pointer, on a right click or a click with ⌃ held. Both keep the keys of a menu (see
//! [`super::overlay`]); closed, the focus goes back where it was.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::Button as BaseButton;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::back::Back;
use super::marker::Spots;
use super::overlay::{
    Asked, HANG, MenuItem, SHEET_INSET, Taken, WINDOW_ROOM, asked, items, list_height, menu_height,
    sheet,
};
use super::reading::{interface, interface_px};
use super::{CONTROL_HEIGHT, DISABLED, Inert as _, LABEL_LINE, bounds, bounds_hovered, grown};
use crate::motion::Turning;
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The picker's width, unless asked for another, and the room beside its words, px.
pub(super) const PICKER_WIDTH: f32 = 200.;
const PICKER_LEAD: f32 = 14.;
const PICKER_END: f32 = 10.;
/// A context menu's least width, px.
pub(super) const CONTEXT_WIDTH: f32 = 200.;
/// The share of its coming in which a sheet fades in: it is seen at once, and unrolls on.
const FADE_IN: f32 = 0.5;
/// A half turn: the picker's chevron turns over as the sheet comes.
const HALF_TURN: f32 = std::f32::consts::PI;

/// What a menu keeps from frame to frame.
pub(super) struct MenuState {
    pub(super) turning: Turning,
    /// The item under the light.
    lit: usize,
    /// Where the picker stood, or where the context menu was asked for, when last laid out.
    pub(super) at: Rc<Cell<Bounds<Pixels>>>,
    /// The sheet's focus: the keys reach it while it is open.
    focus: FocusHandle,
    /// Where the focus was before the menu opened: it goes back there.
    before: Back,
    scroll: ScrollHandle,
    /// The context menu's area: a stop for the Tab key, where ⇧F10 opens the menu.
    area: FocusHandle,
    /// Where the context menu's area stood when last laid out.
    region: Rc<Cell<Bounds<Pixels>>>,
}

impl MenuState {
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
            turning: Turning::default(),
            lit: 0,
            at: Rc::default(),
            focus: cx.focus_handle(),
            before: Back::default(),
            scroll: ScrollHandle::new(),
            area: cx.focus_handle(),
            region: Rc::default(),
        }
    }
}

/// The menu opened last in each window: while it is open, no tooltip is drawn there.
#[derive(Default)]
struct Opened(HashMap<WindowId, WeakEntity<MenuState>>);

impl Global for Opened {}

/// Notes that the menu of `state` opens in `window`.
fn note_opened(state: &Entity<MenuState>, window: &Window, cx: &mut App) {
    let menus = &mut cx.default_global::<Opened>().0;
    // A menu gone, with its window or without, leaves nothing behind.
    menus.retain(|_, menu| menu.upgrade().is_some());
    menus.insert(window.window_handle().window_id(), state.downgrade());
}

/// Whether a menu is open in `window`. Opening one closes any other there, so the last one opened tells.
pub(super) fn menu_open(window: &Window, cx: &App) -> bool {
    cx.try_global::<Opened>()
        .and_then(|menus| menus.0.get(&window.window_handle().window_id()))
        .and_then(WeakEntity::upgrade)
        .is_some_and(|menu| menu.read(cx).turning.open)
}

/// Opens the menu of `state` with the light on `lit`, or closes it and gives the focus back — only if it is still the
/// menu's: whatever took it since (a press elsewhere, the Tab key) keeps it.
pub(super) fn turn(
    state: &Entity<MenuState>,
    opens: bool,
    lit: usize,
    window: &mut Window,
    cx: &mut App,
) {
    if opens {
        note_opened(state, window, cx);
    }
    let held = state.read(cx).focus.contains_focused(window, cx) || window.focused(cx).is_none();
    let (focus, before) = state.update(cx, |state, cx| {
        state.turning.turn(opens);
        if opens {
            state.lit = lit;
            // The light's marker is the list's first child: the items follow it.
            state.scroll.scroll_to_item(lit + 1);
        }
        cx.notify();
        (state.focus.clone(), state.before.clone())
    });
    // Opening keeps where the focus was; closing hands it back.
    let before = if opens {
        before.opens(window, cx);
        before
    } else {
        before.closes(&focus, window, cx)
    };
    match (opens, before.place()) {
        (true, _) => window.focus(&focus, cx),
        (false, Some(before)) if held => window.focus(&before, cx),
        // Nothing to go back to: the focus leaves the sheet that is going.
        (false, None) if held => window.blur(cx),
        (false, _) => {}
    }
}

/// Closes the menu of `state` once the focus has left it — the Tab key, a press on something that takes the focus —:
/// an open menu without the focus would take no more keys.
pub(super) fn close_when_left(state: &Entity<MenuState>, window: &mut Window, cx: &mut App) {
    let menu = state.read(cx);
    if menu.turning.open && !menu.focus.contains_focused(window, cx) && window.focused(cx).is_some()
    {
        let state = state.clone();
        window.defer(cx, move |window, cx| turn(&state, false, 0, window, cx));
    }
}

/// What ← or → asks of an open menu in a menu bar: the menu beside it, before (`false`) or after (`true`).
pub(super) type Aside = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// The sheet of an open menu at `at` (under it for a picker, at its corner for a context menu), with `entries`;
/// `aside` answers ← and → in a menu bar.
#[allow(clippy::too_many_arguments)]
pub(super) fn menu_sheet(
    id: &ElementId,
    state: &Entity<MenuState>,
    entries: &[MenuItem],
    chosen: Option<usize>,
    at: Point<Pixels>,
    least_width: Pixels,
    spots: &Spots,
    shown: f32,
    take: Taken,
    aside: Option<Aside>,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let palette = Palette::of(cx).on_card();
    let (lit, focus, scroll, held) = {
        let state = state.read(cx);
        (
            state.lit,
            state.focus.clone(),
            state.scroll.clone(),
            state.at.get(),
        )
    };
    let usable: Vec<bool> = entries.iter().map(|item| !item.disabled).collect();
    let close = {
        let state = state.clone();
        Rc::new(move |window: &mut Window, cx: &mut App| turn(&state, false, 0, window, cx))
    };
    let light = {
        let state = state.clone();
        Rc::new(move |index: usize, cx: &mut App| {
            state.update(cx, |state, cx| {
                // A menu on its way out keeps its light where it was.
                if state.turning.open && state.lit != index {
                    state.lit = index;
                    cx.notify();
                }
            });
        })
    };
    let taken = {
        let (state, close, take) = (state.clone(), Rc::clone(&close), Rc::clone(&take));
        Rc::new(move |index: usize, window: &mut Window, cx: &mut App| {
            // A second press while it goes takes nothing more.
            if !state.read(cx).turning.open {
                return;
            }
            close(window, cx);
            take(index, window, cx);
        })
    };
    let list = items(
        entries,
        lit,
        chosen,
        spots,
        &palette,
        light,
        Rc::clone(&taken) as Taken,
    );
    let on_key = {
        let (state, close) = (state.clone(), Rc::clone(&close));
        move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
            let (lit, open) = {
                let state = state.read(cx);
                (state.lit, state.turning.open)
            };
            // A menu on its way out takes no more keys: they are for what has the focus again.
            if !open {
                return;
            }
            let key = event.keystroke.key.as_str();
            if let Some(aside) = aside
                .as_ref()
                .filter(|_| !event.keystroke.modifiers.modified())
                && matches!(key, "left" | "right")
            {
                cx.stop_propagation();
                aside(key == "right", window, cx);
                return;
            }
            match asked(lit, event.keystroke.key.as_str(), &usable) {
                Some(Asked::Light(next)) => state.update(cx, |state, cx| {
                    state.lit = next;
                    state.scroll.scroll_to_item(next + 1);
                    cx.notify();
                }),
                Some(Asked::Take) => taken(lit, window, cx),
                Some(Asked::Close) => close(window, cx),
                None => return,
            }
            cx.stop_propagation();
        }
    };
    let count = entries.len();
    deferred(interface(
        anchored()
            .position(at)
            .snap_to_window_with_margin(px(WINDOW_ROOM))
            .child(
                sheet(&palette)
                    .id((id.clone(), "sheet"))
                    .debug_selector(|| "menu-sheet".into())
                    .role(Role::Menu)
                    .track_focus(&focus)
                    .occlude()
                    .flex()
                    .flex_col()
                    .min_w(least_width)
                    // It unrolls: its upper edge stays, its height comes.
                    .h(grown(menu_height(count) * shown))
                    .overflow_hidden()
                    .opacity((shown / FADE_IN).min(1.))
                    // A press on what the menu hangs from is that one's to answer: it closes the menu itself.
                    .on_mouse_down_out(move |event, window, cx| {
                        if !held.contains(&event.position) {
                            close(window, cx);
                        }
                    })
                    .on_key_down(on_key)
                    .child(
                        div()
                            .id((id.clone(), "items"))
                            .relative()
                            .flex()
                            .flex_col()
                            // As tall as it will be from the first frame on, the sheet unrolling over it: brought into
                            // view in a sheet still without height, an item would be moved to its very edge.
                            .flex_none()
                            .h(grown(list_height(count)))
                            .px(grown(SHEET_INSET))
                            .overflow_y_scroll()
                            .track_scroll(&scroll)
                            .children(list),
                    ),
            ),
    ))
    .with_priority(1)
}

/// The pill of a picker: a well with what is chosen, and a chevron that turns over as its sheet comes.
pub(super) struct Pill {
    pub(super) id: ElementId,
    /// What a screen reader calls it.
    pub(super) name: SharedString,
    /// What is chosen, in the ink it wears.
    pub(super) label: Div,
    /// Px at the words' own size.
    pub(super) width: f32,
    pub(super) usable: bool,
    pub(super) open: bool,
    /// How far its sheet has come, from 0 to 1.
    pub(super) shown: f32,
}

impl Pill {
    /// The pill, whose clicks and keys are the picker's to answer.
    pub(super) fn draw(self, palette: &Palette, window: &mut Window, cx: &mut App) -> BaseButton {
        let focus = super::focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let edge = bounds_hovered(palette);
        BaseButton::new(self.id)
            .track_focus(&focus)
            .disabled(!self.usable)
            .accessibility_label(self.name)
            .aria_expanded(self.open)
            .when(self.usable, |pill| {
                pill.cursor_pointer()
                    .hover(move |style| style.border_color(edge))
            })
            .when(!self.usable, |pill| {
                pill.inert().cursor_not_allowed().opacity(DISABLED)
            })
            .relative()
            .flex_none()
            .w(grown(self.width))
            .h(grown(CONTROL_HEIGHT))
            .pl(grown(PICKER_LEAD))
            .pr(grown(PICKER_END))
            .justify_between()
            .rounded_full()
            .bg(palette.well)
            .border_1()
            .border_color(bounds(palette))
            .text_sm()
            .text_color(palette.ink)
            .keyed_ring(focused, window, cx)
            .child(
                self.label
                    .min_w_0()
                    .line_height(relative(LABEL_LINE))
                    .truncate(),
            )
            .child(
                Icon::new(IconName::ChevronDown)
                    .small()
                    .text_color(palette.quiet)
                    .rotate(radians(HALF_TURN * self.shown)),
            )
    }
}

/// A picker: one choice among many. Controlled: `on_pick` gets the option taken; the owner keeps it and draws again.
#[derive(IntoElement)]
pub struct Picker {
    id: ElementId,
    name: SharedString,
    options: Vec<MenuItem>,
    chosen: Option<usize>,
    placeholder: SharedString,
    width: f32,
    disabled: bool,
    posed_open: bool,
    pick: Option<Taken>,
}

impl Picker {
    /// A picker named `name` for a screen reader, of `options`, nothing chosen yet.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            options: options.into_iter().map(MenuItem::new).collect(),
            chosen: None,
            placeholder: SharedString::default(),
            width: PICKER_WIDTH,
            disabled: false,
            posed_open: false,
            pick: None,
        }
    }

    /// The option chosen.
    pub fn chosen(mut self, chosen: Option<usize>) -> Self {
        self.chosen = chosen;
        self
    }

    /// What it shows in the quiet ink while nothing is chosen ("Stimme wählen").
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Its width, px: the sheet is at least as wide.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Whether the choice cannot be changed: it shows what is chosen, fainter.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the option a click, Enter or Space takes.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }

    /// Whether the sheet stands open from the first frame on, and stays: for a picture of it, where nothing clicks
    /// and the focus is elsewhere. It is read when the picker first draws.
    pub fn posed_open(mut self, open: bool) -> Self {
        self.posed_open = open;
        self
    }
}

impl RenderOnce for Picker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let posed = self.posed_open;
        let lit = self
            .chosen
            .filter(|chosen| *chosen < self.options.len())
            .unwrap_or(0);
        let state = window.use_keyed_state((self.id.clone(), "menu"), cx, |_, cx| {
            let mut menu = MenuState::new(cx);
            // Posed open, it is open at rest — no way in to be seen —, the light on what is chosen.
            menu.turning.open = posed;
            menu.lit = lit;
            menu
        });
        let spots = Spots::keyed((self.id.clone(), "spots"), window, cx);
        let (open, shown, moving, at) = {
            let menu = state.read(cx);
            let (shown, moving) = menu.turning.shown(cx.reduce_motion());
            (menu.turning.open, shown, moving, Rc::clone(&menu.at))
        };
        if moving {
            window.request_animation_frame();
        }
        let count = self.options.len();
        let chosen = self.chosen.filter(|chosen| *chosen < count);
        let usable = !self.disabled && count > 0 && self.pick.is_some();
        if open && !usable && !posed {
            // Locked or emptied while it is open, it draws no menu: so it closes, or it would keep the keys, and the
            // window's tooltips away, for a menu nobody sees.
            let state = state.clone();
            window.defer(cx, move |window, cx| turn(&state, false, 0, window, cx));
        } else if !posed {
            close_when_left(&state, window, cx);
        }
        let label = match chosen {
            Some(chosen) => div().child(self.options[chosen].label.clone()),
            None => div().text_color(palette.quiet).child(self.placeholder),
        };
        let toggle = {
            let state = state.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                // The picker's click is its own: nothing under it gets it too.
                cx.stop_propagation();
                let opens = !state.read(cx).turning.open;
                turn(&state, opens, chosen.unwrap_or(0), window, cx);
            }
        };
        // An arrow key on the picker opens it, as on a menu of macOS.
        let arrow = {
            let state = state.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if matches!(event.keystroke.key.as_str(), "down" | "up")
                    && !event.keystroke.modifiers.modified()
                {
                    turn(&state, true, chosen.unwrap_or(0), window, cx);
                    cx.stop_propagation();
                }
            }
        };
        let noted = Rc::clone(&at);
        let pill = Pill {
            id: self.id.clone(),
            name: self.name,
            label,
            width: self.width,
            usable,
            open,
            shown,
        }
        .draw(&palette, window, cx)
        .when(usable, |pill| pill.on_click(toggle).on_key_down(arrow))
        .child(
            canvas(move |bounds, _, _| noted.set(bounds), |_, (), _, _| {})
                .absolute()
                .inset_0(),
        );
        let sheet = (usable && (open || shown > 0.)).then(|| {
            let held = at.get();
            menu_sheet(
                &self.id,
                &state,
                &self.options,
                chosen,
                point(held.left(), held.bottom() + px(HANG)),
                held.size.width,
                &spots,
                shown,
                self.pick.clone().unwrap_or_else(|| Rc::new(|_, _, _| {})),
                None,
                cx,
            )
        });
        div().flex_none().child(pill).children(sheet)
    }
}

/// A context menu over `area`: a right click there (or a click with ⌃ held, which macOS makes one) opens `items` at
/// the pointer; ⇧F10 opens them from the keys while the area has the focus.
#[derive(IntoElement)]
pub struct ContextMenu {
    id: ElementId,
    area: AnyElement,
    items: Vec<MenuItem>,
    take: Option<Taken>,
}

impl ContextMenu {
    /// A context menu of `items` over `area`.
    pub fn new(
        id: impl Into<ElementId>,
        area: impl IntoElement,
        items: impl IntoIterator<Item = MenuItem>,
    ) -> Self {
        Self {
            id: id.into(),
            area: area.into_any_element(),
            items: items.into_iter().collect(),
            take: None,
        }
    }

    /// Called with the item a click, Enter or Space takes.
    pub fn on_take(mut self, take: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.take = Some(Rc::new(take));
        self
    }
}

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state =
            window.use_keyed_state((self.id.clone(), "menu"), cx, |_, cx| MenuState::new(cx));
        let spots = Spots::keyed((self.id.clone(), "spots"), window, cx);
        let (open, shown, moving, at) = {
            let menu = state.read(cx);
            let (shown, moving) = menu.turning.shown(cx.reduce_motion());
            (menu.turning.open, shown, moving, menu.at.get())
        };
        if moving {
            window.request_animation_frame();
        }
        let first = self
            .items
            .iter()
            .position(|item| !item.disabled)
            .unwrap_or(0);
        let opens = {
            let state = state.clone();
            move |position: Point<Pixels>, window: &mut Window, cx: &mut App| {
                // Where it was asked for, as a point: the sheet hangs from there.
                state
                    .read(cx)
                    .at
                    .set(Bounds::new(position, size(px(0.), px(0.))));
                turn(&state, true, first, window, cx);
            }
        };
        let (area, region) = {
            let menu = state.read(cx);
            (menu.area.clone(), Rc::clone(&menu.region))
        };
        let noted = Rc::clone(&region);
        let by_key = opens.clone();
        close_when_left(&state, window, cx);
        let sheet = (open || shown > 0.).then(|| {
            menu_sheet(
                &self.id,
                &state,
                &self.items,
                None,
                at.origin,
                interface_px(CONTEXT_WIDTH, window, cx),
                &spots,
                shown,
                self.take.clone().unwrap_or_else(|| Rc::new(|_, _, _| {})),
                None,
                cx,
            )
        });
        div()
            .id(self.id.clone())
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                cx.stop_propagation();
                opens(event.position, window, cx);
            })
            // From the keys: ⇧F10 or the menu key, as on the other desktops; it hangs from the area's top left.
            .track_focus(&area)
            .on_key_down(move |event, window, cx| {
                let key = event.keystroke.key.as_str();
                let asks = (key == "f10" && event.keystroke.modifiers.shift) || key == "menu";
                if asks {
                    cx.stop_propagation();
                    by_key(region.get().origin, window, cx);
                }
            })
            .relative()
            .child(
                canvas(move |bounds, _, _| noted.set(bounds), |_, (), _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(self.area)
            .children(sheet)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{
        AppContext as _, Bounds, Context, InteractiveElement as _, IntoElement, Modifiers,
        MouseButton, ParentElement as _, Pixels, Render, ScrollDelta, ScrollEvent, Styled as _,
        TestAppContext, VisualTestContext, Window, WindowOptions, div, point, px,
    };

    use super::{ContextMenu, MenuItem, Picker, SHEET_INSET};
    use crate::motion::COMES;
    use crate::testing::Opened as _;

    /// More options than a menu shows at once; one far down among them, and one seen without scrolling.
    const MANY: usize = 30;
    const FAR: usize = 20;
    const NEAR: usize = 3;

    /// An area with a short menu, and a picker with a long one, of which the given option is chosen.
    struct Page(usize);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let options = (0..MANY).map(|index| format!("Option {index}"));
            div()
                .flex()
                .flex_col()
                .items_start()
                .child(ContextMenu::new(
                    "context",
                    div()
                        .debug_selector(|| "area".into())
                        .w(px(300.))
                        .h(px(40.)),
                    [MenuItem::new("Rename"), MenuItem::new("Delete")],
                ))
                .child(
                    div().debug_selector(|| "picker".into()).child(
                        Picker::new("picker", "Option", options)
                            .chosen(Some(self.0))
                            .on_pick(|_, _, _| {}),
                    ),
                )
        }
    }

    fn opened(chosen: usize, cx: &mut TestAppContext) -> VisualTestContext {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| Page(chosen))
                })
            })
            .opened(cx)
            .0;
        let visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        visual
    }

    fn at(name: &'static str, visual: &mut VisualTestContext) -> Bounds<Pixels> {
        visual.debug_bounds(name).expect("it is drawn")
    }

    /// Presses `button` on `name`, which opens a menu, and waits until the menu has come.
    fn open(name: &'static str, button: MouseButton, visual: &mut VisualTestContext) {
        let middle = at(name, visual).center();
        visual.simulate_mouse_down(middle, button, Modifiers::none());
        visual.simulate_mouse_up(middle, button, Modifiers::none());
        let coming = at("menu-sheet", visual).size.height;
        // A menu comes by the clock on the wall: how far it had come at first is the machine's speed.
        std::thread::sleep(COMES);
        drawn(visual);
        assert!(
            coming < at("menu-sheet", visual).size.height,
            "it is drawn on its way first"
        );
    }

    fn drawn(visual: &mut VisualTestContext) {
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
    }

    /// Turns the wheel over the menu by `by` px; down is less than nothing.
    fn wheel(by: f32, visual: &mut VisualTestContext) {
        let position = at("menu-sheet", visual).center();
        visual.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.), px(by))),
            ..ScrollEvent::default()
        });
        drawn(visual);
    }

    /// Whether the room above and below is the same, and there at all. GPUI lays out on the screen's own pixels, two
    /// to a px here: one of them may be on either side.
    fn even(above: Pixels, below: Pixels) -> bool {
        const SCREEN_PIXEL: f32 = 0.5;
        above > px(SHEET_INSET) && (above - below).abs() <= px(SCREEN_PIXEL)
    }

    #[gpui_kit::test]
    fn a_menu_that_fits_has_the_same_room_above_and_below_its_items(cx: &mut TestAppContext) {
        let mut visual = opened(NEAR, cx);
        open("area", MouseButton::Right, &mut visual);
        for turned in [0., -50.] {
            wheel(turned, &mut visual);
            let sheet = at("menu-sheet", &mut visual);
            let above = at("menu-item:0", &mut visual).top() - sheet.top();
            let below = sheet.bottom() - at("menu-item:1", &mut visual).bottom();
            assert!(
                even(above, below),
                "{above} above and {below} below, the wheel turned by {turned}"
            );
        }
    }

    #[gpui_kit::test]
    fn a_long_menu_stays_at_its_top_where_what_is_chosen_is_seen_there(cx: &mut TestAppContext) {
        let mut visual = opened(NEAR, cx);
        open("picker", MouseButton::Left, &mut visual);
        let above = at("menu-item:0", &mut visual).top() - at("menu-sheet", &mut visual).top();
        assert!(above > px(SHEET_INSET), "{above} above the first");
    }

    #[gpui_kit::test]
    fn a_long_menu_opens_at_what_is_chosen_and_ends_with_its_room(cx: &mut TestAppContext) {
        let mut visual = opened(FAR, cx);
        open("picker", MouseButton::Left, &mut visual);
        let sheet = at("menu-sheet", &mut visual);
        let chosen = at("menu-item:20", &mut visual);
        assert!(
            sheet.top() < chosen.top() && chosen.bottom() < sheet.bottom(),
            "the chosen {chosen:?} is seen in {sheet:?}"
        );

        wheel(5000., &mut visual);
        let above = at("menu-item:0", &mut visual).top() - sheet.top();
        wheel(-5000., &mut visual);
        let below = sheet.bottom() - at("menu-item:29", &mut visual).bottom();
        assert!(
            even(above, below),
            "{above} over the first and {below} under the last"
        );
    }
}
