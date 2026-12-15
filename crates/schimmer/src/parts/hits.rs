//! The hits of a search across files, as a search pane shows them: a group for each file — its name, its folder
//! quietly, how many hits, folded open or shut — and under it a row for each hit, its line's number and the words
//! round it with the hit lit. Groups come as the search finds them: the list grows under what is lit and open, which
//! stay where they are, since each group has a key. Only the rows in sight are drawn.
//!
//! One stop for the Tab key; ↑ ↓ Page Up Page Down Home End go from row to row, → opens a group or goes to its first
//! hit, ← goes from a hit to its group or shuts it, Enter or Space opens the hit — or the file — lit.

use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::structure::{list_step, mark};
use super::{focus_of, grown};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// A row's height, px: a group's and a hit's alike, so only the rows in sight are drawn.
const ROW_HEIGHT: f32 = 26.;
const ROW_CORNER: f32 = 8.;
const ROW_PAD: f32 = 8.;
const ROW_GAP: f32 = 6.;
/// How far a hit stands in under its group, px.
const HIT_INDENT: f32 = 22.;
/// The room for a line's number, px: five figures.
const LINE_WIDTH: f32 = 40.;
/// The room round the count of a group's hits, px.
const COUNT_PAD: f32 = 6.;
/// How strongly the hit is washed in the ink, under its words.
const HIT_WASH: f32 = 0.14;
/// The room round the lines over and under the rows, px.
const NOTE_PAD: f32 = 8.;
/// The chevron of an open group, turned a quarter.
const QUARTER_TURN: f32 = std::f32::consts::FRAC_PI_2;

type Picked = Rc<dyn Fn(usize, Option<usize>, &mut Window, &mut App)>;

/// A hit: a line that holds what was searched for.
#[derive(Clone, Debug)]
pub struct Hit {
    line: u32,
    text: SharedString,
    lit: Range<usize>,
}

impl Hit {
    /// The hit on line `line` (counted from 1), `text` the words round it, and `lit` where the hit stands in them —
    /// in UTF-16 code units from `text`'s start, as a language server or a search service counts.
    pub fn new(line: u32, text: impl Into<SharedString>, lit: Range<usize>) -> Self {
        Self {
            line,
            text: text.into(),
            lit,
        }
    }
}

/// A group of hits: one file's.
#[derive(Clone, Debug)]
pub struct HitGroup {
    key: SharedString,
    name: SharedString,
    place: Option<SharedString>,
    hits: Vec<Hit>,
    count: Option<usize>,
    icon: Option<IconName>,
}

impl HitGroup {
    /// The group named `name` ("main.rs"), known by `key` among the others — unique, a file's root and way
    /// ("1:src/main.rs"): it stays open or shut, and lit, by its key as groups come.
    pub fn new(key: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            name: name.into(),
            place: None,
            hits: Vec::new(),
            count: None,
            icon: None,
        }
    }

    /// Where it is, quietly beside its name: its folder ("crates/schimmer/src").
    pub fn place(mut self, place: impl Into<SharedString>) -> Self {
        self.place = Some(place.into());
        self
    }

    /// Its hits.
    pub fn hits(mut self, hits: impl IntoIterator<Item = Hit>) -> Self {
        self.hits = hits.into_iter().collect();
        self
    }

    /// How many hits it has, where more were found than it holds; without, as many as it holds.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    /// A sign before its name: the file's kind.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }
}

/// A row of the hits: a group's head, or a hit in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Row {
    Group(usize),
    Hit(usize, usize),
}

impl Row {
    fn group(self) -> usize {
        match self {
            Row::Group(group) | Row::Hit(group, _) => group,
        }
    }

    fn hit(self) -> Option<usize> {
        match self {
            Row::Group(_) => None,
            Row::Hit(_, hit) => Some(hit),
        }
    }
}

/// The rows shown: each group's head, and its hits where it is not shut.
pub(crate) fn shown_rows(groups: &[HitGroup], shut: &HashSet<SharedString>) -> Vec<Row> {
    groups
        .iter()
        .enumerate()
        .flat_map(|(at, group)| {
            let hits = if shut.contains(&group.key) {
                0
            } else {
                group.hits.len()
            };
            std::iter::once(Row::Group(at)).chain((0..hits).map(move |hit| Row::Hit(at, hit)))
        })
        .collect()
}

