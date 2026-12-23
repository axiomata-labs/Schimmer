//! Markdown, drawn by Schimmer: headings, paragraphs with emphasis, strong words, code and links in them, lists —
//! also of tasks, ordered, held in each other —, quotes, code blocks ([`CodeView`]), rules, tables and the words of a
//! picture, in the palette's roles. It is read as GitHub writes it (GFM) by the `markdown` crate into a tree, and the
//! tree is drawn here. A paragraph that holds links is one stop for the Tab key: ← → light one of its links, Enter
//! or Space open it, as a click does — in the system's browser for the web and mail only, unless the app says
//! otherwise ([`Markdown::on_link`]).
//!
//! This is the first step of the family's reader of Markdown (card #212, board #8 card #84): style rules in layers
//! over the roles — a reader's wishes are settings, not a theme —, a model of the document a browser can write into,
//! and lines broken as Knuth and Plass break them, with hyphens and a PDF, follow once it is known what GPUI allows
//! (`docs/plans/library.md`).

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use markdown::mdast::{AlignKind, Code, Node};
use markdown::{ParseOptions, to_mdast};

use super::breaks::Breaks;
use super::selecting::{Joint, Piece, choosable, is_choosing};
use super::sought::{Hits, marked_words};
use super::{CodeView, Sought, grown, line, reading};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The room between blocks, between a list's items, and the indent of a list or a quote, px.
const BLOCK_GAP: f32 = 12.;
const ITEM_GAP: f32 = 4.;
const LIST_INDENT: f32 = 22.;
/// How far a list in another is moved in when it is copied, for each it stands in.
const LIST_COPIED: &str = "  ";
const QUOTE_PAD: f32 = 14.;
/// The width of the bar beside a quote, px.
const QUOTE_BAR: f32 = 3.;
/// The room inside a table's cell, px.
const CELL_PAD_X: f32 = 10.;
const CELL_PAD_Y: f32 = 6.;
/// The thickness of a rule, px.
const RULE: f32 = 1.;
/// The line under the link lit by the keys, px.
const LIT_RULE: f32 = 2.;

type Opened = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Markdown, drawn.
#[derive(IntoElement)]
pub struct Markdown {
    id: ElementId,
    source: SharedString,
    copy: Option<(SharedString, SharedString)>,
    open: Option<Opened>,
    flat_code: bool,
    small: bool,
    sought: Option<Sought>,
}

impl Markdown {
    /// Markdown of `source`.
    pub fn new(id: impl Into<ElementId>, source: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            copy: None,
            open: None,
            flat_code: false,
            small: false,
            sought: None,
        }
    }

    /// Marks what is looked for in it, in its words as they are drawn, without the signs of Markdown. Which place is
    /// the reader's is counted over the whole of it, as [`Self::hits_in`] counts.
    pub fn found(mut self, sought: Sought) -> Self {
        self.sought = Some(sought);
        self
    }

    /// How many places [`Self::found`] marks in `source` for `words`, paragraph by paragraph from the top, a table's
    /// cells row by row: none goes over from one into the next. It reads the Markdown anew: an app that asks for a
    /// long conversation keeps the answer until the words or the text change.
    pub fn hits_in(source: &str, words: &str) -> usize {
        let Ok(tree) = to_mdast(source, &ParseOptions::gfm()) else {
            return 0;
        };
        let mut texts = Vec::new();
        texts_of(tree.children().map_or(&[], Vec::as_slice), &mut texts);
        texts
            .iter()
            .map(|text| super::hits_in(text, words).len())
            .sum()
    }

    /// Set small, as on a card or in a tooltip: its words in the small size, its headings only a step above them.
    pub fn small(mut self, small: bool) -> Self {
        self.small = small;
        self
    }

    /// Its code blocks without a ground of their own ([`CodeView::flat`]): on a sheet that already is the ground.
    pub fn flat_code(mut self, flat: bool) -> Self {
        self.flat_code = flat;
        self
    }

    /// Its code blocks get a key that copies them, named `name` ("Kopieren") and `done` after ("Kopiert").
    pub fn copy(mut self, name: impl Into<SharedString>, done: impl Into<SharedString>) -> Self {
        self.copy = Some((name.into(), done.into()));
        self
    }

    /// How a link's address is opened, in place of the system's browser: a page of the app, a file.
    pub fn on_link(mut self, open: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.open = Some(Rc::new(open));
        self
    }
}

