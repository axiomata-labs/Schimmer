//! The finder: a file — or a symbol, a line — found by typing, as on ⌘P. It stands and is worked as the command
//! palette ([`super::CommandPalette`]) does — in the upper middle of the window over a dimmed page, ↓ ↑ light a row,
//! Enter opens it, Escape or a press on the dimmed page closes it, and the focus comes back where it was —, but the
//! app finds: what is typed goes to it ([`Finder::on_query`]), and it gives the rows found, in its order, each with the
//! letters that matched lit. While it still reads it says so, and a list it cut short says that too.
//!
//! Its keys are taken before the field's own ([`super::intercept`]): Enter opens the row, and reaches no form.

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::InputState;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::back::Back;
use super::command::{Framing, focus_turned, framed};
use super::grown;
use super::intercept::intercept_keys;
use super::marker::{Spots, Way};
use super::overlay::{ITEM_CORNER, ITEM_GAP, ITEM_HEIGHT, ITEM_PAD, roomed};
use crate::motion::Turning;
use crate::shell::Palette;

/// The room round a note under the rows — still reading, cut short, nothing found —, px.
const NOTE_PAD: f32 = 12.;

type Run = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type Closed = Rc<dyn Fn(&mut Window, &mut App)>;
type Asked = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// A row the finder shows: what was found.
#[derive(Clone, Debug, Default)]
pub struct Found {
    label: SharedString,
    matched: Vec<usize>,
    place: Option<SharedString>,
    icon: Option<IconName>,
}

impl Found {
    /// A row that says `label` ("main.rs").
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }

    /// The letters of its label that matched what was typed, lit: their places among its characters (`char`s, not
    /// bytes, not UTF-16), as a fuzzy matcher gives them. Places past its end are passed by.
    pub fn matched(mut self, places: impl IntoIterator<Item = usize>) -> Self {
        self.matched = places.into_iter().collect();
        self
    }

    /// Where it is, quietly beside its label: its folder, its root ("crates/schimmer/src").
    pub fn place(mut self, place: impl Into<SharedString>) -> Self {
        self.place = Some(place.into());
        self
    }

    /// A sign before its label.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// The byte ranges of `text` that hold the characters at `places`, those side by side joined.
pub(crate) fn lit_ranges(text: &str, places: &[usize]) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (place, (start, character)) in text.char_indices().enumerate() {
        if !places.contains(&place) {
            continue;
        }
        let end = start + character.len_utf8();
        match ranges.last_mut() {
            Some(last) if last.end == start => last.end = end,
            _ => ranges.push(start..end),
        }
    }
    ranges
}

/// What a finder keeps from frame to frame.
#[derive(Default)]
struct FinderState {
    turning: Turning,
    /// The row under the light, and the words it was lit for: when they change, it goes to the first.
    lit: usize,
    lit_for: Option<SharedString>,
    /// The row the keys or the pointer moved the light to: as rows come it stays on it, wherever it goes.
    kept: Option<Named>,
    /// The words last told the app: told again when they change.
    asked: Option<SharedString>,
    /// Where the focus was before it opened: it goes back there.
    before: Back,
    scroll: ScrollHandle,
}

/// What names a row: its label and its place.
type Named = (SharedString, Option<SharedString>);

/// Where the light stands among `rows` as they come: on the row it was moved to, where that is still shown; else
/// where it stood, held inside them.
fn kept_light(rows: &[Named], kept: Option<&Named>, lit: usize) -> usize {
    kept.and_then(|kept| rows.iter().position(|row| row == kept))
        .unwrap_or(lit)
        .min(rows.len().saturating_sub(1))
}

/// The row the light goes to from `lit` among `count`, round.
fn walked(count: usize, lit: usize, forward: bool) -> Option<usize> {
    (count > 0).then(|| {
        if forward {
            (lit + 1) % count
        } else {
            (lit + count - 1) % count
        }
    })
}

/// Everything a finder needs to answer a key or a click, read as it stands at that moment.
#[derive(Clone)]
struct Finders {
    state: Entity<FinderState>,
    field: Entity<InputState>,
    rows: Rc<Vec<Named>>,
    run: Option<Run>,
    close: Option<Closed>,
}

