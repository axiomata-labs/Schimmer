//! Lines of code, as a diff, an editor and the code view draw them: the kinds of their words ([`Token`]) and where
//! each stands ([`Span`]), told apart by the palette in one place; tabs shown as spaces; and ranges an app gives — of
//! words, of marks — made safe before they are drawn, so a range past a line's end or inside a character is cut to
//! what the line holds, never a panic.

use std::ops::Range;
use std::sync::OnceLock;

use gpui_kit::{
    FontStyle, FontWeight, HighlightStyle, Hsla, Rgba, SharedString, UnderlineStyle,
    combine_highlights, px,
};
use serde::Deserialize;

use crate::shell::Palette;

/// How many spaces a tab is shown as.
pub(crate) const TAB: usize = 4;
/// How strongly a type and punctuation show, of the ink: a little and much quieter, so keywords and names keep the
/// eye.
const TYPE_INK: f32 = 0.86;
const PUNCTUATION_INK: f32 = 0.62;
/// How strongly a bit of code in prose (Markdown's `code`) is grounded, of the ink.
const CODE_GROUND: f32 = 0.08;
/// How strongly chosen text shows: the ink, faint — neutral, as every choice is.
pub(super) const CHOSEN_WASH: f32 = 0.22;
/// How thick a link's line is, px.
const LINK_LINE: f32 = 1.;
/// How many colours brackets go round in, deeper ones starting again.
pub(crate) const BRACKET_COLOURS: u8 = 3;

/// The kind of a word of code. An app maps its grammar's names (tree-sitter's captures, say) onto these; the colour
/// comes from the theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Token {
    /// What has no kind of its own.
    #[default]
    Plain,
    /// A word of the language: `fn`, `if`, `return`.
    Keyword,
    /// A string, a character.
    String,
    /// A comment.
    Comment,
    /// A number.
    Number,
    /// The name of a type.
    Type,
    /// The name of a function.
    Function,
    /// The name of a variable, a field, a parameter.
    Variable,
    /// A constant: `true`, `None`, `MAX`.
    Constant,
    /// An operator: `+`, `=>`, `&&`.
    Operator,
    /// Brackets, commas and the like.
    Punctuation,
    /// An attribute, an annotation: `#[derive]`, `@Override`.
    Attribute,
    /// A tag of markup: `<div>`.
    Tag,
    /// A property, a key: a field after a dot, a key of JSON, YAML or TOML.
    Property,
    /// A heading of prose: Markdown's `# Title`.
    Heading,
    /// A link in prose, or an address.
    Link,
    /// Emphasised prose: Markdown's `*word*`.
    Emphasis,
    /// A bit of code in prose: Markdown's `` `code` ``.
    Code,
    /// A bracket, `depth` pairs deep (from 0): the depths go round in three colours.
    Bracket(u8),
}

/// The colours of code beyond the look's own, for one theme (`theme.json`, under `code`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct CodeColours {
    /// A bracket's colour by its depth, round and round.
    pub brackets: [Hsla; BRACKET_COLOURS as usize],
    /// A property's colour.
    pub property: Hsla,
    /// What informs: a mark of the kind, a line under it.
    #[cfg_attr(not(feature = "editor"), allow(dead_code))]
    pub info: Hsla,
}

/// The theme file as far as code reads it.
#[derive(Deserialize)]
struct File {
    themes: Vec<Theme>,
}

#[derive(Deserialize)]
struct Theme {
    mode: String,
    code: Option<Colours>,
}

#[derive(Deserialize)]
struct Colours {
    brackets: Vec<String>,
    property: String,
    info: String,
}

/// The colours of code on the dark theme, or the light one: read once from the theme file.
pub(crate) fn code_colours(dark: bool) -> &'static CodeColours {
    static COLOURS: OnceLock<(CodeColours, CodeColours)> = OnceLock::new();
    let (dark_colours, light_colours) = COLOURS.get_or_init(|| {
        let file: File =
            serde_json::from_str(crate::theme::THEMES).expect("the embedded theme file parses");
        // The theme file is embedded: a missing or broken colour fails the first test, not an app.
        let hex = |hex: &str| Hsla::from(Rgba::try_from(hex).expect("a code colour is #rrggbb"));
        let of = |mode: &str| {
            let colours = file
                .themes
                .iter()
                .find(|theme| theme.mode == mode)
                .and_then(|theme| theme.code.as_ref())
                .filter(|colours| colours.brackets.len() == usize::from(BRACKET_COLOURS))
                .expect("each theme has its colours of code");
            let mut brackets = [Hsla::default(); BRACKET_COLOURS as usize];
            for (slot, colour) in brackets.iter_mut().zip(&colours.brackets) {
                *slot = hex(colour);
            }
            CodeColours {
                brackets,
                property: hex(&colours.property),
                info: hex(&colours.info),
            }
        };
        (of("dark"), of("light"))
    });
    if dark { dark_colours } else { light_colours }
}

