//! The font picker: a typeface among all there are ([`crate::font::families`]). A picker's pill shows the one chosen;
//! under it opens a field to search with over a long list, every name set in its own typeface. ↓ ↑ and ⇞ ⇟ light one
//! while the focus stays in the field, Enter or a click takes it, Escape and Tab close.
//!
//! The first row may stand for no choice of one's own ([`FontPicker::own`]): "as the interface".

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::component::live_region::LiveRegion;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::intercept::intercept_keys;
use super::menu::{PICKER_WIDTH, Pill};
use super::overlay::{ITEM_CORNER, ITEM_GAP, ITEM_HEIGHT, ITEM_PAD};
use super::{Popover, SearchField, grown};
use crate::font::{Family, families};
use crate::motion::Turning;
use crate::shell::Palette;

/// The list's least width, px: room for a long name in a wide typeface.
const LIST_LEAST: f32 = 280.;
/// The most rows seen at once, and how far ⇞ and ⇟ go.
const ROWS_SEEN: usize = 9;
/// The room between the field and the list, px.
const LIST_GAP: f32 = 8.;

type Picked = Rc<dyn Fn(Option<SharedString>, &mut Window, &mut App)>;

/// What a font picker keeps from frame to frame.
struct Kept {
    turning: Turning,
    field: Entity<InputState>,
    /// The row under the light, and the words it was lit for: when they change, it goes to the first.
    lit: usize,
    lit_for: SharedString,
    /// Whether the list still has to come to the row chosen: the typefaces may be found only later.
    to_chosen: bool,
    scroll: UniformListScrollHandle,
}

/// A row: no choice of one's own, or a typeface.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Row {
    Own(SharedString),
    Family(SharedString),
}

impl Row {
    fn label(&self) -> &SharedString {
        match self {
            Row::Own(label) | Row::Family(label) => label,
        }
    }

    /// What is chosen with it.
    fn family(&self) -> Option<SharedString> {
        match self {
            Row::Own(_) => None,
            Row::Family(name) => Some(name.clone()),
        }
    }
}

/// The rows for what was `typed`: those that begin with it, then those that hold it, ignoring case; all of them for
/// nothing typed. `own` comes first.
fn rows(
    own: Option<&SharedString>,
    families: &[Family],
    monospaced: bool,
    typed: &str,
) -> Vec<Row> {
    let typed = typed.trim().to_lowercase();
    let all = own.cloned().map(Row::Own).into_iter().chain(
        families
            .iter()
            .filter(|family| family.monospaced || !monospaced)
            .map(|family| Row::Family(family.name.clone())),
    );
    let (mut beginning, mut holding) = (Vec::new(), Vec::new());
    for row in all {
        let label = row.label().to_lowercase();
        if label.starts_with(&typed) {
            beginning.push(row);
        } else if label.contains(&typed) {
            holding.push(row);
        }
    }
    beginning.append(&mut holding);
    beginning
}

/// Everything a font picker needs to answer a key or a click, as it was drawn last.
#[derive(Clone)]
struct Fonts {
    kept: Entity<Kept>,
    rows: Rc<Vec<Row>>,
    chosen: Option<SharedString>,
    pick: Option<Picked>,
}

impl Fonts {
    /// Opens or closes it: opening, the field is empty and the light on what is chosen.
    fn turn(&self, open: bool, window: &mut Window, cx: &mut App) {
        self.kept.update(cx, |kept, cx| {
            kept.turning.turn(open);
            if open {
                kept.field
                    .update(cx, |field, cx| field.set_value("", window, cx));
                kept.lit_for = SharedString::default();
                kept.to_chosen = true;
            }
            cx.notify();
        });
    }

    fn light(&self, at: usize, cx: &mut App) {
        self.kept.update(cx, |kept, cx| {
            if kept.lit != at {
                kept.lit = at;
                cx.notify();
            }
        });
    }