/// Words with their looks, and the links among them, gathered from inline nodes.
#[derive(Default)]
pub(crate) struct Inline {
    pub text: String,
    pub looks: Vec<(Range<usize>, HighlightStyle)>,
    pub links: Vec<(Range<usize>, String)>,
    /// The stretches of code among the words, set in the typeface for code.
    pub code: Vec<Range<usize>>,
}

/// What an inline node adds to the words: its own looks over those of the nodes around it.
#[derive(Clone, Copy, Default)]
struct Marks {
    strong: bool,
    emphasis: bool,
    deleted: bool,
    link: bool,
}

impl Inline {
    /// Gathers `nodes` into words, with `marks` from around them.
    fn gather(&mut self, nodes: &[Node], marks: Marks, palette: &Palette, code_ground: Hsla) {
        for node in nodes {
            let start = self.text.len();
            match node {
                Node::Text(text) => self.text.push_str(&text.value),
                Node::Break(_) => self.text.push('\n'),
                Node::InlineCode(code) => {
                    self.text.push_str(&code.value);
                    self.code.push(start..self.text.len());
                    // One look per stretch of words: GPUI's runs do not overlap.
                    self.looks.push((
                        start..self.text.len(),
                        HighlightStyle {
                            background_color: Some(code_ground),
                            ..marks.look(palette)
                        },
                    ));
                    continue;
                }
                Node::Emphasis(node) => {
                    self.gather(
                        &node.children,
                        Marks {
                            emphasis: true,
                            ..marks
                        },
                        palette,
                        code_ground,
                    );
                    continue;
                }
                Node::Strong(node) => {
                    self.gather(
                        &node.children,
                        Marks {
                            strong: true,
                            ..marks
                        },
                        palette,
                        code_ground,
                    );
                    continue;
                }
                Node::Delete(node) => {
                    self.gather(
                        &node.children,
                        Marks {
                            deleted: true,
                            ..marks
                        },
                        palette,
                        code_ground,
                    );
                    continue;
                }
                Node::Link(link) => {
                    self.gather(
                        &link.children,
                        Marks {
                            link: true,
                            ..marks
                        },
                        palette,
                        code_ground,
                    );
                    self.links.push((start..self.text.len(), link.url.clone()));
                    continue;
                }
                Node::Image(image) => {
                    self.text.push_str(&image.alt);
                    self.looks.push((
                        start..self.text.len(),
                        HighlightStyle {
                            color: Some(palette.quiet),
                            font_style: Some(FontStyle::Italic),
                            ..marks.look(palette)
                        },
                    ));
                    continue;
                }
                // What else stands in a line — a footnote's mark, HTML — is shown as the words it holds.
                other => {
                    if let Some(children) = other.children() {
                        self.gather(children, marks, palette, code_ground);
                        continue;
                    }
                    self.text.push_str(&other.to_string());
                }
            }
            let end = self.text.len();
            if end > start {
                self.looks.push((start..end, marks.look(palette)));
            }
        }
    }
}

impl Inline {
    /// The words as they are drawn, with the signs of `breaks` in them that say where a line may break.
    fn drawn(mut self, breaks: &Breaks) -> Self {
        let looks = self.looks.iter_mut().map(|(range, _)| range);
        let links = self.links.iter_mut().map(|(range, _)| range);
        for range in looks.chain(links).chain(&mut self.code) {
            *range = breaks.range(range);
        }
        self.text.clone_from(&breaks.text);
        self
    }
}

impl Marks {
    fn look(self, palette: &Palette) -> HighlightStyle {
        HighlightStyle {
            font_weight: self.strong.then_some(FontWeight::SEMIBOLD),
            font_style: self.emphasis.then_some(FontStyle::Italic),
            strikethrough: self.deleted.then(|| StrikethroughStyle {
                thickness: px(RULE),
                color: None,
            }),
            underline: self.link.then(|| UnderlineStyle {
                thickness: px(RULE),
                color: Some(palette.ink),
                wavy: false,
            }),
            ..Default::default()
        }
    }
}

/// The words of `nodes`, gathered.
pub(crate) fn inline(nodes: &[Node], palette: &Palette) -> Inline {
    let mut words = Inline::default();
    words.gather(nodes, Marks::default(), palette, palette.well);
    words
}