impl Token {
    /// How a word of this kind looks on `palette`: one table for every part that shows code, and the app's scheme of
    /// code over it ([`crate::shell::code_theme`]).
    pub(crate) fn look(self, palette: &Palette) -> HighlightStyle {
        let library = self.library_look(palette);
        match palette.code.look(self) {
            Some(look) => look.over(library),
            None => library,
        }
    }

    /// How a word of this kind looks on `palette` by the library's own table.
    fn library_look(self, palette: &Palette) -> HighlightStyle {
        let colour = |color: Hsla| HighlightStyle {
            color: Some(color),
            ..Default::default()
        };
        match self {
            Token::Plain | Token::Variable => HighlightStyle::default(),
            Token::Keyword => HighlightStyle {
                font_weight: Some(FontWeight::SEMIBOLD),
                ..Default::default()
            },
            Token::String => colour(palette.success),
            Token::Number | Token::Constant => colour(palette.warning),
            Token::Comment => HighlightStyle {
                color: Some(palette.quiet),
                font_style: Some(FontStyle::Italic),
                ..Default::default()
            },
            Token::Type => HighlightStyle {
                color: Some(palette.ink.opacity(TYPE_INK)),
                font_weight: Some(FontWeight::MEDIUM),
                ..Default::default()
            },
            Token::Function => HighlightStyle {
                font_weight: Some(FontWeight::MEDIUM),
                ..Default::default()
            },
            Token::Operator | Token::Punctuation => colour(palette.ink.opacity(PUNCTUATION_INK)),
            // Neither wears the colour of danger: in a diff it says removed.
            Token::Attribute => colour(palette.quiet),
            Token::Tag => HighlightStyle {
                font_weight: Some(FontWeight::SEMIBOLD),
                ..Default::default()
            },
            Token::Property => colour(code_colours(palette.dark).property),
            Token::Heading => HighlightStyle {
                font_weight: Some(FontWeight::BOLD),
                ..Default::default()
            },
            // As a link elsewhere: the ink, underlined — never the accent.
            Token::Link => HighlightStyle {
                underline: Some(UnderlineStyle {
                    thickness: px(LINK_LINE),
                    color: None,
                    wavy: false,
                }),
                ..Default::default()
            },
            Token::Emphasis => HighlightStyle {
                font_style: Some(FontStyle::Italic),
                ..Default::default()
            },
            Token::Code => HighlightStyle {
                background_color: Some(palette.ink.opacity(CODE_GROUND)),
                ..Default::default()
            },
            Token::Bracket(depth) => {
                let brackets = code_colours(palette.dark).brackets;
                colour(brackets[usize::from(depth % BRACKET_COLOURS)])
            }
        }
    }
}

/// Where a word of a kind stands in its line: a range of bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    /// The bytes of the line it takes.
    pub range: Range<usize>,
    /// Its kind.
    pub token: Token,
}

impl Span {
    /// The bytes `range` of a line, of the kind `token`.
    pub fn new(range: Range<usize>, token: Token) -> Self {
        Self { range, token }
    }
}

/// The sign at the end of a line that is not drawn to its end.
const GOES_ON: &str = "…";

/// A line as it is drawn: its tabs as spaces, and where each tab stood in the line given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Shown {
    pub text: SharedString,
    /// The byte offsets of the tabs in the line as given, in order.
    tabs: Vec<usize>,
    /// Where the line drawn ends before the one given does, in bytes of the line given, and how long that is.
    cut: Option<(usize, usize)>,
}