    fn take(&self, at: usize, window: &mut Window, cx: &mut App) {
        // On its way out it takes nothing more: a second click while it fades is not a second choice.
        if !self.kept.read(cx).turning.open {
            return;
        }
        let Some(row) = self.rows.get(at) else {
            return;
        };
        self.turn(false, window, cx);
        if let Some(pick) = &self.pick {
            pick(row.family(), window, cx);
        }
    }

    /// Answers `keystroke` while the list is open: whether it was the list's.
    fn key(&self, keystroke: &Keystroke, window: &mut Window, cx: &mut App) -> bool {
        let (open, field, lit) = {
            let kept = self.kept.read(cx);
            (kept.turning.open, kept.field.clone(), kept.lit)
        };
        if !open || !field.focus_handle(cx).is_focused(window) || keystroke.modifiers.modified() {
            return false;
        }
        let last = self.rows.len().saturating_sub(1);
        let to = match keystroke.key.as_str() {
            "down" if lit >= last => 0,
            "down" => lit + 1,
            "up" => lit.checked_sub(1).unwrap_or(last),
            "pagedown" => (lit + ROWS_SEEN).min(last),
            "pageup" => lit.saturating_sub(ROWS_SEEN),
            "enter" => {
                self.take(lit, window, cx);
                return true;
            }
            "escape" | "tab" => {
                self.turn(false, window, cx);
                return true;
            }
            _ => return false,
        };
        self.light(to, cx);
        self.kept
            .read(cx)
            .scroll
            .scroll_to_item(to, ScrollStrategy::Nearest);
        true
    }

    /// The rows `range` of the list, each name in its own typeface.
    fn draw(&self, range: Range<usize>, palette: &Palette, cx: &App) -> Vec<AnyElement> {
        let lit = self.kept.read(cx).lit;
        range
            .filter_map(|at| Some((at, self.rows.get(at)?)))
            .map(|(at, row)| {
                let (over, taken) = (self.clone(), self.clone());
                let chosen = row.family() == self.chosen;
                div()
                    .id(("typeface", at))
                    .debug_selector(move || format!("typeface:{at}"))
                    .role(Role::ListBoxOption)
                    .aria_label(row.label().clone())
                    .aria_selected(chosen)
                    .flex()
                    .items_center()
                    .gap(grown(ITEM_GAP))
                    .w_full()
                    .h(grown(ITEM_HEIGHT))
                    .px(grown(ITEM_PAD))
                    .rounded(grown(ITEM_CORNER))
                    .when(at == lit, |row| row.bg(palette.well))
                    .cursor_pointer()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            // As high as the row: a typeface with long strokes keeps them.
                            .line_height(grown(ITEM_HEIGHT))
                            .truncate()
                            .when_some(row.family(), |name, family| name.font_family(family))
                            .child(row.label().clone()),
                    )
                    .when(chosen, |row| row.child(Icon::new(IconName::Check).small()))
                    .on_hover(move |hovered, _, cx| {
                        if *hovered {
                            over.light(at, cx);
                        }
                    })
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        taken.take(at, window, cx);
                    })
                    .into_any_element()
            })
            .collect()
    }
}

/// A picker of a typeface. Controlled: `on_pick` gets the one taken; the owner keeps it and draws again.
///
/// The typefaces are looked for as it first draws, so they are there when it opens.
#[derive(IntoElement)]
pub struct FontPicker {
    id: ElementId,
    name: SharedString,
    chosen: Option<SharedString>,
    own: Option<SharedString>,
    monospaced: bool,
    width: f32,
    disabled: bool,
    posed_open: bool,
    pick: Option<Picked>,
}

