//! What is looked for in a text, marked where it stands ([`Sought`]): in Markdown ([`super::Markdown::found`]), in
//! code ([`super::CodeView::found`]) and in a conversation's message ([`super::ChatMessage::found`]). Every place wears
//! a faint ground of the ink, the one the reader is at the colours of what is chosen — never the accent.
//!
//! One rule finds what is counted and what is marked: letter for letter in any case, an accent with its letter or after
//! it, and room between two words stands for any room there. [`hits_in`] gives the places in a plain text,
//! [`super::Markdown::hits_in`] counts those in Markdown in the order they are drawn, so an app can say "3 von 7" and
//! tell which one is the third.

use std::ops::{Range, RangeInclusive};
use std::rc::Rc;

use gpui_kit::*;
use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_normalizer::properties::CanonicalCombiningClassMapBorrowed;

use super::breaks::Breaks;
use super::selecting::{Piece, choosable};
use crate::shell::Palette;

/// How strongly the ground of a place shows that is not the one the reader is at.
const HIT_GROUND: f32 = 0.16;

type Placed = Rc<dyn Fn(Bounds<Pixels>, &mut Window, &mut App)>;
type Looks = Vec<(Range<usize>, HighlightStyle)>;

/// What is looked for in a text that is drawn.
#[derive(Clone)]
pub struct Sought {
    words: SharedString,
    current: Option<usize>,
    placed: Option<Placed>,
}

impl Sought {
    /// Hits every place where `words` stand, as they were typed; none where there is nothing but room in them.
    pub fn new(words: impl Into<SharedString>) -> Self {
        Self {
            words: words.into(),
            current: None,
            placed: None,
        }
    }

    /// Which place the reader is at, the first being 0, counted within this one text ([`hits_in`],
    /// [`super::Markdown::hits_in`]): it is marked more strongly than the others.
    pub fn current(mut self, nth: usize) -> Self {
        self.current = Some(nth);
        self
    }

    /// Called with where the place the reader is at stands in the window, in every frame that draws it, while the
    /// frame is laid out: an app brings it [into sight](super::into_sight) in its scroll area, once for each place it
    /// goes to.
    pub fn on_place(
        mut self,
        placed: impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.placed = Some(Rc::new(placed));
        self
    }

    /// Which place of which words the reader is at.
    pub(super) fn at_place(&self) -> Option<(SharedString, usize)> {
        Some((self.words.clone(), self.current?))
    }

    /// Whether it looks for `words`.
    pub(super) fn is_for(&self, words: &SharedString) -> bool {
        self.words == *words
    }

    /// The words it looks for and their places in `text`, for a part that keeps them: a long text takes a while.
    pub(super) fn places(&self, text: &str) -> (SharedString, Rc<[Range<usize>]>) {
        (self.words.clone(), hits_in(text, &self.words).into())
    }

    /// The places in `text`, of which `counted` were met in the texts before it.
    pub(super) fn hits(&self, text: &str, counted: usize) -> Hits {
        self.at(self.places(text).1, counted)
    }

    /// The places `hits`, of which `counted` were met in the texts before.
    pub(super) fn at(&self, hits: Rc<[Range<usize>]>, counted: usize) -> Hits {
        let current = self
            .current
            .and_then(|current| current.checked_sub(counted))
            .and_then(|current| hits.get(current).cloned());
        Hits {
            hits,
            current,
            placed: self.placed.clone(),
        }
    }

    /// What is looked for in a text that comes after `counted` places.
    pub(super) fn after(&self, counted: usize) -> Self {
        Self {
            current: self
                .current
                .and_then(|current| current.checked_sub(counted)),
            ..self.clone()
        }
    }
}

/// The places in one text that is drawn.
#[derive(Clone, Default)]
pub(super) struct Hits {
    /// One after the other.
    hits: Rc<[Range<usize>]>,
    current: Option<Range<usize>>,
    placed: Option<Placed>,
}