/// A row as it is kept from frame to frame: its group by key, and its hit.
type KeptRow = (SharedString, Option<usize>);

/// The place among `rows` of the row kept as `kept`: a hit that is gone or shut away goes to its group's head.
fn row_at(groups: &[HitGroup], rows: &[Row], kept: &KeptRow) -> Option<usize> {
    let (key, hit) = kept;
    let group = groups.iter().position(|group| group.key == *key)?;
    hit.and_then(|hit| rows.iter().position(|row| *row == Row::Hit(group, hit)))
        .or_else(|| rows.iter().position(|row| *row == Row::Group(group)))
}

/// The byte range of `text` that `units` (UTF-16 code units) stand for, held inside it and on its characters' bounds.
pub(crate) fn utf16_bytes(text: &str, units: &Range<usize>) -> Range<usize> {
    let (mut counted, mut start, mut end) = (0, text.len(), text.len());
    for (byte, character) in text.char_indices() {
        if counted >= units.start && start == text.len() {
            start = byte;
        }
        if counted >= units.end {
            end = byte;
            break;
        }
        counted += character.len_utf16();
    }
    start.min(end)..end
}

/// What the hits keep from frame to frame.
#[derive(Default)]
struct HitsState {
    shut: HashSet<SharedString>,
    ring: Option<KeptRow>,
    /// The row opened last: it looks chosen.
    picked: Option<KeptRow>,
}

/// What the keys ask of the hits.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HitsAsked {
    /// The ring to this place among the rows.
    Ring(usize),
    /// This group opened or shut.
    Fold(usize, bool),
    /// The row under the ring opened.
    Pick,
}

/// What `key` asks with the ring at `ring` among `rows`.
pub(crate) fn hits_asked(
    rows: &[Row],
    ring: Option<usize>,
    open: impl Fn(usize) -> bool,
    key: &str,
) -> Option<HitsAsked> {
    if let Some(to) = list_step(ring, rows.len(), key) {
        return Some(HitsAsked::Ring(to));
    }
    let at = ring?;
    let row = *rows.get(at)?;
    match (key, row) {
        ("right", Row::Group(group)) if !open(group) => Some(HitsAsked::Fold(group, true)),
        ("right", Row::Group(group)) => {
            matches!(rows.get(at + 1), Some(Row::Hit(of, _)) if *of == group)
                .then_some(HitsAsked::Ring(at + 1))
        }
        ("left", Row::Group(group)) if open(group) => Some(HitsAsked::Fold(group, false)),
        ("left", Row::Hit(group, _)) => rows
            .iter()
            .position(|row| *row == Row::Group(group))
            .map(HitsAsked::Ring),
        ("enter" | "space", _) => Some(HitsAsked::Pick),
        _ => None,
    }
}

/// The hits of a search across files.
#[derive(IntoElement)]
pub struct SearchHits {
    id: ElementId,
    name: SharedString,
    groups: Vec<HitGroup>,
    summary: Option<SharedString>,
    cut: Option<SharedString>,
    height: Option<f32>,
    pick: Option<Picked>,
}

