//! Keys that open a menu of what can be done. The dropdown key: a key with a chevron; a click, Enter or Space unrolls
//! its menu under it. The split key: the one thing done most, and beside it, joined into one pill, a chevron for the
//! others. The menu bar: a row of words, each with its menu, as at the top of a window — once one is open, the pointer
//! moving over another opens that one, and ← → go from menu to menu. All keep the keys of a menu
//! ([`super::overlay`]); closed, the focus goes back to the key that opened it.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::key::Half;
use super::marker::Spots;
use super::menu::{Aside, MenuState, close_when_left, menu_sheet, turn};
use super::overlay::{HANG, MenuItem, Taken};
use super::reading::interface_px;
use super::{Key, focus_of, grown};

/// The least width of a menu that hangs from a key, px: a menu as narrow as a short word would cut its items.
const MENU_LEAST: f32 = 180.;
/// The room between the two halves of a split key, px: a hairline of the slab between them.
const SPLIT_GAP: f32 = 2.;
/// The room between the words of a menu bar, px.
const BAR_GAP: f32 = 2.;

type Run = Rc<dyn Fn(&mut Window, &mut App)>;
type TakenIn = Rc<dyn Fn(usize, usize, &mut Window, &mut App)>;

/// The first item of `items` that can be taken: the light starts there.
fn first_usable(items: &[MenuItem]) -> usize {
    items.iter().position(|item| !item.disabled).unwrap_or(0)
}

/// A menu hanging from what `at` measures, kept as `state`.
struct Hung {
    state: Entity<MenuState>,
    open: bool,
    at: Rc<Cell<Bounds<Pixels>>>,
    sheet: Option<AnyElement>,
}

/// The menu `id` of `items`, its sheet drawn while it is open or on its way: `take` is told the item taken, `aside`
/// answers ← and →.
fn hang(
    id: &ElementId,
    items: &[MenuItem],
    take: Option<Taken>,
    aside: Option<Aside>,
    window: &mut Window,
    cx: &mut App,
) -> Hung {
    let state = window.use_keyed_state((id.clone(), "menu"), cx, |_, cx| MenuState::new(cx));
    let spots = Spots::keyed((id.clone(), "spots"), window, cx);
    let (open, shown, moving, at) = {
        let menu = state.read(cx);
        let (shown, moving) = menu.turning.shown(cx.reduce_motion());
        (menu.turning.open, shown, moving, Rc::clone(&menu.at))
    };
    if moving {
        window.request_animation_frame();
    }
    close_when_left(&state, window, cx);
    let sheet = (open || shown > 0.).then(|| {
        let held = at.get();
        menu_sheet(
            id,
            &state,
            items,
            None,
            point(held.left(), held.bottom() + px(HANG)),
            held.size.width.max(interface_px(MENU_LEAST, window, cx)),
            &spots,
            shown,
            take.unwrap_or_else(|| Rc::new(|_, _, _| {})),
            aside,
            cx,
        )
        .into_any_element()
    });
    Hung {
        state,
        open,
        at,
        sheet,
    }
}

/// Opens the menu of `state` if it is closed, closes it if it is open.
fn toggle(state: &Entity<MenuState>, items: &[MenuItem], window: &mut Window, cx: &mut App) {
    let opens = !state.read(cx).turning.open;
    turn(state, opens, first_usable(items), window, cx);
}

/// A menu of `items` hanging from a key its caller draws itself — the dock's key for more, in the rail's colours —:
/// `key` draws it in the window, told whether the menu is open and given what opens or closes it; `take` is told the
/// item taken. The menu keeps its keys, as a dropdown key's does.
pub(crate) fn hung_from(
    id: ElementId,
    items: Vec<MenuItem>,
    take: impl Fn(usize, &mut Window, &mut App) + 'static,
    key: impl FnOnce(bool, Rc<dyn Fn(&mut Window, &mut App)>, &mut Window, &mut App) -> AnyElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let hung = hang(&id, &items, Some(Rc::new(take)), None, window, cx);
    let (state, items) = (hung.state.clone(), Rc::new(items));
    let toggled: Run = Rc::new(move |window, cx| toggle(&state, &items, window, cx));
    div()
        .flex_none()
        .relative()
        .child(measured(hung.at))
        .child(key(hung.open, toggled, window, cx))
        .children(hung.sheet)
        .into_any_element()
}