impl Hits {
    /// How many there are.
    pub(super) fn count(&self) -> usize {
        self.hits.len()
    }

    /// The one the reader is at.
    pub(super) fn current(&self) -> Option<Range<usize>> {
        self.current.clone()
    }

    /// Those in the `line` of the text, counted from its beginning: one that goes on in the next line is marked in
    /// both, and told where it begins.
    pub(super) fn in_line(&self, line: &Range<usize>) -> Self {
        self.in_long_line(line, line.end)
    }

    /// Those in the `line` of the text that begin before `until`, counted from the line's beginning, and the one the
    /// reader is at wherever it stands in it.
    pub(super) fn in_long_line(&self, line: &Range<usize>, until: usize) -> Self {
        let within = |hit: &Range<usize>| {
            let (from, to) = (hit.start.max(line.start), hit.end.min(line.end));
            (from < to).then(|| from - line.start..to - line.start)
        };
        // A long text has many: only those near the line are looked at.
        let from = self.hits.partition_point(|hit| hit.end <= line.start);
        let near = self.hits[from..].iter().take_while(|hit| hit.start < until);
        let far = self.current.iter().filter(|hit| hit.start >= until);
        Self {
            hits: near.chain(far).filter_map(within).collect(),
            current: self.current.as_ref().and_then(within),
            placed: self.placed.clone().filter(|_| {
                self.current
                    .as_ref()
                    .is_some_and(|hit| hit.start >= line.start)
            }),
        }
    }

    /// Those in the text as it is drawn, with the signs that say where its lines break.
    pub(super) fn drawn(self, breaks: &Breaks) -> Self {
        self.set_as(|hit| breaks.range(hit))
    }

    /// Those in the text as it is drawn, `place` saying where a stretch of it stands there.
    pub(super) fn set_as(self, place: impl Fn(&Range<usize>) -> Range<usize>) -> Self {
        Self {
            hits: self.hits.iter().map(&place).collect(),
            current: self.current.as_ref().map(&place),
            ..self
        }
    }

    /// `looks`, one after the other, with the marks laid over them. GPUI's own way to merge two lists takes what
    /// overlaps in no order of its own, and a mark over code would be there or not.
    pub(super) fn over(&self, looks: Looks, palette: &Palette) -> Looks {
        if self.hits.is_empty() {
            return looks;
        }
        let mut edges: Vec<usize> = looks
            .iter()
            .map(|(range, _)| range)
            .chain(self.hits.iter())
            .flat_map(|range| [range.start, range.end])
            .collect();
        edges.sort_unstable();
        edges.dedup();
        // Both lists go from the front to the back: each stretch is looked for from where the last was found.
        let (mut looks, mut hits) = (looks.iter().peekable(), self.hits.iter().peekable());
        edges
            .windows(2)
            .filter_map(|edge| {
                let (from, to) = (edge[0], edge[1]);
                while looks.next_if(|(range, _)| range.end <= from).is_some() {}
                while hits.next_if(|hit| hit.end <= from).is_some() {}
                let look = looks.peek().filter(|(range, _)| range.start <= from);
                let hit = hits.peek().filter(|hit| hit.start <= from);
                let look = look.map(|(_, look)| *look);
                match hit {
                    Some(hit) => {
                        let current = self.current.as_ref() == Some(*hit);
                        Some((from..to, marked(look.unwrap_or_default(), current, palette)))
                    }
                    None => look.map(|look| (from..to, look)),
                }
            })
            .collect()
    }

    /// What tells where the place the reader is at stands, for laying beside the text set in `layout`, in an element
    /// that holds both; `None` where it is not in this text or nobody asked.
    pub(super) fn telling(&self, layout: &TextLayout) -> Option<AnyElement> {
        let (hit, placed) = (self.current.clone()?, self.placed.clone()?);
        let layout = layout.clone();
        let tells = canvas(
            // Laid out after the text beside it: its lines are this frame's.
            move |_, window, cx| {
                if let Some(bounds) = place_of(&hit, &layout) {
                    placed(bounds, window, cx);
                }
            },
            |_, (), _, _| {},
        );
        Some(tells.absolute().size_0().into_any_element())
    }
}