impl Shown {
    /// `line` to be drawn. An empty line is drawn as one space, so it keeps its height; a line break in it — the end
    /// of a line as a diff library leaves it — as a space, byte for byte, so the row stays one line high.
    pub fn new(line: &SharedString) -> Self {
        let tabs: Vec<usize> = line.match_indices('\t').map(|(at, _)| at).collect();
        let breaks = line.contains(['\n', '\r']);
        let text = if line.is_empty() {
            SharedString::new_static(" ")
        } else if tabs.is_empty() && !breaks {
            line.clone()
        } else {
            SharedString::from(
                line.replace(['\n', '\r'], " ")
                    .replace('\t', &" ".repeat(TAB)),
            )
        };
        Self {
            text,
            tabs,
            cut: None,
        }
    }

    /// `line` to be drawn, but no more than `most` characters of it, and then the sign that it goes on: to set a line
    /// of a million takes long, and nobody reads it. The sign stands for the rest: chosen, the rest is.
    pub fn up_to(most: usize, line: &SharedString) -> Self {
        // A line with no more bytes has no more characters.
        let end = (line.len() > most)
            .then(|| line.char_indices().nth(most))
            .flatten();
        let Some((end, _)) = end else {
            return Self::new(line);
        };
        let begins = Self::new(&line[..end].to_owned().into());
        Self {
            text: format!("{}{GOES_ON}", begins.text).into(),
            cut: Some((end, line.len())),
            ..begins
        }
    }

    /// Where byte `at` of the line as given stands in the line drawn.
    pub fn to_shown(&self, at: usize) -> usize {
        if self.cut.is_some_and(|(end, _)| at > end) {
            return self.text.len();
        }
        at + self.tabs.iter().take_while(|tab| **tab < at).count() * (TAB - 1)
    }

    /// Where the stretch `range` of the line as given stands in the line drawn; the sign stands for one past the cut.
    pub fn place(&self, range: &Range<usize>) -> Range<usize> {
        let start = self
            .cut
            .map_or(range.start, |(end, _)| range.start.min(end));
        self.to_shown(start)..self.to_shown(range.end)
    }

    /// Which byte of the line as given byte `at` of the line drawn belongs to: a place inside a tab's spaces is the
    /// tab's start, or its end from its middle on.
    pub fn to_given(&self, at: usize) -> usize {
        if let Some((end, whole)) = self.cut
            && at > self.to_shown(end)
        {
            return whole;
        }
        let mut shift = 0;
        for &tab in &self.tabs {
            let start = tab + shift;
            if at < start {
                break;
            }
            if at < start + TAB {
                return if at - start >= TAB / 2 { tab + 1 } else { tab };
            }
            shift += TAB - 1;
        }
        at - shift
    }
}

/// `range` cut to what `text` holds: within its length, its ends on the starts of characters; `None` where nothing
/// is left of it.
pub(crate) fn kept(range: &Range<usize>, text: &str) -> Option<Range<usize>> {
    let floor = |at: usize| {
        let mut at = at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        at
    };
    let (start, end) = (floor(range.start), floor(range.end));
    (start < end).then_some(start..end)
}

/// `ranges` of the line as given, safe and in order, laid on the line drawn: each cut to the line, none reaching
/// into the one before.
pub(crate) fn laid<T: Clone>(
    ranges: impl IntoIterator<Item = (Range<usize>, T)>,
    given: &str,
    shown: &Shown,
) -> Vec<(Range<usize>, T)> {
    let mut kept_ranges: Vec<(Range<usize>, T)> = ranges
        .into_iter()
        .filter_map(|(range, what)| kept(&range, given).map(|range| (range, what)))
        .collect();
    kept_ranges.sort_by_key(|(range, _)| range.start);
    let mut reached = 0;
    let mut out = Vec::with_capacity(kept_ranges.len());
    for (range, what) in kept_ranges {
        let start = range.start.max(reached);
        if start >= range.end {
            continue;
        }
        reached = range.end;
        let drawn = shown.to_shown(start)..shown.to_shown(range.end);
        // Past the end of what is drawn there is nothing to lay it on.
        if !drawn.is_empty() {
            out.push((drawn, what));
        }
    }
    out
}

/// `looks` of a line drawn, with the `chosen` text over them, in bytes of the line as given.
pub(super) fn chosen_over(
    looks: Vec<(Range<usize>, HighlightStyle)>,
    given: &str,
    shown: &Shown,
    chosen: Option<(Range<usize>, Hsla)>,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let chosen = laid(chosen.map(grounded), given, shown);
    combine_highlights(looks, chosen).collect()
}