/// An invisible child that notes where what holds it stands: the menu hangs from there.
fn measured(at: Rc<Cell<Bounds<Pixels>>>) -> impl IntoElement {
    canvas(move |bounds, _, _| at.set(bounds), |_, (), _, _| {})
        .absolute()
        .inset_0()
}

/// A key that opens a menu.
#[derive(IntoElement)]
pub struct DropdownKey {
    id: ElementId,
    label: SharedString,
    icon: Option<IconName>,
    items: Vec<MenuItem>,
    take: Option<Taken>,
    quiet: bool,
    /// Whether it is small, to sit in a row of text.
    small: bool,
    disabled: bool,
    /// What a screen reader hears in place of its word.
    spoken: Option<SharedString>,
    /// Its name in a tooltip: for a key with only a sign.
    tooltip: Option<SharedString>,
    /// Whether it goes without the chevron after its word: a toolbar's key for more.
    bare: bool,
    /// The focus it tracks where what holds it keeps it, and whether the Tab key stops at it.
    focus: Option<(FocusHandle, bool)>,
    /// Whether its word stands small under its sign.
    stacked: bool,
    /// Whether it fills the width it is given.
    fills: bool,
}

impl DropdownKey {
    /// A key with `label` on it that opens `items`.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        items: impl IntoIterator<Item = MenuItem>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            items: items.into_iter().collect(),
            take: None,
            quiet: false,
            small: false,
            disabled: false,
            spoken: None,
            tooltip: None,
            bare: false,
            focus: None,
            stacked: false,
            fills: false,
        }
    }

    /// It fills the width it is given, as [`Key::fills`].
    pub(crate) fn fills(mut self) -> Self {
        self.fills = true;
        self
    }

    /// Only its sign ([`Self::icon`]) and its chevron; `name` in its tooltip and for a screen reader — the word given
    /// to [`Self::new`] is not shown. With [`Self::bare`] only its sign: a lane's or a row's menu behind "⋯".
    pub fn wordless(mut self, name: impl Into<SharedString>) -> Self {
        self.tooltip = Some(name.into());
        self.label = SharedString::default();
        self
    }

    /// Without the chevron after its word or its sign: where the sign already says that a menu opens.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    /// Its word small under its sign, as [`Key::stacked`].
    pub(crate) fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }

    /// It tracks `focus`, which what holds it keeps, instead of a focus of its own; a Tab stop only where `tab_stop`.
    pub(crate) fn focus(mut self, focus: FocusHandle, tab_stop: bool) -> Self {
        self.focus = Some((focus, tab_stop));
        self
    }

    /// What a screen reader hears in place of its word ("Geschwindigkeit: 1,5×" for a key that says "1,5×").
    pub(crate) fn spoken(mut self, spoken: impl Into<SharedString>) -> Self {
        self.spoken = Some(spoken.into());
        self
    }

    /// A sign before its word.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Only its word until it is pointed at, as [`Key::quiet`].
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// Small, as [`Key::small`], its chevron smaller too: to stand beside small keys. Its menu keeps its size.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// Whether it cannot be pressed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the item a click, Enter or Space takes.
    pub fn on_take(mut self, take: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.take = Some(Rc::new(take));
        self
    }
}

impl RenderOnce for DropdownKey {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hung = hang(&self.id, &self.items, self.take, None, window, cx);
        let (state, items) = (hung.state.clone(), Rc::new(self.items));
        let key = Key::new(self.id, self.label)
            .when(!self.bare, |key| key.trail(IconName::ChevronDown))
            .when_some(self.tooltip, Key::tooltip)
            .when_some(self.focus, |key, (focus, tab_stop)| {
                key.focus(focus, tab_stop)
            })
            .when(self.stacked, Key::stacked)
            .when(self.fills, Key::fills)
            .expanded(hung.open)
            .disabled(self.disabled)
            .when_some(self.icon, Key::icon)
            .when(self.quiet, Key::quiet)
            .when(self.small, Key::small)
            .when_some(self.spoken, Key::spoken)
            .on_click(move |_, window, cx| toggle(&state, &items, window, cx));
        let held = div()
            .flex_none()
            .relative()
            .child(measured(hung.at))
            .child(key)
            .children(hung.sheet);
        // A key that fills its width needs its holder to be that wide; any other keeps its own, so its menu hangs
        // under it and not under the column a form stretched it to.
        if self.fills {
            held.w_full().into_any_element()
        } else {
            super::own_width(held).into_any_element()
        }
    }
}