impl FontPicker {
    /// A picker named `name` for a screen reader ("Schrift der Unterhaltung"), nothing chosen yet.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            chosen: None,
            own: None,
            monospaced: false,
            width: PICKER_WIDTH,
            disabled: false,
            posed_open: false,
            pick: None,
        }
    }

    /// The typeface chosen, by its name. One that is not there any more is shown all the same.
    pub fn chosen(mut self, family: Option<SharedString>) -> Self {
        self.chosen = family;
        self
    }

    /// The first row, for no choice of one's own ("Wie die Oberfläche"): it is what stands in the pill where nothing
    /// is chosen, and taking it is told as `None`.
    pub fn own(mut self, label: impl Into<SharedString>) -> Self {
        self.own = Some(label.into());
        self
    }

    /// Only typefaces whose letters are all as wide as each other, for code.
    pub fn monospaced(mut self) -> Self {
        self.monospaced = true;
        self
    }

    /// Its width, px: the list is at least as wide.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Whether the choice cannot be changed: it shows what is chosen, fainter.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the typeface a click or Enter takes, `None` for no choice of one's own ([`Self::own`]).
    pub fn on_pick(
        mut self,
        pick: impl Fn(Option<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }

    /// Whether the list stands open from the first frame on: for a picture of it, where nothing clicks. It is read
    /// when the picker first draws.
    pub fn posed_open(mut self, open: bool) -> Self {
        self.posed_open = open;
        self
    }
}