/// `look` in the colours of a place that was found, the one the reader is at or another.
fn marked(look: HighlightStyle, current: bool, palette: &Palette) -> HighlightStyle {
    if !current {
        return HighlightStyle {
            background_color: Some(palette.ink.opacity(HIT_GROUND)),
            ..look
        };
    }
    HighlightStyle {
        color: Some(palette.chosen_ink),
        background_color: Some(palette.chosen),
        // A link's line in the ink would vanish on that ground.
        underline: look.underline.map(|line| UnderlineStyle {
            color: Some(palette.chosen_ink),
            ..line
        }),
        ..look
    }
}

/// Where `hit` stands in the window: over several lines, as wide as the text.
pub(super) fn place_of(hit: &Range<usize>, layout: &TextLayout) -> Option<Bounds<Pixels>> {
    let (from, to) = (
        layout.position_for_index(hit.start)?,
        layout.position_for_index(hit.end)?,
    );
    let line = layout.line_height();
    let text = layout.bounds();
    Some(if from.y == to.y {
        Bounds::from_corners(from, point(to.x, to.y + line))
    } else {
        Bounds::from_corners(point(text.left(), from.y), point(text.right(), to.y + line))
    })
}

/// Words as they were typed, with the places marked: a plain text's, not Markdown's. A screen reader reads them as
/// [`super::words`].
pub(super) fn marked_words(
    id: impl Into<ElementId>,
    piece: Piece,
    marks: Hits,
    palette: &Palette,
) -> AnyElement {
    let text = piece.text.clone();
    chosen_words(piece, marks, palette)
        .id(id)
        .role(Role::Label)
        .aria_value(text)
        .into_any_element()
}

/// [`marked_words`] in a part that says itself what stands in it.
pub(super) fn chosen_words(piece: Piece, marks: Hits, palette: &Palette) -> Div {
    let (styled, breaks, telling) = set(&piece.text, marks, palette);
    let layout = styled.layout().clone();
    div()
        .relative()
        .child(choosable(styled, &layout, breaks, piece))
        .children(telling)
}

/// [`chosen_words`] that cannot be chosen.
pub(super) fn with_marks(text: &str, marks: Hits, palette: &Palette) -> Div {
    let (styled, _, telling) = set(text, marks, palette);
    div().relative().child(styled).children(telling)
}

/// `text` with the places marked, the signs its lines break by, and what tells where the current place stands.
fn set(text: &str, marks: Hits, palette: &Palette) -> (StyledText, Breaks, Option<AnyElement>) {
    let breaks = Breaks::of(text);
    let marks = marks.drawn(&breaks);
    let styled =
        StyledText::new(breaks.text.clone()).with_highlights(marks.over(Looks::new(), palette));
    let telling = marks.telling(styled.layout());
    (styled, breaks, telling)
}

/// Where `words` stand in `text`, in bytes, one after the other and none over another: letter for letter in any case,
/// an accent written with its letter or after it — as macOS names its files —, room between two words standing for any
/// room there — a line's end, too. None where `words` are nothing but room.
///
/// ```
/// use schimmer::parts::hits_in;
///
/// assert_eq!(hits_in("The Retry; the\n  retry", "the retry"), [0..9, 11..22]);
/// assert_eq!(hits_in("u\u{308}ber", "über"), [0..6]);
/// ```
pub fn hits_in(text: &str, words: &str) -> Vec<Range<usize>> {
    let letters = Letters::new();
    let words: Vec<&str> = words.split_whitespace().collect();
    let sought: Vec<char> = letters.apart(&words.join(" ")).collect();
    if sought.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    let mut from = 0;
    while from < text.len() {
        match letters.reaches(&sought, &text[from..]) {
            Some(length) => {
                hits.push(from..from + length);
                from += length;
            }
            None => from += letters.first(&text[from..]).len(),
        }
    }
    hits
}

