//! Markdown, drawn by Schimmer: headings, paragraphs with emphasis, strong words, code and links in them, lists —
//! also of tasks, ordered, held in each other —, quotes, code blocks ([`CodeView`]), rules, tables and the words of a
//! picture, in the palette's roles. It is read as GitHub writes it (GFM) by the `markdown` crate into a tree, and the
//! tree is drawn here. A paragraph that holds links is one stop for the Tab key: ← → light one of its links, Enter
//! or Space open it, as a click does — in the system's browser for the web and mail only, unless the app says
//! otherwise ([`Markdown::on_link`]). Code among the words is a link too where the app knows where it leads
//! ([`Markdown::on_code`]), and a block of it is a picture where the app has one for it ([`Markdown::code_pictures`]).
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

use super::breaks::{Breaks, LinkedWords};
use super::code_picture::{CodePictures, PicturedCode};
use super::selecting::{Joint, Piece, choosable, is_choosing, is_only_read};
use super::sought::{Hits, marked_words, place_of};
use super::{CodePicture, CodeView, Sought, grown, line, reading};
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
type Follows = Rc<dyn Fn(&Target, &mut Window, &mut App)>;

/// Which code among the words leads somewhere, and how it is opened.
#[derive(Clone)]
pub(super) struct LeadingCode {
    pub(super) leads: Rc<dyn Fn(&str) -> bool>,
    pub(super) open: Opened,
}

/// Markdown, drawn.
#[derive(IntoElement)]
pub struct Markdown {
    id: ElementId,
    source: SharedString,
    copy: Option<(SharedString, SharedString)>,
    open: Option<Opened>,
    leading: Option<LeadingCode>,
    pictures: Option<CodePictures>,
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
            leading: None,
            pictures: None,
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

    /// Code among the words that `leads` somewhere — `src/upload.rs:42`, a command, a name the app knows — is a link:
    /// drawn as code still, with a link's line under it, a stop for ← → among the paragraph's links, and `open` takes
    /// what stands in it. It is copied as it is written. `leads` is asked in every frame that draws the code: it
    /// answers from what the app has at hand. Code in a link is that link's, and a block of code has none.
    ///
    /// ```
    /// use schimmer::parts::Markdown;
    ///
    /// Markdown::new("answer", "The size is read in `src/upload.rs:42`.")
    ///     .on_code(|code| code.contains(".rs"), |code, _, _| println!("{code}"));
    /// ```
    pub fn on_code(
        self,
        leads: impl Fn(&str) -> bool + 'static,
        open: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.leading_code(LeadingCode {
            leads: Rc::new(leads),
            open: Rc::new(open),
        })
    }

    pub(super) fn leading_code(mut self, leading: LeadingCode) -> Self {
        self.leading = Some(leading);
        self
    }

    /// Blocks of code the app has a picture for are shown as that picture: a diagram drawn from what is written there,
    /// a formula. `ask` gets a block's language and its code, and answers what the app has ([`CodePicture`]) — none,
    /// and the block stays as it is. It is asked in every frame that draws the block, so it answers from what is at
    /// hand; at the first time the app may begin to draw, away from the thread that asks, and once it is done lets its
    /// view be drawn again. It is asked only for blocks that name their language and are written to their end: not for
    /// one that still grows in an answer under way. In a long conversation ([`ChatHistory`](super::ChatHistory)) only
    /// the messages in sight and next to it ask.
    ///
    /// The picture is as large as it is, at most as wide as the text and as high as three fifths of the window. A key
    /// in its corner shows its code and the picture again — for as long as the block is in sight — and names the
    /// language ("Quelltext (mermaid)"), the key of [`Self::copy`] copies the code, and so does text chosen over it. A
    /// click, Enter or Space hand its language and code to `open`: the app shows it large, in a
    /// [`LightBox`](super::LightBox) for example. While something is looked for ([`Self::found`]), a block that has it
    /// in its code shows the code.
    ///
    /// ```
    /// use schimmer::parts::{CodePicture, Markdown};
    ///
    /// Markdown::new("answer", "```mermaid\ngraph LR; A --> B\n```").code_pictures(
    ///     |language, _code, _cx| (language == "mermaid").then_some(CodePicture::Drawing),
    ///     |_language, code, _, _| println!("{code}"),
    /// );
    /// ```
    pub fn code_pictures(
        self,
        ask: impl Fn(&str, &str, &mut App) -> Option<CodePicture> + 'static,
        open: impl Fn(&str, &str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.pictured(CodePictures::new(ask, open))
    }

    pub(super) fn pictured(mut self, pictures: CodePictures) -> Self {
        self.pictures = Some(pictures);
        self
    }
}

/// What a link among the words leads to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Target {
    /// The address of a link.
    Address(String),
    /// What stands in code that leads somewhere.
    Code(String),
}