/// The one thing done most, and a menu of the others beside it.
#[derive(IntoElement)]
pub struct SplitKey {
    id: ElementId,
    label: SharedString,
    menu_name: SharedString,
    items: Vec<MenuItem>,
    run: Option<Run>,
    take: Option<Taken>,
    primary: bool,
    disabled: bool,
}

impl SplitKey {
    /// A key with `label` on it, and beside it a chevron named `menu_name` for a screen reader ("Weitere
    /// Exportformate") that opens `items`.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        menu_name: impl Into<SharedString>,
        items: impl IntoIterator<Item = MenuItem>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            menu_name: menu_name.into(),
            items: items.into_iter().collect(),
            run: None,
            take: None,
            primary: false,
            disabled: false,
        }
    }

    /// It is the one primary action of the page: both halves wear the accent.
    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    /// Whether neither half can be pressed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called when the key itself is pressed: a click, Enter or Space.
    pub fn on_click(mut self, run: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.run = Some(Rc::new(run));
        self
    }

    /// Called with the item of the menu a click, Enter or Space takes.
    pub fn on_take(mut self, take: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.take = Some(Rc::new(take));
        self
    }
}

impl RenderOnce for SplitKey {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hung = hang(&self.id, &self.items, self.take, None, window, cx);
        let (state, items) = (hung.state.clone(), Rc::new(self.items));
        let run = self.run;
        let label = self.label.clone();
        let action = Key::new((self.id.clone(), "run"), self.label)
            .half(Half::Start)
            .disabled(self.disabled)
            .when(self.primary, Key::primary)
            .on_click(move |_, window, cx| {
                if let Some(run) = &run {
                    run(window, cx);
                }
            });
        let more = Key::icon_only(
            (self.id.clone(), "more"),
            IconName::ChevronDown,
            self.menu_name,
        )
        .half(Half::End)
        .expanded(hung.open)
        .disabled(self.disabled)
        .when(self.primary, Key::primary)
        .on_click(move |_, window, cx| toggle(&state, &items, window, cx));
        let pair = div()
            .id(self.id)
            .role(Role::Group)
            // The pair is named by what its key does; the half beside it says it opens more.
            .aria_label(label)
            .flex_none()
            .relative()
            .flex()
            .items_center()
            .gap(grown(SPLIT_GAP))
            .child(measured(hung.at))
            .child(action)
            .child(more)
            .children(hung.sheet);
        super::own_width(pair)
    }
}

/// A row of menus, as at the top of a window.
#[derive(IntoElement)]
pub struct MenuBar {
    id: ElementId,
    name: SharedString,
    menus: Vec<(SharedString, Vec<MenuItem>)>,
    take: Option<TakenIn>,
}

impl MenuBar {
    /// An empty menu bar named `name` for a screen reader ("Menüs").
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            menus: Vec::new(),
            take: None,
        }
    }

    /// A menu at its end: `title` in the bar ("Datei"), `items` in its sheet.
    pub fn menu(
        mut self,
        title: impl Into<SharedString>,
        items: impl IntoIterator<Item = MenuItem>,
    ) -> Self {
        self.menus.push((title.into(), items.into_iter().collect()));
        self
    }

    /// Called with the menu and the item in it a click, Enter or Space takes.
    pub fn on_take(mut self, take: impl Fn(usize, usize, &mut Window, &mut App) + 'static) -> Self {
        self.take = Some(Rc::new(take));
        self
    }
}

/// The ids of a menu bar's titles and of their menus.
fn bar_ids(id: &ElementId, count: usize) -> Vec<ElementId> {
    (0..count)
        .map(|index| ElementId::from((id.clone(), SharedString::from(format!("menu-{index}")))))
        .collect()
}

/// The menu beside `from` among `count`, after it (`forward`) or before it, round at either end.
pub(crate) fn beside(from: usize, count: usize, forward: bool) -> usize {
    if forward {
        (from + 1) % count
    } else {
        (from + count - 1) % count
    }
}