/// The words of `nodes` as [`inline`] gathers them, for looking through them without drawing.
fn text_of(nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|node| match node {
            Node::Text(text) => text.value.clone(),
            Node::Break(_) => "\n".to_owned(),
            Node::InlineCode(code) => code.value.clone(),
            Node::Image(image) => image.alt.clone(),
            other => match other.children() {
                Some(children) => text_of(children),
                None => other.to_string(),
            },
        })
        .collect()
}

/// The code of a block as it is shown: without the empty lines at its end.
fn code_shown(code: &Code) -> &str {
    code.value.trim_end_matches('\n')
}

/// The texts of `nodes` in the order [`Drawing::blocks`] draws them, each looked through by itself.
fn texts_of(nodes: &[Node], texts: &mut Vec<String>) {
    for node in nodes {
        match node {
            Node::Heading(heading) => texts.push(text_of(&heading.children)),
            Node::Paragraph(paragraph) => texts.push(text_of(&paragraph.children)),
            Node::Code(code) => texts.push(code_shown(code).to_owned()),
            Node::Html(html) => texts.push(html.value.clone()),
            Node::Table(table) => {
                for row in &table.children {
                    let cells = row.children().into_iter().flatten().take(table.align.len());
                    texts.extend(cells.filter_map(Node::children).map(|cell| text_of(cell)));
                }
            }
            Node::Yaml(_) | Node::Toml(_) | Node::Definition(_) => {}
            other => texts_of(other.children().map_or(&[], Vec::as_slice), texts),
        }
    }
}

/// What a block is drawn with, passed down the tree.
struct Drawing<'a> {
    id: &'a ElementId,
    palette: Palette,
    copy: Option<(SharedString, SharedString)>,
    open: Opened,
    flat_code: bool,
    small: bool,
    /// Counts the blocks drawn: each gets an id of its own.
    count: usize,
    sought: Option<Sought>,
    /// How many places were met in the texts drawn so far.
    hits: usize,
    /// How the next text is copied: after what, and with what before it.
    joint: Joint,
    mark: SharedString,
    /// How deep the list is that is drawn now; none is 0.
    depth: usize,
}