/// Words with their looks, and the links among them, gathered from inline nodes.
#[derive(Default)]
pub(crate) struct Inline {
    pub text: String,
    pub looks: Vec<(Range<usize>, HighlightStyle)>,
    pub links: Vec<(Range<usize>, Target)>,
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
                    let target = Target::Address(link.url.clone());
                    self.links.push((start..self.text.len(), target));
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
    /// Makes links of the code that `leads` somewhere, in its place among the others.
    fn leading(&mut self, leads: &dyn Fn(&str) -> bool, palette: &Palette) {
        for range in self.code.clone() {
            let within = |link: &Range<usize>| link.start <= range.start && range.end <= link.end;
            let code = &self.text[range.clone()];
            if self.links.iter().any(|(link, _)| within(link)) || !leads(code) {
                continue;
            }
            let target = Target::Code(code.to_owned());
            for (_, look) in self.looks.iter_mut().filter(|(look, _)| *look == range) {
                look.underline = Some(link_line(palette));
            }
            self.links.push((range, target));
        }
        self.links.sort_by_key(|(range, _)| range.start);
    }

    /// What each link is called for a screen reader: its words, or where it leads if it has none.
    fn link_names(&self) -> Vec<SharedString> {
        self.links
            .iter()
            .map(
                |(range, target)| match (&self.text[range.clone()], target) {
                    ("", Target::Address(address)) => address.clone().into(),
                    (words, _) => words.to_owned().into(),
                },
            )
            .collect()
    }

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
            underline: self.link.then(|| link_line(palette)),
            ..Default::default()
        }
    }
}