/// A range on a ground of its colour.
fn grounded((range, colour): (Range<usize>, Hsla)) -> (Range<usize>, HighlightStyle) {
    let ground = HighlightStyle {
        background_color: Some(colour),
        ..Default::default()
    };
    (range, ground)
}

/// The highlights of a line drawn: its words' kinds, over them `marks` (a background each — changed words, found
/// words), and over those the `chosen` text, each in bytes of the line as given. Three layers, so a choice reaching
/// into a mark is drawn whole.
pub(crate) fn highlights(
    given: &str,
    shown: &Shown,
    spans: &[Span],
    marks: impl IntoIterator<Item = (Range<usize>, Hsla)>,
    chosen: Option<(Range<usize>, Hsla)>,
    palette: &Palette,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let words = laid(
        spans
            .iter()
            .filter(|span| span.token != Token::Plain)
            .map(|span| (span.range.clone(), span.token.look(palette))),
        given,
        shown,
    );
    let marks = laid(marks.into_iter().map(grounded), given, shown);
    let marked = combine_highlights(words, marks).collect();
    chosen_over(marked, given, shown, chosen)
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use gpui_kit::SharedString;

    use super::{Shown, TAB, kept, laid};

    #[test]
    fn a_range_is_cut_to_the_line_and_to_its_characters() {
        assert_eq!(kept(&(2..10), "abcd"), Some(2..4));
        assert_eq!(kept(&(5..9), "abcd"), None);
        let backwards = Range { start: 3, end: 1 };
        assert_eq!(kept(&backwards, "abcd"), None);
        // "ä" takes the bytes 1 and 2: a range from inside it starts at the character, one ending inside it ends
        // before it.
        assert_eq!(kept(&(2..4), "aäb"), Some(1..4));
        assert_eq!(kept(&(0..2), "aäb"), Some(0..1));
    }

    #[test]
    fn tabs_are_shown_as_spaces_and_found_again() {
        let shown = Shown::new(&"\tx\ty".into());
        assert_eq!(shown.text.as_ref(), format!("{0}x{0}y", " ".repeat(TAB)));
        assert_eq!(shown.to_shown(1), TAB);
        assert_eq!(shown.to_shown(3), 2 * TAB + 1);
        assert_eq!(shown.to_given(TAB), 1);
        assert_eq!(shown.to_given(1), 0, "the first half of a tab is its start");
        assert_eq!(shown.to_given(TAB - 1), 1, "its second half its end");
        assert_eq!(shown.to_given(2 * TAB + 1), 3);
        assert_eq!(
            Shown::new(&"".into()).text.as_ref(),
            " ",
            "an empty line keeps its height"
        );
        assert_eq!(
            Shown::new(&"a\r\n".into()).text.as_ref(),
            "a  ",
            "a line break stays on the line"
        );
    }

    #[test]
    fn a_line_too_long_to_draw_ends_with_a_sign_that_stands_for_the_rest() {
        let line = "a\tüb and more".into();
        assert_eq!(Shown::up_to(40, &line), Shown::new(&line), "short enough");
        let cut = Shown::up_to(4, &line);
        assert_eq!(cut.text.as_ref(), "a    üb…");
        let end = "a\tüb".len();
        let drawn = "a    üb".len();
        assert_eq!((cut.to_shown(end), cut.to_given(drawn)), (drawn, end));
        assert_eq!(cut.to_shown(line.len()), cut.text.len());
        assert_eq!(cut.to_given(cut.text.len()), line.len(), "all the rest");
        assert_eq!(cut.place(&(0..2)), 0..5);
        let sign = drawn..cut.text.len();
        assert_eq!(cut.place(&(8..11)), sign, "past the cut");
        let given: &str = &line;
        let laid = laid([(0..1, 'a'), (3..9, 'b'), (10..12, 'c')], given, &cut);
        assert_eq!(laid, vec![(0..1, 'a'), (5..cut.text.len(), 'b')]);
        // As many characters as may be drawn, in more bytes.
        let wide: SharedString = "üüü".into();
        assert_eq!(Shown::up_to(3, &wide), Shown::new(&wide));
    }

    #[test]
    fn ranges_laid_on_a_line_never_overlap() {
        let shown = Shown::new(&"abcdef".into());
        let laid = laid([(3..5, 'b'), (0..4, 'a'), (9..12, 'c')], "abcdef", &shown);
        assert_eq!(laid, vec![(0..4, 'a'), (4..5, 'b')]);
    }
}