/// Whether `sign` stands above or below the letter before it.
pub(super) fn is_accent(sign: char) -> bool {
    sign >= FIRST_ACCENT && CanonicalCombiningClassMapBorrowed::new().get_u8(sign) != 0
}

/// The first sign that may belong to the letter before it: nothing in Latin, Greek or Cyrillic letters stands above it.
const FIRST_ACCENT: char = '\u{300}';
/// The vowels and last consonants of Korean syllables written apart: each belongs to the consonant before it.
const HANGUL_PARTS: RangeInclusive<char> = '\u{1160}'..='\u{11ff}';

/// Reads a text letter by letter, each with its accents, however they are written.
struct Letters {
    apart: DecomposingNormalizerBorrowed<'static>,
    classes: CanonicalCombiningClassMapBorrowed<'static>,
}

impl Letters {
    fn new() -> Self {
        Self {
            apart: DecomposingNormalizerBorrowed::new_nfd(),
            classes: CanonicalCombiningClassMapBorrowed::new(),
        }
    }

    /// The letter `text` begins with, in small, where one look tells that it is one byte and carries no accent: in
    /// ASCII with ASCII after it. Nearly every letter of code is, and taking each apart takes long in a large file.
    fn plain(text: &str) -> Option<char> {
        let (letter, rest) = text.as_bytes().split_first()?;
        let alone = letter.is_ascii() && rest.first().is_none_or(u8::is_ascii);
        alone.then(|| char::from(letter.to_ascii_lowercase()))
    }

    /// The letter `text` begins with, its accents with it.
    fn first<'a>(&self, text: &'a str) -> &'a str {
        if Self::plain(text).is_some() {
            return &text[..1];
        }
        let belongs = |sign: char| {
            sign >= FIRST_ACCENT && (self.classes.get_u8(sign) != 0 || HANGUL_PARTS.contains(&sign))
        };
        let end = text
            .char_indices()
            .skip(1)
            .find(|(_, sign)| !belongs(*sign))
            .map_or(text.len(), |(at, _)| at);
        &text[..end]
    }

    /// The signs of `text` in small letters, every accent after its letter and in one order.
    fn apart<'a>(&'a self, text: &'a str) -> impl Iterator<Item = char> + 'a {
        self.apart.normalize_iter(text.chars()).map(lower)
    }

    /// How far `sought` reaches into `text` where it begins there: whole letters only, so "u" is not found in "ü".
    fn reaches(&self, sought: &[char], text: &str) -> Option<usize> {
        let mut rest = text;
        let mut wanted = 0;
        while let Some(next) = sought.get(wanted) {
            if *next == ' ' {
                let after = rest.trim_start();
                if after.len() == rest.len() {
                    return None;
                }
                (rest, wanted) = (after, wanted + 1);
                continue;
            }
            if let Some(letter) = Self::plain(rest) {
                if *next != letter {
                    return None;
                }
                (rest, wanted) = (&rest[1..], wanted + 1);
                continue;
            }
            let letter = self.first(rest);
            if letter.is_empty() {
                return None;
            }
            for sign in self.apart(letter) {
                if sought.get(wanted) != Some(&sign) {
                    return None;
                }
                wanted += 1;
            }
            rest = &rest[letter.len()..];
        }
        Some(text.len() - rest.len())
    }
}