/// The quiet line under a link.
fn link_line(palette: &Palette) -> UnderlineStyle {
    UnderlineStyle {
        thickness: px(RULE),
        color: Some(palette.ink),
        wavy: false,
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

/// Whether the block `code` of `source` is written to its end: its fence is closed, or something stands after it.
fn is_written(source: &str, code: &Code) -> bool {
    let Some(position) = &code.position else {
        return true;
    };
    let (from, to) = (position.start.offset, position.end.offset);
    // The sign of a quote alone is the line that is written next, still in the block.
    let quoted = |letter: char| letter.is_whitespace() || letter == '>';
    if source
        .get(to..)
        .is_some_and(|rest| !rest.trim_matches(quoted).is_empty())
    {
        return true;
    }
    let mut lines = source.get(from..to).unwrap_or_default().lines();
    let count = lines.clone().count();
    let fence = lines.next().unwrap_or_default().trim_start();
    let Some(sign @ ('`' | '~')) = fence.chars().next() else {
        return false;
    };
    let length = fence.chars().take_while(|letter| *letter == sign).count();
    let closes = lines.last().is_some_and(|last| {
        let last = last.trim_matches(quoted);
        last.len() >= length && last.chars().all(|letter| letter == sign)
    });
    // What only looks like the closing fence — it stands in too far, or has no quote round it — is one of the lines.
    let written = match code.value.as_str() {
        "" => 0,
        value => value.split('\n').count(),
    };
    closes && count >= written + 2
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

/// `text` in its `looks`, the `code` in it in the typeface for code.
fn styled(
    text: String,
    looks: Vec<(Range<usize>, HighlightStyle)>,
    code: Vec<Range<usize>>,
    cx: &App,
) -> StyledText {
    let mono = &cx.theme().mono_font_family;
    let code: Vec<_> = code
        .into_iter()
        .map(|range| (range, mono.clone()))
        .collect();
    StyledText::new(text)
        .with_highlights(looks)
        .with_font_family_overrides(code)
}

/// The `links` of a text set in `layout`, each with its name, as a screen reader hears them — GPUI tells it nothing of
/// links in a text —, for laying beside the text in an element that holds both. It is told of `lit`, where the keys
/// are, and what it presses is handed to `open`. Nothing of them is seen, and the pointer goes through them.
fn heard_links(
    links: Vec<(Range<usize>, SharedString)>,
    lit: Option<usize>,
    layout: &TextLayout,
    open: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let layout = layout.clone();
    let open = Rc::new(open);
    canvas(
        // Laid out after the text beside it: its lines are this frame's.
        move |_, window, cx| {
            let mut heard = Vec::with_capacity(links.len());
            for (index, (range, name)) in links.into_iter().enumerate() {
                let Some(place) = place_of(&range, &layout) else {
                    continue;
                };
                let open = Rc::clone(&open);
                let mut link = div()
                    .id(("link", index))
                    .role(Role::Link)
                    .aria_label(name)
                    .when(lit == Some(index), |link| link.aria_active_descendant())
                    .on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                        open(index, window, cx);
                    })
                    .w(place.size.width)
                    .h(place.size.height)
                    .into_any_element();
                link.prepaint_as_root(place.origin, place.size.into(), window, cx);
                heard.push(link);
            }
            heard
        },
        |_, heard: Vec<AnyElement>, window, cx| {
            for mut link in heard {
                link.paint(window, cx);
            }
        },
    )
    .absolute()
    .size_0()
}

/// What a block is drawn with, passed down the tree.
struct Drawing<'a> {
    id: &'a ElementId,
    palette: Palette,
    copy: Option<(SharedString, SharedString)>,
    open: Opened,
    leading: Option<LeadingCode>,
    pictures: Option<CodePictures>,
    source: SharedString,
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

    /// What opens a link of the words.
    fn follows(&self) -> Follows {
        let open = Rc::clone(&self.open);
        let leading = self.leading.clone();
        Rc::new(move |target, window, cx| match target {
            Target::Address(address) => open(address, window, cx),
            Target::Code(code) => {
                if let Some(leading) = &leading {
                    (leading.open)(code, window, cx);
                }
            }
        })
    }

    /// A paragraph of `nodes`: its words, its looks and its links.
    fn words(&mut self, nodes: &[Node], window: &mut Window, cx: &mut App) -> AnyElement {
        let mut words = inline(nodes, &self.palette);
        if let Some(leading) = &self.leading {
            words.leading(&*leading.leads, &self.palette);
        }
        // Its words as a screen reader reads them: GPUI tells it nothing of drawn text by itself.
        let said = SharedString::from(words.text.clone());
        let names = words.link_names();
        let breaks = Breaks::of(&words.text);
        let marks = self.marks(&words.text).drawn(&breaks);
        let words = words.drawn(&breaks);
        let piece = self.piece(said.clone());
        let id = self.next_id("words");
        if words.links.is_empty() {
            let styled = styled(
                words.text,
                marks.over(words.looks, &self.palette),
                words.code,
                cx,
            );
            let telling = marks.telling(styled.layout());
            let layout = styled.layout().clone();
            return div()
                .id(id)
                .relative()
                .role(Role::Label)
                .aria_value(said)
                .child(choosable(styled, &layout, breaks, piece))
                .children(telling)
                .into_any_element();
        }
        let (ranges, targets): (Vec<_>, Vec<_>) = words.links.into_iter().unzip();
        // From the keys, a paragraph with links is one stop: ← → light one of its links, Enter or Space opens it.
        let focus = super::focus_of(&id, window, cx);
        let focused = focus.is_focused(window);
        let lit = window
            .use_keyed_state((id.clone(), "lit"), cx, |_, _| Rc::new(Cell::new(0usize)))
            .read(cx)
            .clone();
        let at = lit.get().min(ranges.len() - 1);
        let mut looks = words.looks;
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
        let styled = styled(words.text, marks.over(looks, &self.palette), words.code, cx);
        let telling = marks.telling(styled.layout());
        let layout = styled.layout().clone();
        let targets: Rc<[Target]> = targets.into();
        let open = self.follows();
        let heard = window.is_a11y_active().then(|| {
            let links = ranges.iter().cloned().zip(names).collect();
            let (open, targets) = (Rc::clone(&open), Rc::clone(&targets));
            heard_links(
                links,
                focused.then_some(at),
                &layout,
                move |link, window, cx| {
                    open(&targets[link], window, cx);
                },
            )
        });
        let (key_open, key_targets) = (Rc::clone(&open), Rc::clone(&targets));
        let words =
            InteractiveText::new(id.clone(), styled).on_click(ranges, move |index, window, cx| {
                // Chosen from one letter of a link to another, it is not clicked.
                if is_choosing(window, cx) {
                    return;
                }
                if let Some(target) = targets.get(index) {
                    cx.stop_propagation();
                    open(target, window, cx);
                }
            });
        let words = choosable(LinkedWords::new(words, said), &layout, breaks, piece);
        div()
            .id((id, "keys"))
            .relative()
            // Its words and its links stand in it side by side: a screen reader goes into no words it reads.
            .role(Role::Paragraph)
            .track_focus(&focus.tab_stop(true))
            .on_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let last = key_targets.len() - 1;
                let at = lit.get().min(last);
                match event.keystroke.key.as_str() {
                    "left" => lit.set(at.saturating_sub(1)),
                    "right" => lit.set((at + 1).min(last)),
                    "enter" | "space" => key_open(&key_targets[at], window, cx),
                    _ => return,
                }
                cx.stop_propagation();
                window.refresh();
            })
            .keyed_ring(focused, window, cx)
            .child(words)
            .children(heard)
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
            Node::Code(code) => self.code(code, cx),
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

    /// A block of code, or the picture the app has for it.
    fn code(&mut self, block: &Code, cx: &mut App) -> AnyElement {
        let id = self.next_id("code");
        let sought = self.sought.as_ref().map(|sought| sought.after(self.hits));
        // The code draws its places itself; here they are only counted.
        let found = self.marks(code_shown(block)).count() > 0;
        let begins = self.piece(SharedString::default());
        let code = SharedString::from(block.value.clone());
        let language = SharedString::from(block.lang.clone().unwrap_or_default());
        let view = CodeView::new(id.clone(), code.clone())
            .begins(begins.clone())
            .when_some(sought, CodeView::found)
            .language(language.clone())
            .flat(self.flat_code)
            .when_some(self.copy.clone(), |view, (name, done)| {
                view.copy(name, done)
            });
        let Some(pictures) = self.pictures.clone() else {
            return view.into_any_element();
        };
        // Its code is as good where it is only copied, and an app begins to draw what it is asked for.
        let shown = !is_only_read(cx);
        let asks = shown && !language.is_empty() && is_written(&self.source, block);
        let picture = asks.then(|| pictures.ask(&language, &code, cx)).flatten();
        PicturedCode {
            id,
            language,
            code,
            picture,
            pictures,
            found,
            begins,
            copy: self.copy.clone(),
            flat: self.flat_code,
            view,
        }
        .into_any_element()
    }

    /// A table of `rows`, the first its head, each column aligned as `align` says. A column is as wide as what stands
    /// in it; where there is no room for that, the short ones keep theirs and the long ones share the rest. The lines
    /// under the rows go across the whole room.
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
                            .debug_selector(move || format!("cell:{row}:{column}"))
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
        // Not the cells' own edges: the columns may end before the room does.
        let lines = (0..rows.len()).filter_map(|row| {
            // Counted from one.
            let start = i16::try_from(row).ok()?.checked_add(1)?;
            Some(
                div()
                    .debug_selector(move || format!("under-row:{row}"))
                    .absolute()
                    .row_start(start)
                    .row_end(start.saturating_add(1))
                    .left_0()
                    .right_0()
                    .bottom(px(-RULE))
                    .h(px(RULE))
                    .bg(line(&palette)),
            )
        });
        div()
            .id(self.next_id("table"))
            .role(Role::Table)
            .aria_row_count(rows.len())
            .aria_column_count(columns)
            .relative()
            .grid()
            .grid_cols_max_content(u16::try_from(columns).unwrap_or(u16::MAX))
            .gap_y(px(RULE))
            .pb(px(RULE))
            .children(lines)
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
            leading: self.leading,
            pictures: self.pictures,
            source: self.source.clone(),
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
        AppContext as _, Bounds, Context, IntoElement, Modifiers, ParentElement as _, Pixels,
        Render, Styled as _, TestAppContext, VisualTestContext, Window, WindowOptions, div, point,
        px,
    };
    use markdown::mdast::Node;
    use markdown::{ParseOptions, to_mdast};

    use super::{Inline, Markdown, Sought, Target, inline, opens_by_itself, text_of, texts_of};
    use crate::parts::WORDS;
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
        assert_eq!(
            words.links,
            vec![(21..29, Target::Address("https://a.de".into()))]
        );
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

    const LEADING: &str = "Read `src/a.rs:4` or [the page](https://a.de), not `cargo --all`, [`b.rs`](b) nor `/c.rs`.";

    #[gpui_kit::test]
    fn code_that_leads_somewhere_is_a_link_in_its_place_and_drawn_as_code(cx: &mut TestAppContext) {
        let palette = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            Palette::of(cx)
        });
        let plain = inline(&paragraph(LEADING), &palette);
        let mut words = inline(&paragraph(LEADING), &palette);
        words.leading(&|code| code.contains(".rs"), &palette);
        assert_eq!(words.text, plain.text, "copied and read as it is written");
        let targets: Vec<_> = words.links.iter().map(|(_, to)| to.clone()).collect();
        assert_eq!(
            targets,
            [
                Target::Code("src/a.rs:4".into()),
                Target::Address("https://a.de".into()),
                Target::Address("b".into()),
                Target::Code("/c.rs".into()),
            ],
            "code in a link is that link's"
        );
        assert_eq!(
            words.link_names(),
            ["src/a.rs:4", "the page", "b.rs", "/c.rs"]
        );
        let look = |words: &Inline, code: &str| {
            let at = words.text.find(code).expect("it stands there");
            let look = words.looks.iter().find(|(range, _)| range.start == at);
            look.expect("it has a look").1
        };
        let leads = look(&words, "src/a.rs:4");
        assert!(leads.underline.is_some());
        assert_eq!(leads.background_color, Some(palette.well));
        assert_eq!(look(&words, "cargo"), look(&plain, "cargo"), "as before");
        let mut none = inline(&paragraph(LEADING), &palette);
        none.leading(&|_| false, &palette);
        assert_eq!((none.links, none.looks), (plain.links, plain.looks));
    }

    #[test]
    fn a_link_without_words_is_called_by_where_it_leads() {
        let words = Inline {
            links: vec![(0..0, Target::Address("https://a.de".into()))],
            ..Inline::default()
        };
        assert_eq!(words.link_names(), ["https://a.de"]);
    }

    /// What a page with links and leading code opened, one after the other.
    struct Leading {
        opened: Rc<RefCell<Vec<String>>>,
    }

    impl Render for Leading {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (links, code) = (Rc::clone(&self.opened), Rc::clone(&self.opened));
            Markdown::new("leading", LEADING)
                .on_link(move |address, _, _| links.borrow_mut().push(format!("link {address}")))
                .on_code(
                    |code| code.contains(".rs"),
                    move |leads, _, _| code.borrow_mut().push(format!("code {leads}")),
                )
        }
    }

    fn leading(cx: &mut TestAppContext) -> (VisualTestContext, Rc<RefCell<Vec<String>>>) {
        let opened: Rc<RefCell<Vec<String>>> = Rc::default();
        let kept = Rc::clone(&opened);
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| Leading { opened: kept })
                })
            })
            .opened(cx)
            .0;
        (VisualTestContext::from_window(window, cx), opened)
    }

    #[gpui_kit::test]
    fn the_arrows_go_through_links_and_leading_code_alike_and_enter_opens_each(
        cx: &mut TestAppContext,
    ) {
        let (mut visual, opened) = leading(cx);
        visual
            .simulate_keystrokes("tab enter right space right enter right enter right enter left");
        visual.simulate_keystrokes("enter");
        assert_eq!(
            *opened.borrow(),
            [
                "code src/a.rs:4",
                "link https://a.de",
                "link b",
                "code /c.rs",
                "code /c.rs",
                "link b",
            ]
        );
        opened.borrow_mut().clear();
        // A press on the code opens it, too: it stands after "Read ".
        visual.simulate_click(point(px(60.), px(10.)), Modifiers::none());
        assert_eq!(*opened.borrow(), ["code src/a.rs:4"]);
    }

    #[gpui_kit::test]
    fn a_screen_reader_hears_the_words_and_every_link_and_where_the_keys_are(
        cx: &mut TestAppContext,
    ) {
        let (mut visual, _) = leading(cx);
        visual.simulate_accessibility_activation();
        visual.simulate_keystrokes("tab right");
        visual.run_until_parked();
        let tree = visual
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("a tree is built");
        let tree: serde_json::Value = serde_json::from_str(&tree).expect("it is JSON");
        let nodes = tree["nodes"].as_object().expect("nodes");
        let aria = |id: &str, what: &str| nodes[id]["aria"][what].as_str().unwrap_or_default();
        let of = |role: &str| -> Vec<&String> {
            let ids = nodes.keys().filter(|id| aria(id, "role") == role);
            ids.collect()
        };
        let mut links: Vec<_> = of("Link").iter().map(|id| aria(id, "label")).collect();
        links.sort_unstable();
        assert_eq!(links, ["/c.rs", "b.rs", "src/a.rs:4", "the page"]);
        let said: Vec<_> = of("Label").iter().map(|id| aria(id, "value")).collect();
        assert_eq!(
            said,
            ["Read src/a.rs:4 or the page, not cargo --all, b.rs nor /c.rs."]
        );
        let lit = tree["active_descendant_focus"]
            .as_str()
            .expect("one is lit");
        assert_eq!(aria(lit, "label"), "the page");
    }

    #[test]
    fn only_the_web_and_mail_open_by_themselves() {
        assert!(opens_by_itself("https://example.org"));
        assert!(opens_by_itself("MAILTO:a@b.de"));
        assert!(!opens_by_itself("file:///Applications/Calculator.app"));
        assert!(!opens_by_itself("smb://server/share"));
    }

    /// A page `wide` px wide with `source` on it.
    struct Sheet {
        source: &'static str,
        wide: Rc<Cell<f32>>,
    }

    impl Render for Sheet {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .w(px(self.wide.get()))
                .child(Markdown::new("page", self.source))
        }
    }

    /// A page of `source`, its words `scale` times their own size, and how wide it is.
    fn sheet(
        source: &'static str,
        scale: f32,
        cx: &mut TestAppContext,
    ) -> (VisualTestContext, Rc<Cell<f32>>) {
        let wide = Rc::new(Cell::new(600.));
        let kept = Rc::clone(&wide);
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                gpui_kit::component::Theme::update(cx, |theme| theme.font_size = px(WORDS * scale));
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| Sheet { source, wide: kept })
                })
            })
            .opened(cx)
            .0;
        (VisualTestContext::from_window(window, cx), wide)
    }

    fn at_width(
        width: f32,
        wide: &Cell<f32>,
        names: [&'static str; 5],
        visual: &mut VisualTestContext,
    ) -> [Bounds<Pixels>; 5] {
        wide.set(width);
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
        names.map(|name| visual.debug_bounds(name).expect("it is drawn"))
    }

    const CASES: &str = "| Case | Before | Now |\n|---|---|--:|\n\
        | The connection drops while the file is on its way | fails | retries |\n\
        | Refused | fails | fails |";

    /// Asserts that short columns are as wide as their words, these `scale` times their own size, however little room
    /// there is, and that the long one takes what they leave.
    fn short_columns_keep_their_room(scale: f32, cx: &mut TestAppContext) {
        let (mut visual, wide) = sheet(CASES, scale, cx);
        let names = [
            "cell:1:0",
            "cell:1:1",
            "cell:1:2",
            "cell:2:1",
            "under-row:1",
        ];
        let near = |one: Pixels, other: Pixels| (one - other).abs() <= px(1.);
        let room = 1200. * scale;
        let [_, before, now, one_line, under] = at_width(room, &wide, names, &mut visual);
        assert!(
            near(under.size.width, px(room)),
            "the line goes on to the end"
        );
        assert!(
            now.right() < px(room * 0.8),
            "nothing is stretched: {now:?}"
        );
        // At any width: a word that just fits its column does not break.
        for width in (0..60).map(|step| scale * (250. + step as f32 * 3.7)) {
            let [case, fails, retries, again, under] = at_width(width, &wide, names, &mut visual);
            assert!(
                near(fails.size.width, before.size.width),
                "{fails:?} {width}"
            );
            assert!(
                near(retries.size.width, now.size.width),
                "{retries:?} {width}"
            );
            assert_eq!(again.size.height, one_line.size.height, "{width}");
            assert!(
                case.size.height > one_line.size.height,
                "it breaks: {width}"
            );
            assert!(near(retries.right(), px(width)), "{retries:?} {width}");
            assert!(near(under.size.width, px(width)), "{under:?} {width}");
            assert!(near(under.top(), case.bottom()), "{under:?} {case:?}");
        }
    }

    #[gpui_kit::test]
    fn a_tables_short_columns_keep_their_room_and_the_long_one_takes_the_rest(
        cx: &mut TestAppContext,
    ) {
        short_columns_keep_their_room(1., cx);
    }

    #[gpui_kit::test]
    fn with_large_words_a_tables_short_columns_keep_their_room_too(cx: &mut TestAppContext) {
        short_columns_keep_their_room(2., cx);
    }

    #[gpui_kit::test]
    fn a_tables_long_columns_share_what_the_short_ones_leave(cx: &mut TestAppContext) {
        const TWO_LONG: &str = "| A | B | C |\n|---|---|---|\n\
            | What was found as the file was read again | No | What is done about it from now on, each time |\n\
            | averyveryverylongwordwithoutanyplacetobreakit | No | short |";
        let (mut visual, wide) = sheet(TWO_LONG, 1., cx);
        let names = [
            "cell:1:0",
            "cell:1:1",
            "cell:1:2",
            "cell:2:0",
            "under-row:2",
        ];
        for width in [160., 240., 400.] {
            let [one, short, other, word, under] = at_width(width, &wide, names, &mut visual);
            assert!(
                (one.size.width - other.size.width).abs() <= px(1.),
                "{one:?} {other:?}"
            );
            assert!(short.size.width < one.size.width);
            assert!(
                other.right() <= px(width + 0.5),
                "it stays in its room: {other:?}"
            );
            assert_eq!(word.size.width, one.size.width);
            assert!(
                (under.bottom() - word.bottom()).abs() <= px(2.),
                "{under:?}"
            );
        }
    }
}