impl Drawing<'_> {
    fn next_id(&mut self, kind: &str) -> ElementId {
        self.count += 1;
        ElementId::from((
            self.id.clone(),
            SharedString::from(format!("{kind}-{}", self.count)),
        ))
    }

    /// `text`, the next that is drawn, as it is copied.
    fn piece(&mut self, text: SharedString) -> Piece {
        Piece {
            text,
            joint: std::mem::take(&mut self.joint),
            mark: std::mem::take(&mut self.mark),
        }
    }

    /// The places of what is looked for in `text`, the next that is drawn. Every text is met here once, in the order
    /// [`texts_of`] gives them.
    fn marks(&mut self, text: &str) -> Hits {
        let Some(sought) = &self.sought else {
            return Hits::default();
        };
        let marks = sought.hits(text, self.hits);
        self.hits += marks.count();
        marks
    }

    /// A paragraph of `nodes`: its words, its looks and its links.
    fn words(&mut self, nodes: &[Node], window: &mut Window, cx: &mut App) -> AnyElement {
        let words = inline(nodes, &self.palette);
        // Its words as a screen reader reads them: GPUI tells it nothing of drawn text by itself.
        let said = SharedString::from(words.text.clone());
        let breaks = Breaks::of(&words.text);
        let marks = self.marks(&words.text).drawn(&breaks);
        let words = words.drawn(&breaks);
        let piece = self.piece(said.clone());
        let (text, looks) = (words.text, words.looks);
        let mono = cx.theme().mono_font_family.clone();
        let code: Vec<_> = words
            .code
            .into_iter()
            .map(|range| (range, mono.clone()))
            .collect();
        let styled = |text: String, looks: Vec<(Range<usize>, HighlightStyle)>| {
            StyledText::new(text)
                .with_highlights(looks)
                .with_font_family_overrides(code)
        };
        if words.links.is_empty() {
            let styled = styled(text, marks.over(looks, &self.palette));
            let telling = marks.telling(styled.layout());
            let layout = styled.layout().clone();
            return div()
                .id(self.next_id("words"))
                .relative()
                .role(Role::Label)
                .aria_value(said)
                .child(choosable(styled, &layout, breaks, piece))
                .children(telling)
                .into_any_element();
        }
        let (ranges, addresses): (Vec<_>, Vec<_>) = words.links.into_iter().unzip();
        let id = self.next_id("words");
        // From the keys, a paragraph with links is one stop: ← → light one of its links, Enter or Space opens it.
        let focus = super::focus_of(&id, window, cx);
        let focused = focus.is_focused(window);
        let lit = window
            .use_keyed_state((id.clone(), "lit"), cx, |_, _| Rc::new(Cell::new(0usize)))
            .read(cx)
            .clone();
        let at = lit.get().min(ranges.len() - 1);
        let mut looks = looks;
        if focused {
            // The lit link wears the well, where the keys are; its words keep their looks, or the lines would shift.
            for (_, look) in looks
                .iter_mut()
                .filter(|(range, _)| range.start >= ranges[at].start && range.end <= ranges[at].end)
            {
                look.background_color = Some(self.palette.well);
                // Code stands on that ground already: the thicker line shows a link of nothing but code, too.
                if let Some(line) = &mut look.underline {
                    line.thickness = px(LIT_RULE);
                }
            }
        }
        let styled = styled(text, marks.over(looks, &self.palette));
        let telling = marks.telling(styled.layout());
        let layout = styled.layout().clone();
        let (open, key_open) = (Rc::clone(&self.open), Rc::clone(&self.open));
        let (clicked, key_addresses, count) = (addresses.clone(), addresses, ranges.len());
        div()
            .id((id.clone(), "keys"))
            .relative()
            // Read as its words, as a paragraph without links is; its links are opened with the arrows and Enter.
            .role(Role::Label)
            .aria_value(said)
            .track_focus(&focus.tab_stop(true))
            .on_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let at = lit.get().min(count - 1);
                match event.keystroke.key.as_str() {
                    "left" => lit.set(at.saturating_sub(1)),
                    "right" => lit.set((at + 1).min(count - 1)),
                    "enter" | "space" => key_open(&key_addresses[at], window, cx),
                    _ => return,
                }
                cx.stop_propagation();
                window.refresh();
            })
            .keyed_ring(focused, window, cx)
            .child(choosable(
                InteractiveText::new(id, styled).on_click(ranges, move |index, window, cx| {
                    // Chosen from one letter of a link to another, it is not clicked.
                    if is_choosing(window, cx) {
                        return;
                    }
                    if let Some(address) = clicked.get(index) {
                        cx.stop_propagation();
                        open(address, window, cx);
                    }
                }),
                &layout,
                breaks,
                piece,
            ))
            .children(telling)
            .into_any_element()
    }

    /// The blocks of `nodes`, each drawn.
    fn blocks(&mut self, nodes: &[Node], window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        nodes
            .iter()
            .filter_map(|node| self.block(node, window, cx))
            .collect()
    }

    fn block(&mut self, node: &Node, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let palette = self.palette;
        Some(match node {
            Node::Heading(heading) => {
                let spoken = inline(&heading.children, &palette).text;
                let words = self.words(&heading.children, window, cx);
                div()
                    .id(self.next_id("heading"))
                    .role(Role::Heading)
                    .aria_level(usize::from(heading.depth))
                    .aria_label(spoken)
                    .font_weight(FontWeight::SEMIBOLD)
                    .map(|head| match (self.small, heading.depth) {
                        (true, 1 | 2) => head.text_base(),
                        (true, _) => head.text_sm(),
                        (false, 1) => head.text_2xl(),
                        (false, 2) => head.text_xl(),
                        (false, 3) => head.text_lg(),
                        (false, _) => head.text_base(),
                    })
                    .child(words)
                    .into_any_element()
            }
            Node::Paragraph(paragraph) => self.words(&paragraph.children, window, cx),
            Node::List(list) => {
                let first = list.start.unwrap_or(1);
                self.depth += 1;
                let depth = self.depth;
                let items: Vec<AnyElement> = list
                    .children
                    .iter()
                    .enumerate()
                    .map(|(place, item)| {
                        let (children, checked) = match item {
                            Node::ListItem(item) => (item.children.as_slice(), item.checked),
                            other => (std::slice::from_ref(other), None),
                        };
                        let sign: SharedString = match (checked, list.ordered) {
                            (Some(true), _) => "☑".into(),
                            (Some(false), _) => "☐".into(),
                            (None, true) => format!("{}.", first as usize + place).into(),
                            (None, false) => "•".into(),
                        };
                        // The first item of a list stands apart, as a paragraph does; one in another follows its line.
                        self.joint = if place == 0 && depth == 1 {
                            Joint::Paragraph
                        } else {
                            Joint::Line
                        };
                        let indent = LIST_COPIED.repeat(depth - 1);
                        self.mark = format!("{indent}{sign} ").into();
                        let blocks = self.blocks(children, window, cx);
                        let item = self.next_id("item");
                        let mark = div()
                            .flex_none()
                            .w(grown(LIST_INDENT - ITEM_GAP * 2.))
                            .flex()
                            .justify_end()
                            .text_color(palette.quiet)
                            .child(sign);
                        // A task's box is read as one that is ticked or not; a bullet or a number is said by the
                        // list itself.
                        let mark = match checked {
                            Some(done) => mark
                                .id((item.clone(), "done"))
                                .role(Role::CheckBox)
                                .aria_toggled(if done { Toggled::True } else { Toggled::False })
                                .into_any_element(),
                            None => mark.into_any_element(),
                        };
                        div()
                            .id(item)
                            .role(Role::ListItem)
                            .aria_position_in_set(place + 1)
                            .aria_size_of_set(list.children.len())
                            .flex()
                            .gap(grown(ITEM_GAP * 2.))
                            .child(mark)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(grown(ITEM_GAP))
                                    .children(blocks),
                            )
                            .into_any_element()
                    })
                    .collect();
                self.depth -= 1;
                div()
                    .id(self.next_id("list"))
                    .role(Role::List)
                    .flex()
                    .flex_col()
                    .gap(grown(ITEM_GAP))
                    .children(items)
                    .into_any_element()
            }
            Node::Blockquote(quote) => {
                let blocks = self.blocks(&quote.children, window, cx);
                div()
                    .id(self.next_id("quote"))
                    .role(Role::Blockquote)
                    .relative()
                    .pl(grown(QUOTE_PAD))
                    .text_color(palette.quiet)
                    .flex()
                    .flex_col()
                    .gap(grown(BLOCK_GAP))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(grown(QUOTE_BAR))
                            .rounded_full()
                            .bg(line(&palette)),
                    )
                    .children(blocks)
                    .into_any_element()
            }
            Node::Code(code) => {
                let id = self.next_id("code");
                let sought = self.sought.as_ref().map(|sought| sought.after(self.hits));
                // The code draws its places itself; here they are only counted.
                self.marks(code_shown(code));
                let begins = self.piece(SharedString::default());
                CodeView::new(id, code.value.clone())
                    .begins(begins)
                    .when_some(sought, CodeView::found)
                    .language(code.lang.clone().unwrap_or_default())
                    .flat(self.flat_code)
                    .when_some(self.copy.clone(), |view, (name, done)| {
                        view.copy(name, done)
                    })
                    .into_any_element()
            }
            Node::ThematicBreak(_) => div()
                .h(grown(RULE))
                .w_full()
                .bg(line(&palette))
                .into_any_element(),
            Node::Table(table) => self.table(&table.children, &table.align, window, cx),
            Node::Html(html) => {
                let marks = self.marks(&html.value);
                let piece = self.piece(html.value.clone().into());
                div()
                    .text_color(palette.quiet)
                    .child(marked_words(self.next_id("html"), piece, marks, &palette))
                    .into_any_element()
            }
            // Front matter and definitions are not shown.
            Node::Yaml(_) | Node::Toml(_) | Node::Definition(_) => return None,
            other => {
                let children = other.children()?;
                let blocks = self.blocks(children, window, cx);
                div()
                    .flex()
                    .flex_col()
                    .gap(grown(BLOCK_GAP))
                    .children(blocks)
                    .into_any_element()
            }
        })
    }

    /// A table of `rows`, the first its head, each column aligned as `align` says.
    fn table(
        &mut self,
        rows: &[Node],
        align: &[AlignKind],
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let palette = self.palette;
        let columns = align.len().max(1);
        let cells: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .flat_map(|(row, node)| {
                let cells = node.children().cloned().unwrap_or_default();
                (0..columns)
                    .map(|column| {
                        let words = cells.get(column).and_then(Node::children).map(|children| {
                            self.joint = match (row, column) {
                                (0, 0) => Joint::Paragraph,
                                (_, 0) => Joint::Line,
                                _ => Joint::Cell,
                            };
                            self.words(children, window, cx)
                        });
                        // Each cell says where it stands; its words are read inside it.
                        div()
                            .id(self.next_id("cell"))
                            .role(if row == 0 {
                                Role::ColumnHeader
                            } else {
                                Role::Cell
                            })
                            .aria_row_index(row)
                            .aria_column_index(column)
                            .px(grown(CELL_PAD_X))
                            .py(grown(CELL_PAD_Y))
                            .border_b_1()
                            .border_color(line(&palette))
                            .when(row == 0, |cell| cell.font_weight(FontWeight::SEMIBOLD))
                            .map(|cell| match align.get(column) {
                                Some(AlignKind::Center) => cell.flex().justify_center(),
                                Some(AlignKind::Right) => cell.flex().justify_end(),
                                _ => cell,
                            })
                            .children(words)
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        div()
            .id(self.next_id("table"))
            .role(Role::Table)
            .aria_row_count(rows.len())
            .aria_column_count(columns)
            .grid()
            .grid_cols(u16::try_from(columns).unwrap_or(u16::MAX))
            .children(cells)
            .into_any_element()
    }
}

/// Whether an address may be opened in the system's browser without the app being asked: the web and mail only — not
/// a file, a share, nor another app's scheme.
pub(crate) fn opens_by_itself(address: &str) -> bool {
    let lower = address.trim().to_ascii_lowercase();
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| lower.starts_with(scheme))
}

impl RenderOnce for Markdown {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        // GFM never fails to read: a parse error only comes from MDX, which is not asked for.
        // Read once per text: drawing again reads the tree kept.
        let kept = window.use_keyed_state((self.id.clone(), "tree"), cx, |_, _| {
            (SharedString::default(), None)
        });
        if kept.read(cx).0 != self.source {
            let tree = to_mdast(&self.source, &ParseOptions::gfm()).ok();
            kept.update(cx, |kept, _| *kept = (self.source.clone(), tree));
        }
        let tree: Option<Node> = kept.read(cx).1.clone();
        let open = self.open.unwrap_or_else(|| {
            Rc::new(|address: &str, _: &mut Window, cx: &mut App| {
                // Markdown may come from anywhere: only the web and mail are opened unless the app says otherwise.
                if opens_by_itself(address) {
                    cx.open_url(address);
                }
            })
        });
        let mut drawing = Drawing {
            id: &self.id,
            palette,
            copy: self.copy,
            open,
            flat_code: self.flat_code,
            small: self.small,
            count: 0,
            sought: self.sought,
            hits: 0,
            joint: Joint::default(),
            mark: SharedString::default(),
            depth: 0,
        };
        let blocks = tree
            .as_ref()
            .and_then(Node::children)
            .map(|nodes| drawing.blocks(nodes, window, cx))
            .unwrap_or_default();
        div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .gap(grown(BLOCK_GAP))
            .when(self.small, |words| words.text_sm())
            .text_color(palette.ink)
            .font_family(reading::family(cx))
            .children(blocks)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Bounds, Context, IntoElement, Pixels, Render, TestAppContext,
        VisualTestContext, Window, WindowOptions,
    };
    use markdown::mdast::Node;
    use markdown::{ParseOptions, to_mdast};

    use super::{Markdown, Sought, inline, opens_by_itself, text_of, texts_of};
    use crate::shell::Palette;
    use crate::testing::Opened as _;

    fn paragraph(source: &str) -> Vec<Node> {
        let tree = to_mdast(source, &ParseOptions::gfm()).expect("GFM reads");
        let first = tree
            .children()
            .and_then(|nodes| nodes.first())
            .cloned()
            .expect("a block");
        first.children().cloned().unwrap_or_default()
    }

    /// Every kind of block and of words, "ab" in each.
    const EVERYTHING: &str = "# Head ab\n\nA **a**b, [li*ab*nk](x) `ab` ![ab](p) <b>ab</b>\\\nab~~ab~~ ab[^1]\n\n\
        - ab\n  1. ab\n- [x] ab\n\n> ab\n>\n> ab\n\n```rs\nlet ab = \"ab\";\n\n```\n\n---\n\n\
        | ab | b |\n|---|---|\n| ab | ab | ab |\n| x |\n\n<div>ab</div>\n\n[^1]: ab\n";

    #[gpui_kit::test]
    fn the_words_looked_through_are_the_words_drawn(cx: &mut TestAppContext) {
        let palette = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            Palette::of(cx)
        });
        fn paragraphs(node: &Node, found: &mut Vec<Vec<Node>>) {
            let children = node.children().cloned().unwrap_or_default();
            children.iter().for_each(|child| paragraphs(child, found));
            if matches!(
                node,
                Node::Paragraph(_) | Node::Heading(_) | Node::TableCell(_)
            ) {
                found.push(children);
            }
        }
        let tree = to_mdast(EVERYTHING, &ParseOptions::gfm()).expect("GFM reads");
        let mut found = Vec::new();
        paragraphs(&tree, &mut found);
        assert!(found.len() > 8, "{found:?}");
        for nodes in found {
            assert_eq!(text_of(&nodes), inline(&nodes, &palette).text);
        }
    }

    #[test]
    fn places_are_counted_block_by_block() {
        let mut texts = Vec::new();
        let tree = to_mdast(
            "a\n\n- b\n\n  c\n- d\n\n|e|f|\n|-|-|\n|g|",
            &ParseOptions::gfm(),
        );
        texts_of(
            tree.expect("GFM reads").children().expect("blocks"),
            &mut texts,
        );
        assert_eq!(texts, ["a", "b", "c", "d", "e", "f", "g"]);
        assert_eq!(
            Markdown::hits_in("**a**b ab\n\nab", "AB"),
            3,
            "emphasis splits none"
        );
        assert_eq!(
            Markdown::hits_in("a\n\nb", "a b"),
            0,
            "none goes over blocks"
        );
        assert_eq!(Markdown::hits_in("a\nb", "a b"), 1, "but over a line's end");
    }

    /// Code, and words after it, with the place `current` told.
    struct Looked {
        current: Rc<Cell<usize>>,
        told: Rc<RefCell<Option<Bounds<Pixels>>>>,
    }

    impl Render for Looked {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let told = Rc::clone(&self.told);
            let sought = Sought::new("ab")
                .current(self.current.get())
                .on_place(move |at, _, _| *told.borrow_mut() = Some(at));
            Markdown::new("looked", LOOKED).found(sought)
        }
    }

    const LOOKED: &str = "ab\n\n```\nab ab\n```\n\nab\n\nab";

    #[gpui_kit::test]
    fn each_place_counted_is_drawn_once_and_in_that_order(cx: &mut TestAppContext) {
        let told: Rc<RefCell<Option<Bounds<Pixels>>>> = Rc::default();
        let current: Rc<Cell<usize>> = Rc::default();
        let (kept, looked) = (Rc::clone(&told), Rc::clone(&current));
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| Looked {
                        current: looked,
                        told: kept,
                    })
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        let count = Markdown::hits_in(LOOKED, "ab");
        assert_eq!(count, 5);
        let mut places = Vec::new();
        for place in 0..count {
            told.take();
            current.set(place);
            visual.update(|window, _| window.refresh());
            visual.run_until_parked();
            let at = told
                .take()
                .unwrap_or_else(|| panic!("place {place} is drawn"));
            places.push((at.top(), at.left()));
        }
        assert!(places.is_sorted_by(|one, next| one < next), "{places:?}");
    }

    #[gpui_kit::test]
    fn a_paragraphs_words_keep_their_looks_and_links(cx: &mut TestAppContext) {
        let palette = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            Palette::of(cx)
        });
        let words = inline(
            &paragraph("Ein **starkes** Wort und [ein Link](https://a.de) mit `code`."),
            &palette,
        );
        assert_eq!(words.text, "Ein starkes Wort und ein Link mit code.");
        assert_eq!(words.links, vec![(21..29, "https://a.de".to_string())]);
        assert!(
            words
                .looks
                .iter()
                .any(|(range, look)| *range == (4..11) && look.font_weight.is_some())
        );
        assert!(
            words
                .looks
                .iter()
                .any(|(range, look)| *range == (34..38) && look.background_color.is_some())
        );
        assert_eq!(words.code, vec![34..38]);
    }

    #[test]
    fn only_the_web_and_mail_open_by_themselves() {
        assert!(opens_by_itself("https://example.org"));
        assert!(opens_by_itself("MAILTO:a@b.de"));
        assert!(!opens_by_itself("file:///Applications/Calculator.app"));
        assert!(!opens_by_itself("smb://server/share"));
    }
}