impl Finders {
    fn light(&self, at: usize, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.lit = at;
            state.kept = self.rows.get(at).cloned();
            // The marker is the list's first child.
            state.scroll.scroll_to_item(at + 1);
            cx.notify();
        });
    }

    fn close(&self, window: &mut Window, cx: &mut App) {
        if let Some(close) = &self.close {
            close(window, cx);
        }
    }

    /// Opens the row `at`: the finder asks to close first.
    fn run(&self, at: usize, window: &mut Window, cx: &mut App) {
        // A finder on its way out opens nothing more: a second click while it fades is not a second row.
        if at >= self.rows.len() || !self.state.read(cx).turning.open {
            return;
        }
        self.close(window, cx);
        if let Some(run) = &self.run {
            run(at, window, cx);
        }
    }

    /// Answers `keystroke` while the finder is open: whether it was the finder's.
    fn key(&self, keystroke: &Keystroke, window: &mut Window, cx: &mut App) -> bool {
        if !self.state.read(cx).turning.open || !self.field.focus_handle(cx).is_focused(window) {
            return false;
        }
        // The Tab key stays in it, and Escape closes it whatever is held: the page behind is out of reach.
        match keystroke.key.as_str() {
            "tab" => return true,
            "escape" => {
                self.close(window, cx);
                return true;
            }
            _ if keystroke.modifiers.modified() => return false,
            _ => {}
        }
        let lit = self
            .state
            .read(cx)
            .lit
            .min(self.rows.len().saturating_sub(1));
        match keystroke.key.as_str() {
            "down" | "up" => {
                if let Some(at) = walked(self.rows.len(), lit, keystroke.key == "down") {
                    self.light(at, cx);
                }
            }
            "enter" => self.run(lit, window, cx),
            _ => return false,
        }
        true
    }
}

/// A finder: rows the app found for what was typed.
#[derive(IntoElement)]
pub struct Finder {
    id: ElementId,
    field: Entity<InputState>,
    name: SharedString,
    found: Vec<Found>,
    empty: SharedString,
    open: bool,
    starting: SharedString,
    reading: Option<SharedString>,
    cut: Option<SharedString>,
    foot: Option<SharedString>,
    asked: Option<Asked>,
    run: Option<Run>,
    close: Option<Closed>,
}

impl Finder {
    /// A finder showing `found`, typed into `field`, named `name` for a screen reader ("Datei öffnen"); `empty`
    /// stands in it when nothing was found ("Keine Datei passt").
    pub fn new(
        id: impl Into<ElementId>,
        field: &Entity<InputState>,
        name: impl Into<SharedString>,
        found: impl IntoIterator<Item = Found>,
        empty: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            field: field.clone(),
            name: name.into(),
            found: found.into_iter().collect(),
            empty: empty.into(),
            open: false,
            starting: SharedString::default(),
            reading: None,
            cut: None,
            foot: None,
            asked: None,
            run: None,
            close: None,
        }
    }

    /// Whether it is open. Each time it opens its field holds what [`Self::starting`] gives, empty without.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// What its field holds as it opens — "@" for a file's symbols, ":" for a line —; empty without.
    pub fn starting(mut self, typed: impl Into<SharedString>) -> Self {
        self.starting = typed.into();
        self
    }

    /// Whether the app still reads: a quiet line under the rows says so — `label`, or the library's "loading …"
    /// ([`crate::lang::words`]) where it is `None`.
    pub fn reading(mut self, reading: bool, label: Option<SharedString>) -> Self {
        self.reading =
            reading.then(|| label.unwrap_or_else(|| crate::lang::words().loading.into()));
        self
    }

    /// A quiet line under the rows: the app cut the list short ("Nur die ersten 500").
    pub fn cut(mut self, note: impl Into<SharedString>) -> Self {
        self.cut = Some(note.into());
        self
    }

    /// A quiet line that stays under the list while it scrolls and while something is typed: the keys the app answers
    /// besides ("Name (⌃S) · nur kostenlose (⌃F)"). What the app says of the rows themselves is [`Self::cut`]'s.
    pub fn foot(mut self, foot: impl Into<SharedString>) -> Self {
        self.foot = Some(foot.into());
        self
    }

    /// Called with the words in its field whenever they change, and as it opens: the app finds and draws again with
    /// the rows. Called after the frame, so the app may draw again from there.
    pub fn on_query(mut self, asked: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.asked = Some(Rc::new(asked));
        self
    }

    /// Called with the place among the rows of the one a click or Enter opens, after it asked to close.
    pub fn on_run(mut self, run: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.run = Some(Rc::new(run));
        self
    }

    /// Called when it asks to close: Escape, a press on the dimmed page, a row opened.
    pub fn on_close(mut self, close: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.close = Some(Rc::new(close));
        self
    }
}