impl SearchHits {
    /// The hits in `groups`, named `name` for a screen reader ("Treffer").
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        groups: impl IntoIterator<Item = HitGroup>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            groups: groups.into_iter().collect(),
            summary: None,
            cut: None,
            height: None,
            pick: None,
        }
    }

    /// A quiet line over the rows: how many were found ("12 Treffer in 3 Dateien").
    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// A quiet line under the rows: the search was cut short ("Nur die ersten 2000 Treffer").
    pub fn cut(mut self, note: impl Into<SharedString>) -> Self {
        self.cut = Some(note.into());
        self
    }

    /// The rows' height, px: what does not fit scrolls. Without, they fill the height they are given — which must
    /// then be given, as a slab's is.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height);
        self
    }

    /// Called with the group and the hit a click, Enter or Space opens — no hit for a group's head: the file. The
    /// group is its place among the groups last given; where they may have changed since, look it up by that place
    /// before using it.
    pub fn on_pick(
        mut self,
        pick: impl Fn(usize, Option<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

/// Everything a row of the hits needs to be drawn and to answer.
struct Drawn {
    groups: Rc<Vec<HitGroup>>,
    rows: Rc<Vec<Row>>,
    state: Entity<HitsState>,
    palette: Palette,
    focus: FocusHandle,
    focused: bool,
    ring: Option<usize>,
    picked: Option<usize>,
    pick: Option<Picked>,
    shut: HashSet<SharedString>,
}

impl Drawn {
    fn row(&self, at: usize, window: &mut Window, cx: &mut App) -> AnyElement {
        let row = self.rows[at];
        let group = &self.groups[row.group()];
        let palette = &self.palette;
        let here = self.picked == Some(at);
        let kept: KeptRow = (group.key.clone(), row.hit());
        let (state, focus, pick) = (self.state.clone(), self.focus.clone(), self.pick.clone());
        let base = div()
            .id(("hit-row", at))
            .role(Role::TreeItem)
            .relative()
            .w_full()
            .flex()
            .items_center()
            .gap(grown(ROW_GAP))
            .h(grown(ROW_HEIGHT))
            .pr(grown(ROW_PAD))
            .rounded(grown(ROW_CORNER))
            .text_sm()
            .text_color(palette.ink)
            .aria_selected(here)
            .when(here, |row| row.bg(palette.well).child(mark(palette)))
            .when(!here, |row| row.hover(|style| style.bg(palette.well)))
            .cursor_pointer()
            .keyed_ring(self.focused && self.ring == Some(at), window, cx)
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                window.focus(&focus, cx);
                state.update(cx, |state, cx| {
                    state.ring = Some(kept.clone());
                    if pick.is_some() {
                        state.picked = Some(kept.clone());
                    }
                    cx.notify();
                });
                if let Some(pick) = &pick {
                    pick(row.group(), row.hit(), window, cx);
                }
            });
        match row {
            Row::Group(index) => self.head(base, index, group),
            Row::Hit(_, hit) => self.hit(base, &group.hits[hit]),
        }
    }

    fn head(&self, row: Stateful<Div>, index: usize, group: &HitGroup) -> AnyElement {
        let palette = &self.palette;
        let open = !self.state_shut(group);
        let count = group.count.unwrap_or(group.hits.len());
        let spoken = match &group.place {
            Some(place) => format!("{}, {place}, {count}", group.name),
            None => format!("{}, {count}", group.name),
        };
        let (state, key, focus) = (self.state.clone(), group.key.clone(), self.focus.clone());
        row.aria_label(SharedString::from(spoken))
            .aria_level(1)
            .when(!group.hits.is_empty(), |row| row.aria_expanded(open))
            .pl(grown(ROW_PAD))
            .child(
                div()
                    .id(("hit-fold", index))
                    .flex_none()
                    .flex()
                    .items_center()
                    .child(
                        Icon::new(IconName::ChevronRight)
                            .small()
                            .text_color(palette.quiet)
                            .rotate(radians(if open { QUARTER_TURN } else { 0. })),
                    )
                    // The chevron opens and shuts; the row's words open the file. The keys go on from its row.
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        window.focus(&focus, cx);
                        state.update(cx, |state, cx| {
                            state.ring = Some((key.clone(), None));
                            if !state.shut.remove(&key) {
                                state.shut.insert(key.clone());
                            }
                            cx.notify();
                        });
                    }),
            )
            .children(
                group
                    .icon
                    .map(|icon| Icon::new(icon).small().text_color(palette.quiet)),
            )
            .child(
                div()
                    .flex_none()
                    .max_w_2_3()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(group.name.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(palette.quiet)
                    .children(group.place.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .px(grown(COUNT_PAD))
                    .rounded_full()
                    .bg(palette.well)
                    .text_xs()
                    .text_color(palette.quiet)
                    .child(count.to_string()),
            )
            .into_any_element()
    }

    fn hit(&self, row: Stateful<Div>, hit: &Hit) -> AnyElement {
        let palette = &self.palette;
        let lit = utf16_bytes(&hit.text, &hit.lit);
        let style = HighlightStyle {
            background_color: Some(palette.ink.opacity(HIT_WASH)),
            font_weight: Some(FontWeight::SEMIBOLD),
            ..HighlightStyle::default()
        };
        let lit = (!lit.is_empty()).then_some((lit, style));
        row.aria_label(SharedString::from(format!("{}: {}", hit.line, hit.text)))
            .aria_level(2)
            .pl(grown(HIT_INDENT))
            .child(
                div()
                    .flex_none()
                    .w(grown(LINE_WIDTH))
                    .flex()
                    .justify_end()
                    .text_xs()
                    .text_color(palette.quiet)
                    .child(hit.line.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(StyledText::new(hit.text.clone()).with_highlights(lit)),
            )
            .into_any_element()
    }

    fn state_shut(&self, group: &HitGroup) -> bool {
        self.shut.contains(&group.key)
    }
}

impl RenderOnce for SearchHits {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let scroll = window
            .use_keyed_state((self.id.clone(), "scroll"), cx, |_, _| {
                UniformListScrollHandle::new()
            })
            .read(cx)
            .clone();
        let state =
            window.use_keyed_state((self.id.clone(), "hits"), cx, |_, _| HitsState::default());
        let focus = focus_of(&self.id, window, cx);
        let focused = focus.is_focused(window);
        let groups = Rc::new(self.groups);
        let shut = state.read(cx).shut.clone();
        let rows = Rc::new(shown_rows(&groups, &shut));
        let ring = state
            .read(cx)
            .ring
            .as_ref()
            .and_then(|kept| row_at(&groups, &rows, kept));
        let picked = state
            .read(cx)
            .picked
            .as_ref()
            .and_then(|kept| row_at(&groups, &rows, kept));
        let drawn = Rc::new(Drawn {
            groups: Rc::clone(&groups),
            rows: Rc::clone(&rows),
            state: state.clone(),
            palette,
            focus: focus.clone(),
            focused,
            ring,
            picked,
            pick: self.pick.clone(),
            shut,
        });
        let count = rows.len();
        let list = uniform_list(
            (self.id.clone(), "rows"),
            count,
            move |range, window, cx| range.map(|at| drawn.row(at, window, cx)).collect(),
        )
        .track_scroll(&scroll)
        .w_full()
        .map(|list| match self.height {
            Some(height) => list.h(grown(height)),
            None => list.flex_1().min_h_0(),
        });
        let (keyed, pick) = (scroll.clone(), self.pick);
        let note = |name: &'static str, words: SharedString| {
            div()
                .id(name)
                .flex_none()
                .px(grown(ROW_PAD))
                .py(grown(NOTE_PAD))
                .text_xs()
                .text_color(palette.quiet)
                .role(Role::Status)
                .aria_label(words.clone())
                .child(words)
        };
        div()
            .id(self.id)
            .role(Role::Tree)
            .aria_label(self.name)
            .w_full()
            .when(self.height.is_none(), |hits| hits.h_full())
            .flex()
            .flex_col()
            .children(self.summary.map(|summary| note("summary", summary)))
            // One stop for the Tab key.
            .track_focus(&focus.clone().tab_stop(true))
            .on_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                // Read as it stands now: a key held down asks again before the hits are drawn again.
                let (rows, ring) = {
                    let state = state.read(cx);
                    let rows = shown_rows(&groups, &state.shut);
                    let ring = state
                        .ring
                        .as_ref()
                        .and_then(|kept| row_at(&groups, &rows, kept));
                    (rows, ring)
                };
                let open = |group: usize| !state.read(cx).shut.contains(&groups[group].key);
                let Some(asked) = hits_asked(&rows, ring, open, event.keystroke.key.as_str())
                else {
                    return;
                };
                if asked == HitsAsked::Pick && pick.is_none() {
                    return;
                }
                cx.stop_propagation();
                match asked {
                    HitsAsked::Ring(to) => {
                        let row = rows[to];
                        state.update(cx, |state, cx| {
                            state.ring = Some((groups[row.group()].key.clone(), row.hit()));
                            cx.notify();
                        });
                        keyed.scroll_to_item(to, ScrollStrategy::Nearest);
                    }
                    HitsAsked::Fold(group, open) => state.update(cx, |state, cx| {
                        let key = groups[group].key.clone();
                        if open {
                            state.shut.remove(&key);
                        } else {
                            state.shut.insert(key);
                        }
                        cx.notify();
                    }),
                    HitsAsked::Pick => {
                        if let (Some(pick), Some(row)) =
                            (&pick, ring.and_then(|at| rows.get(at).copied()))
                        {
                            state.update(cx, |state, cx| {
                                state.picked = state.ring.clone();
                                cx.notify();
                            });
                            pick(row.group(), row.hit(), window, cx);
                        }
                    }
                }
            })
            // Nothing under the ring yet: the ring is round the hits.
            .keyed_ring(focused && ring.is_none(), window, cx)
            .child(list)
            .children(self.cut.map(|cut| note("cut", cut)))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{Hit, HitGroup, HitsAsked, Row, hits_asked, row_at, shown_rows, utf16_bytes};

    fn groups() -> Vec<HitGroup> {
        vec![
            HitGroup::new("1:a.rs", "a.rs")
                .hits([Hit::new(3, "let x", 4..5), Hit::new(9, "x + 1", 0..1)]),
            HitGroup::new("1:b.rs", "b.rs").hits([Hit::new(1, "x", 0..1)]),
        ]
    }

    #[test]
    fn a_groups_hits_stand_under_it_unless_it_is_shut() {
        let all = groups();
        let open = shown_rows(&all, &HashSet::new());
        assert_eq!(
            open,
            vec![
                Row::Group(0),
                Row::Hit(0, 0),
                Row::Hit(0, 1),
                Row::Group(1),
                Row::Hit(1, 0)
            ]
        );
        let shut = shown_rows(&all, &HashSet::from(["1:a.rs".into()]));
        assert_eq!(shut, vec![Row::Group(0), Row::Group(1), Row::Hit(1, 0)]);
    }

    #[test]
    fn a_kept_row_stays_on_its_group_as_groups_come_before_it() {
        let mut all = groups();
        let rows = shown_rows(&all, &HashSet::new());
        let kept = ("1:b.rs".into(), Some(0));
        assert_eq!(row_at(&all, &rows, &kept), Some(4));
        all.insert(
            0,
            HitGroup::new("1:0.rs", "0.rs").hits([Hit::new(1, "x", 0..1)]),
        );
        let rows = shown_rows(&all, &HashSet::new());
        assert_eq!(row_at(&all, &rows, &kept), Some(6));
        // Shut, its hit goes to its head.
        let rows = shown_rows(&all, &HashSet::from(["1:b.rs".into()]));
        assert_eq!(row_at(&all, &rows, &kept), Some(5));
    }

    #[test]
    fn the_arrows_fold_and_go_between_a_group_and_its_hits() {
        let all = groups();
        let rows = shown_rows(&all, &HashSet::new());
        let open = |_| true;
        assert_eq!(
            hits_asked(&rows, Some(0), open, "right"),
            Some(HitsAsked::Ring(1))
        );
        assert_eq!(
            hits_asked(&rows, Some(2), open, "left"),
            Some(HitsAsked::Ring(0))
        );
        assert_eq!(
            hits_asked(&rows, Some(0), open, "left"),
            Some(HitsAsked::Fold(0, false))
        );
        assert_eq!(
            hits_asked(&rows, Some(0), |_| false, "right"),
            Some(HitsAsked::Fold(0, true))
        );
        assert_eq!(
            hits_asked(&rows, None, open, "down"),
            Some(HitsAsked::Ring(0))
        );
        assert_eq!(
            hits_asked(&rows, Some(1), open, "enter"),
            Some(HitsAsked::Pick)
        );
        assert_eq!(
            hits_asked(&rows, Some(1), open, "space"),
            Some(HitsAsked::Pick)
        );
    }

    #[test]
    fn a_hit_is_lit_by_utf16_units() {
        assert_eq!(utf16_bytes("let x", &(4..5)), 4..5);
        // "ä" is two bytes and one unit; "😀" four bytes and two units.
        assert_eq!(utf16_bytes("ä x", &(2..3)), 3..4);
        assert_eq!(utf16_bytes("😀x", &(2..3)), 4..5);
        assert_eq!(
            utf16_bytes("ab", &(5..9)),
            2..2,
            "past the end: nothing lit"
        );
    }
}
