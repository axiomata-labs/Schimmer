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
use markdown::mdast::{AlignKind, Node};
use markdown::{ParseOptions, to_mdast};

use super::{CodeView, grown, line, reading};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The room between blocks, between a list's items, and the indent of a list or a quote, px.
const BLOCK_GAP: f32 = 12.;
const ITEM_GAP: f32 = 4.;
const LIST_INDENT: f32 = 22.;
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
        }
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
}

impl Drawing<'_> {
    fn next_id(&mut self, kind: &str) -> ElementId {
        self.count += 1;
        ElementId::from((
            self.id.clone(),
            SharedString::from(format!("{kind}-{}", self.count)),
        ))
    }

    /// A paragraph of `nodes`: its words, its looks and its links.
    fn words(&mut self, nodes: &[Node], window: &mut Window, cx: &mut App) -> AnyElement {
        let words = inline(nodes, &self.palette);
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
            // Its words as a screen reader reads them: GPUI tells it nothing of drawn text by itself.
            return div()
                .id(self.next_id("words"))
                .role(Role::Label)
                .aria_value(text.clone())
                .child(styled(text, looks))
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
        let said = SharedString::from(text.to_string());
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
        let styled = styled(text, looks);
        let (open, key_open) = (Rc::clone(&self.open), Rc::clone(&self.open));
        let (clicked, key_addresses, count) = (addresses.clone(), addresses, ranges.len());
        div()
            .id((id.clone(), "keys"))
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
            .child(
                InteractiveText::new(id, styled).on_click(ranges, move |index, window, cx| {
                    if let Some(address) = clicked.get(index) {
                        cx.stop_propagation();
                        open(address, window, cx);
                    }
                }),
            )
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
                CodeView::new(id, code.value.clone())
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
            Node::Html(html) => div()
                .text_color(palette.quiet)
                .child(html.value.clone())
                .into_any_element(),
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
                        let words = cells
                            .get(column)
                            .and_then(Node::children)
                            .map(|children| self.words(children, window, cx));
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
    use gpui_kit::TestAppContext;
    use markdown::mdast::Node;
    use markdown::{ParseOptions, to_mdast};

    use super::{inline, opens_by_itself};
    use crate::shell::Palette;

    fn paragraph(source: &str) -> Vec<Node> {
        let tree = to_mdast(source, &ParseOptions::gfm()).expect("GFM reads");
        let first = tree
            .children()
            .and_then(|nodes| nodes.first())
            .cloned()
            .expect("a block");
        first.children().cloned().unwrap_or_default()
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