/// The small letter of `letter`; itself where that would be more than one.
fn lower(letter: char) -> char {
    let mut small = letter.to_lowercase();
    match (small.next(), small.next()) {
        (Some(one), None) => one,
        _ => letter,
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{FontWeight, HighlightStyle, TestAppContext};

    use super::{HIT_GROUND, Sought, hits_in};
    use crate::shell::Palette;

    fn found<'a>(words: &str, text: &'a str) -> Vec<&'a str> {
        let hits = hits_in(text, words);
        hits.into_iter().map(|hit| &text[hit]).collect()
    }

    #[test]
    fn words_are_found_in_any_case_and_over_any_room_between_them() {
        assert_eq!(
            found("the retry", "The Retry; the\n   retry. thereTry"),
            ["The Retry", "the\n   retry"]
        );
        assert_eq!(found("ärger", "Ärger über ÄRGER"), ["Ärger", "ÄRGER"]);
        assert_eq!(found("aa", "aaaaa"), ["aa", "aa"], "one after the other");
        assert_eq!(found("a b", "a "), Vec::<&str>::new());
        assert_eq!(found(" end ", "the end"), ["end"]);
        // A letter whose small one is two keeps its own place.
        assert_eq!(found("x", "İİx"), ["x"]);
        assert_eq!(found(" \n", "a b"), Vec::<&str>::new());
    }

    #[test]
    fn a_letter_is_found_however_its_accents_are_written() {
        let apart = "u\u{308}ber U\u{308}bung, über";
        assert_eq!(
            found("über", apart),
            ["u\u{308}ber", "über"],
            "apart in the text, or as one"
        );
        assert_eq!(
            found("u\u{308}b", apart).len(),
            3,
            "apart in what is sought"
        );
        assert_eq!(found("ub", apart), Vec::<&str>::new(), "u is not ü");
        assert_eq!(
            found("u", "u\u{308} ü u"),
            ["u"],
            "nor where nothing follows"
        );
        // Two accents on one letter, in either order.
        assert_eq!(found("\u{1ed9}", "o\u{302}\u{323}").len(), 1);
        assert_eq!(found("\u{1ed9}", "o\u{323}\u{302}").len(), 1);
        // A Korean syllable, as one sign and in its parts.
        assert_eq!(
            found("한글", "\u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af}").len(),
            1
        );
        assert_eq!(found("하", "\u{1112}\u{1161}\u{11ab}").len(), 0);
    }

    #[test]
    fn the_place_the_reader_is_at_is_counted_over_the_texts_before() {
        let sought = Sought::new("a").current(2);
        assert_eq!(sought.hits("a b a", 0).current, None, "the third is none");
        assert_eq!(sought.hits("a b a", 1).current, Some(4..5));
        assert_eq!(sought.hits("a b a", 3).current, None, "it was before");
        assert_eq!(sought.after(2).hits("a", 0).current, Some(0..1));
    }

    #[test]
    fn a_place_over_two_lines_is_marked_in_both() {
        let text = "let a\nb = 1";
        let marks = Sought::new("a b").current(0).hits(text, 0);
        let first = marks.in_line(&(0..5));
        assert_eq!((first.count(), first.current), (1, Some(4..5)));
        let second = marks.in_line(&(6..11));
        assert_eq!((second.count(), second.current), (1, Some(0..1)));
    }

    #[gpui_kit::test]
    fn a_mark_lies_over_the_looks_and_leaves_the_rest_as_it_is(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::install(cx);
            let palette = Palette::of(cx);
            let code = HighlightStyle {
                background_color: Some(palette.well),
                font_weight: Some(FontWeight::SEMIBOLD),
                ..HighlightStyle::default()
            };
            // "ab cd ab": the code is "b cd a".
            let marks = Sought::new("ab").current(1).hits("ab cd ab", 0);
            let over = marks.over(vec![(1..7, code)], &palette);
            let ranges: Vec<_> = over.iter().map(|(range, _)| range.clone()).collect();
            assert_eq!(ranges, [0..1, 1..2, 2..6, 6..7, 7..8]);
            let grounds: Vec<_> = over.iter().map(|(_, look)| look.background_color).collect();
            let faint = Some(palette.ink.opacity(HIT_GROUND));
            let at = Some(palette.chosen);
            assert_eq!(grounds, [faint, faint, Some(palette.well), at, at]);
            assert_eq!(over[1].1.font_weight, code.font_weight, "its weight stays");
            assert_eq!(over[4].1.color, Some(palette.chosen_ink));
        });
    }
}