impl RenderOnce for FontPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let words = crate::lang::words();
        let posed = self.posed_open;
        let kept = window.use_keyed_state((self.id.clone(), "typefaces"), cx, |window, cx| {
            // Posed open, it is open at rest: no way in to be seen.
            let mut turning = Turning::default();
            turning.open = posed;
            Kept {
                turning,
                field: cx.new(|cx| InputState::new(window, cx).placeholder(words.find_typeface)),
                lit: 0,
                lit_for: SharedString::default(),
                to_chosen: true,
                scroll: UniformListScrollHandle::new(),
            }
        });
        let found = families(cx);
        let field = kept.read(cx).field.clone();
        let typed = field.read(cx).value();
        let all = found.as_deref().unwrap_or_default();
        let own = self.own.as_ref();
        let total = rows(own, all, self.monospaced, "").len();
        let fonts = Fonts {
            kept: kept.clone(),
            rows: Rc::new(rows(own, all, self.monospaced, &typed)),
            chosen: self.chosen.clone(),
            pick: self.pick,
        };
        // The list comes to what is chosen as it opens, and to its first for other words.
        kept.update(cx, |kept, _| {
            if kept.lit_for != typed {
                kept.lit_for = typed;
                kept.to_chosen = false;
                kept.lit = 0;
                kept.scroll.scroll_to_item(0, ScrollStrategy::Top);
            } else if kept.to_chosen && found.is_some() {
                kept.to_chosen = false;
                kept.lit = fonts
                    .rows
                    .iter()
                    .position(|row| row.family() == fonts.chosen)
                    .unwrap_or(0);
                kept.scroll.scroll_to_item(kept.lit, ScrollStrategy::Center);
            }
            kept.lit = kept.lit.min(fonts.rows.len().saturating_sub(1));
        });
        let answering = fonts.clone();
        intercept_keys(
            (self.id.clone(), "keys"),
            window,
            cx,
            move |keystroke, window, cx| answering.key(keystroke, window, cx),
        );
        let usable = !self.disabled && fonts.pick.is_some();
        if !usable && !posed && kept.read(cx).turning.open {
            // Locked while it is open, it closes: or it would come back by itself once it can be used again.
            kept.update(cx, |kept, _| kept.turning.turn(false));
        }
        let (shown, moving) = kept.read(cx).turning.shown(cx.reduce_motion());
        if moving {
            window.request_animation_frame();
        }
        let open = usable && kept.read(cx).turning.open;

        let label = match (&self.chosen, own) {
            (Some(family), _) => div().font_family(family.clone()).child(family.clone()),
            (None, Some(own)) => div().child(own.clone()),
            (None, None) => div(),
        };
        let (toggling, opening) = (fonts.clone(), fonts.clone());
        let pill = Pill {
            id: self.id.clone(),
            name: self.name.clone(),
            label,
            width: self.width,
            usable,
            open,
            shown,
        }
        .draw(&palette, window, cx)
        .when(usable, |pill| {
            pill.on_click(move |_, window, cx| {
                cx.stop_propagation();
                let open = toggling.kept.read(cx).turning.open;
                toggling.turn(!open, window, cx);
            })
            // An arrow key opens it, as it does any picker.
            .on_key_down(move |event, window, cx| {
                if matches!(event.keystroke.key.as_str(), "down" | "up")
                    && !event.keystroke.modifiers.modified()
                {
                    cx.stop_propagation();
                    opening.turn(true, window, cx);
                }
            })
        });

        let on_card = palette.on_card();
        let note = match (&found, fonts.rows.is_empty()) {
            (None, _) => Some(words.loading),
            (Some(_), true) => Some(words.no_typeface),
            (Some(_), false) => None,
        };
        let lit = kept.read(cx).lit;
        let said = fonts
            .rows
            .get(lit)
            .filter(|_| open)
            .map(|row| row.label().clone())
            .unwrap_or_default();
        // While the typefaces are looked for, that is said under the row of its own.
        let (note_top, room) = match found {
            None => (fonts.rows.len(), total + 1),
            Some(_) => (0, total.max(1)),
        };
        let drawn = fonts.clone();
        let list = uniform_list(
            (self.id.clone(), "rows"),
            fonts.rows.len(),
            move |range, _, cx| drawn.draw(range, &on_card, cx),
        )
        .track_scroll(&kept.read(cx).scroll)
        .size_full();
        let content = div()
            .w(grown(self.width.max(LIST_LEAST)))
            .flex()
            .flex_col()
            .gap(grown(LIST_GAP))
            // In the interface's words, whatever the page's are: only the names wear their own.
            .font_family(cx.theme().font_family.clone())
            .text_sm()
            .child(SearchField::new(&field, words.find_typeface))
            .child(
                div()
                    .id((self.id.clone(), "list"))
                    .role(Role::ListBox)
                    .aria_label(self.name.clone())
                    .relative()
                    // As high as all of them ask, whatever is typed: the sheet stands still under the search.
                    .h(grown(ITEM_HEIGHT * room.min(ROWS_SEEN) as f32))
                    .child(list)
                    .children(note.map(|note| {
                        div()
                            .debug_selector(|| "typeface-note".into())
                            .absolute()
                            .top(grown(ITEM_HEIGHT * note_top as f32))
                            .left_0()
                            .px(grown(ITEM_PAD))
                            .line_height(grown(ITEM_HEIGHT))
                            .text_color(on_card.quiet)
                            .child(note)
                    })),
            )
            // The focus stays in the field, so the row lit is said.
            .child(
                LiveRegion::new((self.id.clone(), "lit"), said)
                    .absolute()
                    .size_0()
                    .overflow_hidden(),
            );
        let focus = field.focus_handle(cx);
        Popover::new((self.id, "popover"), self.name, pill, content)
            .open(open)
            // What is typed searches at once.
            .focus_into(focus)
            .on_close(move |window, cx| fonts.turn(false, window, cx))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Bounds, Context, Entity, InteractiveElement as _, IntoElement, Modifiers,
        ParentElement as _, Pixels, Render, SharedString, Styled as _, TestAppContext,
        VisualTestContext, Window, WindowOptions, div,
    };

    use super::{FontPicker, Row, rows};
    use crate::font::{Family, families, pose_families, pose_looking};
    use crate::testing::Opened as _;

    const POSED: [(&str, bool); 14] = [
        ("Arial", false),
        ("Avenir", false),
        ("Courier New", true),
        ("Didot", false),
        ("Futura", false),
        ("Georgia", false),
        ("Helvetica", false),
        ("Inter", false),
        ("JetBrains Mono", true),
        ("Menlo", true),
        ("Optima", false),
        ("Palatino", false),
        ("Times New Roman", false),
        ("Verdana", false),
    ];

    /// What it told, in order.
    type Told = Rc<RefCell<Vec<Option<SharedString>>>>;

    struct Page {
        chosen: Option<SharedString>,
        monospaced: bool,
        disabled: bool,
        told: Told,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let page = cx.entity();
            let mut picker = FontPicker::new("font", "Schrift")
                .own("Wie die Oberfläche")
                .chosen(self.chosen.clone())
                .disabled(self.disabled)
                .on_pick(move |family, _, cx| {
                    page.update(cx, |page, cx| {
                        page.told.borrow_mut().push(family.clone());
                        page.chosen = family;
                        cx.notify();
                    });
                });
            if self.monospaced {
                picker = picker.monospaced();
            }
            div().size_full().child(
                div()
                    .w_40()
                    .debug_selector(|| "picker".into())
                    .child(picker),
            )
        }
    }

    struct Stage {
        page: Entity<Page>,
        visual: VisualTestContext,
        told: Told,
    }

    impl Stage {
        fn new(chosen: Option<&'static str>, monospaced: bool, cx: &mut TestAppContext) -> Self {
            let told = Told::default();
            let kept = Rc::clone(&told);
            let handle = cx
                .update(|cx| {
                    gpui_kit::init(cx);
                    crate::theme::install(cx);
                    cx.set_reduce_motion(true);
                    pose_families(&POSED, cx);
                    gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                        cx.new(|_| Page {
                            chosen: chosen.map(Into::into),
                            monospaced,
                            disabled: false,
                            told: kept,
                        })
                    })
                })
                .opened(cx);
            let mut stage = Self {
                page: handle.1,
                visual: VisualTestContext::from_window(handle.0, cx),
                told,
            };
            stage.drawn();
            stage
        }

        fn drawn(&mut self) {
            self.visual.run_until_parked();
            self.visual.update(|window, _| window.refresh());
            self.visual.run_until_parked();
        }

        fn change(&mut self, change: impl FnOnce(&mut Page)) {
            self.visual.update(|_, cx| {
                self.page.update(cx, |page, cx| {
                    change(page);
                    cx.notify();
                });
            });
            self.drawn();
        }

        fn row(&mut self, name: &'static str) -> Option<Bounds<Pixels>> {
            self.visual.debug_bounds(name)
        }

        fn press_pill(&mut self) {
            let pill = self.row("picker").expect("it is drawn");
            self.visual.simulate_click(pill.center(), Modifiers::none());
            self.drawn();
        }

        fn keys(&mut self, keys: &str) {
            self.visual.simulate_keystrokes(keys);
            self.drawn();
        }

        fn types(&mut self, words: &str) {
            self.visual.simulate_input(words);
            self.drawn();
        }

        fn told(&self) -> Vec<Option<SharedString>> {
            self.told.take()
        }
    }

    #[gpui_kit::test]
    fn a_typeface_is_found_by_typing_and_taken_with_enter(cx: &mut TestAppContext) {
        let mut stage = Stage::new(None, false, cx);
        assert_eq!(stage.row("typeface:0"), None, "closed");
        stage.press_pill();
        assert!(stage.row("typeface:0").is_some());
        // "Menlo" begins with it, "Times New Roman" holds it: the first is lit.
        stage.types("me");
        assert!(stage.row("typeface:1").is_some(), "Times holds it");
        assert_eq!(stage.row("typeface:2"), None);
        stage.keys("enter");
        assert_eq!(stage.told(), [Some("Menlo".into())]);
        assert_eq!(stage.row("typeface:0"), None, "taken, it closes");
        // Opened again nothing is typed any more.
        stage.press_pill();
        assert!(stage.row("typeface:8").is_some());
        stage.keys("escape");
        assert_eq!(stage.row("typeface:8"), None);
        assert_eq!(stage.told(), []);
    }

    #[gpui_kit::test]
    fn it_opens_at_what_is_chosen_and_a_click_or_the_arrows_choose_another(
        cx: &mut TestAppContext,
    ) {
        let mut stage = Stage::new(Some("Verdana"), false, cx);
        stage.press_pill();
        assert_eq!(stage.row("typeface:0"), None, "far above");
        assert!(stage.row("typeface:14").is_some(), "the chosen is in sight");
        // Round to the first, which stands for no choice of one's own.
        stage.keys("down enter");
        assert_eq!(stage.told(), [None]);

        stage.press_pill();
        stage.keys("pagedown up");
        let optima = stage.row("typeface:8").expect("the list went along");
        stage
            .visual
            .simulate_click(optima.center(), Modifiers::none());
        assert_eq!(stage.told(), [Some("Inter".into())]);
        stage.drawn();
        assert_eq!(stage.row("typeface:0"), None);
    }

    #[gpui_kit::test]
    fn a_second_press_on_its_pill_closes_it(cx: &mut TestAppContext) {
        let mut stage = Stage::new(None, true, cx);
        stage.press_pill();
        assert!(stage.row("typeface:3").is_some());
        assert_eq!(
            stage.row("typeface:4"),
            None,
            "three monospaced ones and its own"
        );
        stage.press_pill();
        assert_eq!(stage.row("typeface:0"), None);
        assert_eq!(stage.told(), []);
    }

    #[gpui_kit::test]
    fn locked_while_it_is_open_it_does_not_come_back_by_itself(cx: &mut TestAppContext) {
        let mut stage = Stage::new(None, false, cx);
        stage.press_pill();
        assert!(stage.row("typeface:0").is_some());
        stage.change(|page| page.disabled = true);
        assert_eq!(stage.row("typeface:0"), None);
        stage.change(|page| page.disabled = false);
        assert_eq!(stage.row("typeface:0"), None);
    }

    #[gpui_kit::test]
    fn opened_before_the_typefaces_are_found_it_says_so_and_comes_to_the_chosen_then(
        cx: &mut TestAppContext,
    ) {
        let mut stage = Stage::new(Some("Verdana"), false, cx);
        stage.visual.update(|_, cx| pose_looking(cx));
        stage.press_pill();
        let own = stage.row("typeface:0").expect("its own is there already");
        let note = stage.row("typeface-note").expect("still looked for");
        assert!(note.top() >= own.bottom(), "under it, not over it");
        stage.visual.update(|_, cx| pose_families(&POSED, cx));
        stage.drawn();
        assert_eq!(stage.row("typeface-note"), None);
        assert!(stage.row("typeface:14").is_some(), "the chosen is in sight");
    }

    #[test]
    fn those_beginning_with_the_words_come_before_those_holding_them() {
        let families: Vec<Family> = {
            let cx = TestAppContext::single();
            cx.update(|cx| {
                pose_families(&POSED, cx);
                families(cx).expect("posed").to_vec()
            })
        };
        let labels = |typed: &str, monospaced: bool| -> Vec<String> {
            rows(
                Some(&"Wie die Oberfläche".into()),
                &families,
                monospaced,
                typed,
            )
            .iter()
            .map(|row| row.label().to_string())
            .collect()
        };
        assert_eq!(
            labels(" IN", false),
            ["Inter", "JetBrains Mono", "Palatino"]
        );
        assert_eq!(labels("a", false)[..3], ["Arial", "Avenir", "Futura"]);
        assert_eq!(labels("wie", false), ["Wie die Oberfläche"]);
        assert_eq!(
            labels("", true),
            [
                "Wie die Oberfläche",
                "Courier New",
                "JetBrains Mono",
                "Menlo"
            ]
        );
        assert_eq!(rows(None, &families, true, "x"), Vec::<Row>::new());
    }

    /// A test's text system has no typefaces: nothing is found, and the windows are drawn anew all the same.
    #[gpui_kit::test]
    fn the_typefaces_are_looked_for_beside_the_app(cx: &mut TestAppContext) {
        cx.update(|cx| {
            assert_eq!(families(cx), None, "looked for");
            assert_eq!(families(cx), None, "not twice");
        });
        cx.run_until_parked();
        cx.update(|cx| assert!(families(cx).is_some()));
    }
}