impl RenderOnce for MenuBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let count = self.menus.len();
        let ids = bar_ids(&self.id, count);
        let states: Rc<Vec<Entity<MenuState>>> = Rc::new(
            ids.iter()
                .map(|id| {
                    window.use_keyed_state((id.clone(), "menu"), cx, |_, cx| MenuState::new(cx))
                })
                .collect(),
        );
        let firsts: Rc<Vec<usize>> = Rc::new(
            self.menus
                .iter()
                .map(|(_, items)| first_usable(items))
                .collect(),
        );
        let titles: Rc<Vec<FocusHandle>> =
            Rc::new(ids.iter().map(|id| focus_of(id, window, cx)).collect());
        // From the open menu `from` to `to`: the one closes, the other opens, and closing it later gives the focus
        // to its own title.
        let switch = {
            let (states, firsts, titles) = (states.clone(), firsts.clone(), titles.clone());
            Rc::new(
                move |from: usize, to: usize, window: &mut Window, cx: &mut App| {
                    turn(&states[from], false, 0, window, cx);
                    window.focus(&titles[to], cx);
                    turn(&states[to], true, firsts[to], window, cx);
                },
            )
        };
        let open_one = {
            let states = states.clone();
            move |cx: &App| states.iter().position(|state| state.read(cx).turning.open)
        };
        let menus: Vec<AnyElement> = self
            .menus
            .into_iter()
            .enumerate()
            .map(|(index, (title, items))| {
                let take = self.take.clone().map(|take| {
                    Rc::new(move |item: usize, window: &mut Window, cx: &mut App| {
                        take(index, item, window, cx)
                    }) as Taken
                });
                let aside = {
                    let switch = switch.clone();
                    Rc::new(move |forward: bool, window: &mut Window, cx: &mut App| {
                        switch(index, beside(index, count, forward), window, cx);
                    }) as Aside
                };
                let hung = hang(&ids[index], &items, take, Some(aside), window, cx);
                let (state, items) = (hung.state.clone(), Rc::new(items));
                let (over, open_one) = (switch.clone(), open_one.clone());
                let key = Key::new(ids[index].clone(), title)
                    .quiet()
                    .chosen(hung.open)
                    .expanded(hung.open)
                    .on_click(move |_, window, cx| toggle(&state, &items, window, cx));
                div()
                    .id((ids[index].clone(), "title"))
                    .flex_none()
                    .relative()
                    // With a menu of the bar open, the pointer coming over another title opens that one.
                    .on_hover(move |hovered, window, cx| {
                        if let Some(from) = open_one(cx).filter(|from| *hovered && *from != index) {
                            over(from, index, window, cx);
                        }
                    })
                    .child(measured(hung.at))
                    .child(key)
                    .children(hung.sheet)
                    .into_any_element()
            })
            .collect();
        div()
            .id(self.id)
            .role(Role::MenuBar)
            .aria_label(self.name)
            .flex()
            .flex_none()
            .items_center()
            .gap(grown(BAR_GAP))
            .children(menus)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{
        AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
        Styled as _, TestAppContext, VisualTestContext, Window, WindowOptions, div, px,
    };

    use super::{DropdownKey, Key, MenuItem, beside};
    use crate::testing::Opened as _;

    /// Keys with the same word, each in a holder as large as the key.
    struct Keys;

    impl Render for Keys {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let held = |name: &'static str, key: gpui_kit::AnyElement| {
                div().debug_selector(move || name.into()).child(key)
            };
            let menu = |id: &'static str| DropdownKey::new(id, "Always", [MenuItem::new("Here")]);
            div()
                .flex()
                .items_start()
                .child(held(
                    "key",
                    Key::new("a", "Always").small().into_any_element(),
                ))
                .child(held("bare", menu("b").small().bare().into_any_element()))
                .child(held("small", menu("c").small().into_any_element()))
                .child(held("usual", menu("d").into_any_element()))
                .child(held("usual-bare", menu("e").bare().into_any_element()))
        }
    }

    #[gpui_kit::test]
    fn a_small_dropdown_key_is_as_large_as_a_small_key(cx: &mut TestAppContext) {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Keys))
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        let mut size = |name| visual.debug_bounds(name).expect("the key is drawn").size;
        let (key, bare, small, usual) = (size("key"), size("bare"), size("small"), size("usual"));
        assert_eq!(bare, key, "without its chevron it is the small key");
        assert_eq!(small.height, key.height, "its chevron makes it no higher");
        assert!(small.height < usual.height);
        // What the chevron adds to a key's width: its own, and the gap before it, which is the same in both.
        let (chevron, usual_chevron) = (
            small.width - bare.width,
            usual.width - size("usual-bare").width,
        );
        assert!(chevron > px(0.), "its chevron stands after its word");
        assert!(chevron < usual_chevron, "its chevron is smaller too");
    }

    #[test]
    fn the_arrows_go_round_the_menus_of_a_bar() {
        assert_eq!(beside(0, 3, true), 1);
        assert_eq!(beside(2, 3, true), 0);
        assert_eq!(beside(0, 3, false), 2);
    }
}