impl RenderOnce for Finder {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let state = window.use_keyed_state((self.id.clone(), "finder"), cx, |_, _| {
            FinderState::default()
        });
        let open = self.open;
        // Opening, the field still holds what was typed last time until the words it starts with are put in, once
        // this frame is drawn: this frame goes by those.
        let mut typed = self.field.read(cx).value();
        if state.read(cx).turning.open != open {
            let before = state.update(cx, |state, _| {
                state.turning.turn(open);
                if open {
                    state.lit_for = None;
                    state.kept = None;
                    state.lit = 0;
                    state.asked = None;
                }
                state.before.clone()
            });
            if open {
                typed = self.starting.clone();
            }
            focus_turned(
                &self.field,
                open,
                self.starting.clone(),
                &before,
                window,
                cx,
            );
        }
        // The words typed go to the app once each: after this frame, so it may draw again from there.
        if open && state.read(cx).asked.as_ref() != Some(&typed) {
            state.update(cx, |state, _| state.asked = Some(typed.clone()));
            if let Some(asked) = self.asked.clone() {
                let typed = typed.clone();
                window.defer(cx, move |window, cx| asked(&typed, window, cx));
            }
        }
        let (shown, moving) = state.read(cx).turning.shown(cx.reduce_motion());
        if moving {
            window.request_animation_frame();
        }
        // New words: the light goes to the first row, and the list shows it. More rows for the same words: it stays
        // on the row it was moved to.
        let rows: Rc<Vec<Named>> = Rc::new(
            self.found
                .iter()
                .map(|found| (found.label.clone(), found.place.clone()))
                .collect(),
        );
        state.update(cx, |state, _| {
            if state.lit_for.as_ref() != Some(&typed) {
                state.lit = 0;
                state.kept = None;
                state.lit_for = Some(typed);
                // The marker is the list's first child.
                state.scroll.scroll_to_item(1);
            } else {
                state.lit = kept_light(&rows, state.kept.as_ref(), state.lit);
            }
        });
        let finders = Finders {
            state: state.clone(),
            field: self.field.clone(),
            rows,
            run: self.run,
            close: self.close,
        };
        let answering = finders.clone();
        intercept_keys(
            (self.id.clone(), "keys"),
            window,
            cx,
            move |keystroke, window, cx| answering.key(keystroke, window, cx),
        );
        let shows = open || shown > 0.;
        let room = crate::shell::room(window);
        let spots = Spots::keyed((self.id.clone(), "spots"), window, cx);
        // In the page's flow it takes no room.
        div().absolute().size_0().children(shows.then(|| {
            let on_card = palette.on_card();
            let lit = state.read(cx).lit.min(self.found.len().saturating_sub(1));
            let scroll = state.read(cx).scroll.clone();
            let marker = spots.marker(lit, Way::Down, on_card.well, grown(ITEM_CORNER));
            let mut list: Vec<AnyElement> = Vec::new();
            for (at, found) in self.found.iter().enumerate() {
                let (over, taken) = (finders.clone(), finders.clone());
                let lit_letters =
                    lit_ranges(&found.label, &found.matched)
                        .into_iter()
                        .map(|range| {
                            let style = HighlightStyle {
                                color: Some(on_card.ink),
                                font_weight: Some(FontWeight::SEMIBOLD),
                                ..HighlightStyle::default()
                            };
                            (range, style)
                        });
                let spoken = match &found.place {
                    Some(place) => SharedString::from(format!("{}, {place}", found.label)),
                    None => found.label.clone(),
                };
                list.push(
                    div()
                        .id(("found", at))
                        .debug_selector(move || format!("found:{at}"))
                        .role(Role::ListBoxOption)
                        .aria_label(spoken)
                        .aria_selected(at == lit)
                        .relative()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(grown(ITEM_GAP))
                        .h(grown(ITEM_HEIGHT))
                        .px(grown(ITEM_PAD))
                        .rounded(grown(ITEM_CORNER))
                        .text_sm()
                        .cursor_pointer()
                        .child(spots.note(at))
                        .children(
                            found
                                .icon
                                .map(|icon| Icon::new(icon).small().text_color(on_card.quiet)),
                        )
                        .child(div().flex_none().max_w_2_3().truncate().child(
                            StyledText::new(found.label.clone()).with_highlights(lit_letters),
                        ))
                        .children(found.place.clone().map(|place| {
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(on_card.quiet)
                                .child(place)
                        }))
                        .on_hover(move |hovered, _, cx| {
                            if *hovered {
                                over.light(at, cx);
                            }
                        })
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            taken.run(at, window, cx);
                        })
                        .into_any_element(),
                );
            }
            let note = |name: &'static str, words: SharedString, status: bool| {
                div()
                    .id(name)
                    .p(grown(NOTE_PAD))
                    .text_sm()
                    .text_color(on_card.quiet)
                    .when(status, |note| {
                        note.role(Role::Status).aria_label(words.clone())
                    })
                    .child(words)
            };
            let nothing = self.found.is_empty();
            // Nothing found is said only once the app is done reading.
            if nothing && self.reading.is_none() {
                list.push(note("empty", self.empty, false).into_any_element());
            }
            list.extend(
                self.reading
                    .map(|reading| note("reading", reading, true).italic().into_any_element()),
            );
            list.extend(
                self.cut
                    .map(|cut| note("cut", cut, true).into_any_element()),
            );
            let body = div()
                .when(!nothing, |body| body.child(marker))
                .children(roomed(list));
            let framing = Framing {
                id: self.id.clone(),
                name: self.name,
                field: &self.field,
                scroll: &scroll,
                room,
                shown,
                open,
                foot: self.foot,
            };
            let on_scrim = finders.clone();
            framed(framing, &palette, body, move |window, cx| {
                on_scrim.close(window, cx)
            })
        }))
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::input::InputState;
    use gpui_kit::{
        AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
        TestAppContext, VisualTestContext, Window, WindowOptions, div,
    };

    use super::{Finder, Found, Named, kept_light, lit_ranges, walked};
    use crate::motion::COMES;
    use crate::testing::Opened as _;

    /// An open finder with more rows than it shows at once, whatever is typed.
    struct Long(Entity<InputState>);

    impl Render for Long {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let found = (0..60).map(|row| Found::new(format!("Row {row}")));
            div().size_full().child(
                Finder::new("finder", &self.0, "Open", found, "Nothing")
                    .foot("Name (⌃S)")
                    .open(true),
            )
        }
    }

    #[gpui_kit::test]
    fn new_words_bring_the_list_back_to_its_top_with_its_room(cx: &mut TestAppContext) {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                    let field = cx.new(|cx| InputState::new(window, cx));
                    cx.new(|_| Long(field))
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        // It rises as it comes, by the clock on the wall: measured once it is there.
        std::thread::sleep(COMES);
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
        let first = visual.debug_bounds("found:0").expect("it is drawn");
        let foot = visual.debug_bounds("palette-foot").expect("it is drawn");
        for _ in 0..30 {
            visual.simulate_keystrokes("down");
        }
        let lit = visual.debug_bounds("found:30").expect("it is drawn");
        assert!(lit.bottom() <= foot.top(), "the foot lies over no row");
        assert_ne!(visual.debug_bounds("found:0"), Some(first), "scrolled down");
        visual.simulate_input("m");
        assert_eq!(visual.debug_bounds("found:0"), Some(first));
        assert_eq!(visual.debug_bounds("palette-foot"), Some(foot), "it stays");
    }

    #[test]
    fn the_letters_matched_are_lit_by_characters_side_by_side_joined() {
        assert_eq!(lit_ranges("main.rs", &[0, 1, 5]), vec![0..2, 5..6]);
        // "ä" is two bytes: places count characters.
        assert_eq!(lit_ranges("Präsenz.md", &[2, 3]), vec![2..5]);
        assert_eq!(
            lit_ranges("a", &[4]),
            Vec::<std::ops::Range<usize>>::new(),
            "past its end: passed by"
        );
    }

    #[test]
    fn the_light_stays_on_its_row_as_more_rows_come() {
        let named = |label: &'static str| -> Named { (label.into(), None) };
        let rows = vec![named("a"), named("b"), named("c")];
        let kept = named("b");
        assert_eq!(kept_light(&rows, Some(&kept), 1), 1);
        // Rows came before it: the light goes with it.
        let more = vec![named("0"), named("a"), named("b"), named("c")];
        assert_eq!(kept_light(&more, Some(&kept), 1), 2);
        // Gone: where it stood, held inside the rows.
        assert_eq!(kept_light(&[named("a")], Some(&kept), 2), 0);
        assert_eq!(kept_light(&rows, None, 2), 2);
    }

    #[test]
    fn the_light_goes_round() {
        assert_eq!(walked(3, 2, true), Some(0));
        assert_eq!(walked(3, 0, false), Some(2));
        assert_eq!(walked(0, 0, true), None);
    }
}
