//! A file to read ([`FileView`]): its lines with their numbers, told apart by language, some of them marked, one gone
//! to. It stands on the ground of [`super::DiffView`] — a file is a diff in which nothing changed, with one column of
//! numbers — and shares its list, which builds only the lines in sight, its keys, the text chosen in it and how long
//! lines are scrolled across or broken. What takes a while over a large file is done once and kept: where its lines
//! are, the kinds of its words, where the words looked for stand.
//!
//! Keys: the view is one stop for the Tab key and holds a current line, marked by an upright line of ink. ↑ ↓ Page Up
//! Page Down Home End move it, ← → scroll across. A drag chooses text, a double click a word; ⌘C copies what is chosen
//! as it stands in the file, its lines' ends with it, ⌘A chooses everything, Esc lets it go. A screen reader hears each
//! line with its number ("line 42: …").

use std::cell::RefCell;
use std::ops::{Range, RangeInclusive};
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::*;

use super::code::tokens;
use super::diff::{Change, DiffLine, DiffPlace, DiffRow, DiffView};
use super::lines::{Span, Token, kept};
use super::sought::{Hits, Sought};

/// How many characters of a line are drawn at most: a line of a file made by a machine may hold all of it. It ends
/// with a sign that it goes on, and is copied whole.
pub(super) const LONGEST: usize = 5_000;

/// Where the reader stands in a [`FileView`], for an app that moves it. The app keeps it, hands it to the view with
/// [`FileView::track`] and asks it from a handler; what is asked shows in the next frame, so the app draws again. What
/// is asked before the view was first drawn counts too: a file opens at the line it was opened for. Lines are counted
/// from 1, as their numbers are.
#[derive(Clone, Default)]
pub struct FilePlace(DiffPlace);

impl FilePlace {
    /// Where the view opens: at its top.
    pub fn new() -> Self {
        Self::default()
    }

    /// Goes to line `line`: it begins at the top of the view, or as far up as the end allows, and is the current one.
    /// A line past the end is the last.
    pub fn go_to(&self, line: u32) {
        self.0.go_to(row_of(line));
    }

    /// Brings line `line` into sight, no further than it takes, and makes it the current one.
    pub fn reach(&self, line: u32) {
        self.0.reach(row_of(line));
    }

    /// Scrolls by `lines`, down where it is more than nothing.
    pub fn scroll_lines(&self, lines: f32) {
        self.0.scroll_lines(lines);
    }

    /// Scrolls by `pages`, each as high as the view, down where it is more than nothing.
    pub fn scroll_pages(&self, pages: f32) {
        self.0.scroll_pages(pages);
    }

    /// The line at the top of the view when it was last drawn; none before.
    pub fn top(&self) -> Option<u32> {
        self.0.top().map(number_of)
    }

    /// The line the reader is on when the view was last drawn: the one pressed, walked to with the keys, found or gone
    /// to last; none before. An app that opens the file elsewhere opens it there.
    pub fn current(&self) -> Option<u32> {
        self.0.current().map(number_of)
    }
}

/// The row line `line` stands in: rows are counted from 0. There is no line 0; it is taken for the first.
fn row_of(line: u32) -> usize {
    line.saturating_sub(1) as usize
}

/// The number of the line in `row`.
fn number_of(row: usize) -> u32 {
    u32::try_from(row + 1).unwrap_or(u32::MAX)
}

/// A file to read. See the module.
///
/// ```
/// use schimmer::parts::{FilePlace, FileView};
///
/// // Kept by the app, one for each file it shows.
/// let place = FilePlace::new();
/// place.go_to(2);
/// FileView::new("upload.rs", "upload.rs", "fn main() {\n    upload();\n}\n")
///     .language("rust")
///     .marks(2..=2)
///     .track(&place);
/// ```
#[derive(IntoElement)]
pub struct FileView {
    id: ElementId,
    name: SharedString,
    text: SharedString,
    language: SharedString,
    spans: Option<Arc<[Arc<[Span]>]>>,
    marks: Vec<RangeInclusive<u32>>,
    sought: Option<Sought>,
    wraps: bool,
    place: Option<FilePlace>,
}

impl FileView {
    /// A view of a file's `text`, called `name` for a screen reader ("upload.rs"). Each file has an `id` of its own:
    /// where the reader stands is kept with it, also when the text changes. Give the same [`SharedString`] while the
    /// text is the same: it is found the same at once.
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            text: text.into(),
            language: SharedString::default(),
            spans: None,
            marks: Vec::new(),
            sought: None,
            wraps: false,
            place: None,
        }
    }

    /// The language it is written in, by its name or the ending of its files ("rust", "rs", "ts", "py", "sh", "toml",
    /// "json"): its words are told apart as in a [`super::CodeView`]. Another is shown plain.
    pub fn language(mut self, language: impl Into<SharedString>) -> Self {
        self.language = language.into();
        self
    }

    /// The kinds of its words as the app's own grammar tells them, line by line from the first, instead of the
    /// library's own reader. Give the same `Arc` while they are the same.
    pub fn spans(mut self, spans: impl Into<Arc<[Arc<[Span]>]>>) -> Self {
        self.spans = Some(spans.into());
        self
    }

    /// Marks the lines `lines`, by their numbers from 1, with a quiet ground: what the file was opened for. Asked
    /// again, it marks those as well.
    pub fn marks(mut self, lines: RangeInclusive<u32>) -> Self {
        self.marks.push(lines);
        self
    }

    /// Marks what is looked for in it ([`super::hits_in`] of its whole text). Where the reader is at another place than
    /// before ([`Sought::current`]), or other words are looked for, the view brings the place into sight by itself;
    /// after that the reader goes where they like, also when the text is read anew.
    pub fn found(mut self, sought: Sought) -> Self {
        self.sought = Some(sought);
        self
    }

    /// Whether a line longer than the view is broken, its number beside its beginning, instead of being scrolled
    /// across.
    pub fn wraps(mut self, wraps: bool) -> Self {
        self.wraps = wraps;
        self
    }

    /// Lets the app move the view with `place`, and ask it where the reader stands.
    pub fn track(mut self, place: &FilePlace) -> Self {
        self.place = Some(place.clone());
        self
    }
}

/// The kinds of a file's words as the library's own reader tells them, in bytes of its text.
type Words = Rc<[(Range<usize>, Token)]>;

/// The kinds of the words of a whole file.
#[derive(Clone)]
enum Kinds {
    /// As the library's own reader tells them.
    Read(Words),
    /// As the app tells them, line by line.
    Given(Arc<[Arc<[Span]>]>),
}

/// What [`DiffView`] draws a whole file with beyond its rows.
pub(super) struct WholeFile {
    text: SharedString,
    /// Where each line stands in the text, in bytes, without its end.
    lines: Rc<[Range<usize>]>,
    kinds: Kinds,
    marks: Vec<RangeInclusive<u32>>,
    hits: Hits,
    /// The place to bring into sight in this frame: its row, and its bytes in that line.
    pub(super) goes: Option<(usize, Range<usize>)>,
}

impl WholeFile {
    /// Whether the line in `row` is marked.
    pub(super) fn marked(&self, row: usize) -> bool {
        let number = number_of(row);
        self.marks.iter().any(|lines| lines.contains(&number))
    }

    /// The bytes of the line in `row` that may be drawn: what is looked for past them is not looked up.
    fn drawn(&self, row: usize) -> Range<usize> {
        self.lines.get(row).map_or(0..0, |line| {
            // A character takes four bytes at most.
            line.start..line.end.min(line.start + LONGEST * char::MAX.len_utf8())
        })
    }

    /// The kinds of the words of the line in `row`.
    pub(super) fn spans(&self, row: usize) -> Vec<Span> {
        match &self.kinds {
            Kinds::Given(lines) => lines.get(row).map(|line| line.to_vec()).unwrap_or_default(),
            Kinds::Read(kinds) => {
                let line = self.drawn(row);
                let from = kinds.partition_point(|(range, _)| range.end <= line.start);
                kinds[from..]
                    .iter()
                    .take_while(|(range, _)| range.start < line.end)
                    .map(|(range, token)| {
                        // One over several lines, a comment, is in each of them.
                        let start = range.start.max(line.start) - line.start;
                        Span::new(start..range.end.min(line.end) - line.start, *token)
                    })
                    .collect()
            }
        }
    }

    /// What is looked for in the line in `row`.
    pub(super) fn hits(&self, row: usize) -> Hits {
        let line = self.lines.get(row).cloned().unwrap_or_default();
        self.hits.in_long_line(&line, self.drawn(row).end)
    }

    /// The text from one place to another, each a row and a byte in its line, as it stands in the file: its lines'
    /// ends are its own. All of it, where all its lines are between the two.
    pub(super) fn between(&self, from: (usize, usize), to: (usize, usize)) -> &str {
        let place = |(row, at): (usize, usize)| {
            let line = self.lines.get(row).cloned().unwrap_or_default();
            line.end.min(line.start + at)
        };
        let (start, end) = (place(from), place(to));
        let all = start == 0 && self.lines.last().is_some_and(|last| last.end == end);
        let end = if all { self.text.len() } else { end };
        kept(&(start..end), &self.text).map_or("", |range| &self.text[range])
    }
}

/// What the view keeps of its file from frame to frame.
struct Kept {
    text: SharedString,
    rows: Arc<[DiffRow]>,
    lines: Rc<[Range<usize>]>,
    /// The kinds of its words as they were read, and in which language.
    kinds: Option<(SharedString, Words)>,
    /// Where the words looked for last stand.
    places: Option<(SharedString, Rc<[Range<usize>]>)>,
    /// Which place of which words the view went to last.
    at: Option<(SharedString, usize)>,
}

impl Kept {
    fn new() -> Self {
        Self {
            text: SharedString::default(),
            rows: Arc::new([]),
            lines: Rc::new([]),
            kinds: None,
            places: None,
            at: None,
        }
    }

    /// Takes in `text`, unless it is the one it knows.
    fn takes(&mut self, text: &SharedString) {
        let same = std::ptr::eq(self.text.as_ref(), text.as_ref()) || self.text == *text;
        if same && !self.rows.is_empty() {
            return;
        }
        let lines = lines_of(text);
        self.rows = lines
            .iter()
            .enumerate()
            .map(|(row, line)| {
                let words = SharedString::from(text[line.clone()].to_owned());
                DiffRow::Line(DiffLine::new(
                    Change::Same,
                    None,
                    Some(number_of(row)),
                    words,
                ))
            })
            .collect();
        *self = Self {
            text: text.clone(),
            rows: Arc::clone(&self.rows),
            lines: lines.into(),
            // The same place in a text read anew does not call the reader back.
            at: self.at.take(),
            ..Self::new()
        };
    }

    /// The kinds of its words in `language`.
    fn kinds(&mut self, language: &SharedString) -> Words {
        if let Some((known, kinds)) = &self.kinds
            && known == language
        {
            return Rc::clone(kinds);
        }
        let kinds: Words = tokens(&self.text, language)
            .into_iter()
            .map(|(range, kind)| (range, kind.token()))
            .collect();
        self.kinds = Some((language.clone(), Rc::clone(&kinds)));
        kinds
    }

    /// Where what is `sought` stands in it.
    fn hits(&mut self, sought: &Sought) -> Hits {
        let known = self.places.take().filter(|(words, _)| sought.is_for(words));
        let (words, places) = known.unwrap_or_else(|| sought.places(&self.text));
        self.places = Some((words, Rc::clone(&places)));
        sought.at(places, 0)
    }

    /// The row and the bytes in its line of the `place` the reader is `at`, where it is another than the view went to
    /// last. Told by its number and not by where it stands: text written above it moves it, not the reader.
    fn goes(
        &mut self,
        at: Option<(SharedString, usize)>,
        place: Option<Range<usize>>,
    ) -> Option<(usize, Range<usize>)> {
        // One that is not there yet is gone to once it is.
        let known = std::mem::replace(&mut self.at, at.filter(|_| place.is_some()));
        if self.at == known {
            return None;
        }
        let at = place?;
        let row = self.lines.partition_point(|line| line.end < at.start);
        let line = self.lines.get(row)?;
        let start = at.start.saturating_sub(line.start);
        Some((row, start..at.end.min(line.end).saturating_sub(line.start)))
    }
}

/// Where the lines of `text` stand in it, without their ends. What ends with a line's end has no empty line after it;
/// an empty text is one empty line.
fn lines_of(text: &str) -> Vec<Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let words = line.strip_suffix('\n').unwrap_or(line);
        let words = words.strip_suffix('\r').unwrap_or(words);
        lines.push(start..start + words.len());
        start += line.len();
    }
    if lines.is_empty() {
        lines.push(0..0);
    }
    lines
}

impl RenderOnce for FileView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let kept: Rc<RefCell<Kept>> = window
            .use_keyed_state((self.id.clone(), "file"), cx, |_, _| {
                Rc::new(RefCell::new(Kept::new()))
            })
            .read(cx)
            .clone();
        let mut kept = kept.borrow_mut();
        kept.takes(&self.text);
        let kinds = match self.spans {
            Some(given) => Kinds::Given(given),
            None => Kinds::Read(kept.kinds(&self.language)),
        };
        let sought = self.sought.as_ref();
        let hits = sought.map(|sought| kept.hits(sought)).unwrap_or_default();
        let whole = WholeFile {
            text: self.text,
            lines: Rc::clone(&kept.lines),
            kinds,
            marks: self.marks,
            goes: kept.goes(sought.and_then(Sought::at_place), hits.current()),
            hits,
        };
        let view = DiffView::new(self.id, self.name, Arc::clone(&kept.rows))
            .wraps(self.wraps)
            .whole(whole);
        match self.place {
            Some(place) => view.track(&place.0),
            None => view,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::ops::Range;
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui_kit::{
        AppContext as _, Bounds, Context, IntoElement, Modifiers, MouseButton, MouseDownEvent,
        ParentElement as _, Pixels, Render, SharedString, Styled as _, TestAppContext,
        VisualTestContext, Window, WindowOptions, div, point, px,
    };

    use super::{FilePlace, FileView, Kept, Kinds, LONGEST, Token, WholeFile, lines_of};
    use crate::parts::{Sought, Span};
    use crate::testing::Opened as _;

    const COMMAND: &str = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };

    #[test]
    fn lines_are_told_without_their_ends_and_a_last_end_begins_none() {
        let of = |text: &'static str| -> Vec<&str> {
            let lines = lines_of(text);
            lines.into_iter().map(|line| &text[line]).collect()
        };
        assert_eq!(of("a\nb"), ["a", "b"]);
        assert_eq!(of("a\r\n\r\nb\n"), ["a", "", "b"]);
        assert_eq!(of("a\n\n"), ["a", ""]);
        assert_eq!(of(""), [""], "an empty file has a line to stand in");
    }

    fn whole(text: &'static str, language: &'static str) -> WholeFile {
        let mut kept = Kept::new();
        kept.takes(&text.into());
        WholeFile {
            text: text.into(),
            kinds: Kinds::Read(kept.kinds(&language.into())),
            lines: kept.lines,
            marks: vec![2..=3, 5..=5],
            hits: Default::default(),
            goes: None,
        }
    }

    #[test]
    fn a_comment_over_several_lines_is_one_in_each() {
        let file = whole("let a; /* one\n  two\nthree */ let b;\n", "rust");
        let kinds = |row: usize| -> Vec<(Range<usize>, Token)> {
            let spans = file.spans(row).into_iter();
            spans.map(|span| (span.range, span.token)).collect()
        };
        assert_eq!(kinds(0), [(0..3, Token::Keyword), (7..13, Token::Comment)]);
        assert_eq!(kinds(1), [(0..5, Token::Comment)]);
        assert_eq!(kinds(2), [(0..8, Token::Comment), (9..12, Token::Keyword)]);
        assert_eq!(kinds(9), [], "no such line");
    }

    #[test]
    fn marked_lines_are_told_by_their_numbers() {
        let file = whole("", "");
        let marked: Vec<usize> = (0..6).filter(|row| file.marked(*row)).collect();
        assert_eq!(marked, [1, 2, 4]);
    }

    #[test]
    fn what_takes_long_is_done_once_for_a_text() {
        let mut kept = Kept::new();
        let text: SharedString = "let a = 1;\nlet a = 2;".into();
        kept.takes(&text);
        let (rows, kinds) = (Arc::clone(&kept.rows), kept.kinds(&"rust".into()));
        kept.hits(&Sought::new("a"));
        let places = kept.places.clone().expect("they are kept").1;
        kept.takes(&"let a = 1;\nlet a = 2;".to_owned().into());
        kept.hits(&Sought::new("a").current(1));
        assert!(Arc::ptr_eq(&rows, &kept.rows));
        assert!(Rc::ptr_eq(&kinds, &kept.kinds(&"rust".into())));
        assert!(Rc::ptr_eq(&places, &kept.places.clone().expect("kept").1));
        assert_eq!(kept.kinds(&"".into()).len(), 0, "another language");
        kept.hits(&Sought::new("let"));
        assert_eq!(kept.places.clone().expect("kept").1.len(), 2);
        kept.takes(&"b".into());
        assert_eq!((kept.rows.len(), kept.places.is_none()), (1, true));
    }

    #[test]
    fn a_place_is_gone_to_once_and_again_when_it_is_another() {
        let mut kept = Kept::new();
        kept.takes(&"ab\ncd ab\nab".into());
        let nth = |nth: usize| Some((SharedString::from("ab"), nth));
        assert_eq!(kept.goes(nth(1), Some(6..8)), Some((1, 3..5)));
        assert_eq!(kept.goes(nth(1), Some(6..8)), None, "once");
        assert_eq!(kept.goes(nth(2), Some(9..11)), Some((2, 0..2)));
        assert_eq!(kept.goes(None, None), None);
        assert_eq!(kept.goes(nth(3), None), None, "it is not there yet");
        assert_eq!(kept.goes(nth(3), Some(9..11)), Some((2, 0..2)));
        kept.takes(&"more\nab\ncd ab\nab".into());
        assert_eq!(kept.goes(nth(3), Some(14..16)), None, "nobody is called");
        let other = Some((SharedString::from("b\nab"), 3));
        assert_eq!(kept.goes(other, Some(6..9)), Some((1, 1..2)), "over an end");
    }

    #[test]
    fn what_is_chosen_is_copied_as_it_stands_in_the_file() {
        let file = whole("\r\nfoo\r\n\r\nüb\r\n\r\n", "");
        let last = file.lines.len() - 1;
        assert_eq!(file.between((0, 0), (last, 0)), file.text.as_ref(), "all");
        assert_eq!(file.between((0, 0), (1, 2)), "\r\nfo");
        assert_eq!(file.between((1, 3), (3, 2)), "\r\n\r\nü");
        assert_eq!(
            file.between((1, 1), (1, 9)),
            "oo",
            "no further than its line"
        );
        assert_eq!(file.between((3, 1), (3, 1)), "");
        assert_eq!(file.between((9, 0), (9, 9)), "", "no such line");
    }

    /// A file in a room of 400 × 200 px: ten lines high.
    struct Page {
        text: SharedString,
        place: FilePlace,
        sought: Option<Sought>,
        wraps: bool,
        spans: Option<Arc<[Arc<[Span]>]>>,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let file = FileView::new("file", "main.rs", self.text.clone())
                .language("rust")
                .marks(4..=5)
                .wraps(self.wraps)
                .track(&self.place);
            let file = match &self.sought {
                Some(sought) => file.found(sought.clone()),
                None => file,
            };
            let file = match &self.spans {
                Some(spans) => file.spans(Arc::clone(spans)),
                None => file,
            };
            div().w(px(400.)).h(px(200.)).child(file)
        }
    }

    fn opened(
        text: impl Into<SharedString>,
        line: Option<u32>,
        cx: &mut TestAppContext,
    ) -> (VisualTestContext, gpui_kit::Entity<Page>, FilePlace) {
        let place = FilePlace::new();
        if let Some(line) = line {
            place.go_to(line);
        }
        let (kept, text) = (place.clone(), text.into());
        let made: Rc<RefCell<Option<gpui_kit::Entity<Page>>>> = Rc::default();
        let making = Rc::clone(&made);
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    let page = cx.new(|_| Page {
                        text,
                        place: kept,
                        sought: None,
                        wraps: false,
                        spans: None,
                    });
                    *making.borrow_mut() = Some(page.clone());
                    page
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        again(&mut visual);
        (visual, made.take().expect("the page is made"), place)
    }

    /// What was asked for is answered in one frame, and what follows from its layout in the next ones.
    fn again(visual: &mut VisualTestContext) {
        for _ in 0..4 {
            visual.update(|window, _| window.refresh());
            visual.run_until_parked();
        }
    }

    fn keys(keys: &str, visual: &mut VisualTestContext) {
        visual.simulate_keystrokes(keys);
        again(visual);
    }

    fn numbered(count: usize) -> String {
        (1..=count).map(|line| format!("let a{line};\n")).collect()
    }

    fn copied(visual: &mut VisualTestContext) -> Option<String> {
        visual.update(|_, cx| cx.read_from_clipboard()?.text())
    }

    #[gpui_kit::test]
    fn a_file_opens_at_the_line_it_was_opened_for_and_the_keys_go_on_from_there(
        cx: &mut TestAppContext,
    ) {
        let (mut visual, _, place) = opened(numbered(300), Some(42), cx);
        assert_eq!(place.top(), Some(42));
        assert_eq!(place.current(), Some(42));
        keys("tab down", &mut visual);
        assert_eq!(place.top(), Some(42), "the next line is in sight");
        assert_eq!(place.current(), Some(43));
        keys("up up", &mut visual);
        assert_eq!(place.top(), Some(41));
        keys("pagedown pagedown", &mut visual);
        assert_eq!(place.top(), Some(52), "line 61 is the last in sight");
        keys("end", &mut visual);
        assert_eq!(place.top(), Some(291));
        keys("home", &mut visual);
        assert_eq!(place.top(), Some(1));
        place.go_to(9_999);
        again(&mut visual);
        assert_eq!(place.top(), Some(291), "past the end is the last");
        place.scroll_lines(-10.);
        again(&mut visual);
        assert_eq!(place.top(), Some(281));
        place.go_to(0);
        again(&mut visual);
        assert_eq!(place.top(), Some(1));
    }

    #[gpui_kit::test]
    fn a_text_read_anew_leaves_the_reader_where_they_are(cx: &mut TestAppContext) {
        let (mut visual, page, place) = opened(numbered(300), Some(42), cx);
        page.update(&mut visual, |page, cx| {
            page.text = format!("{}// more\n", page.text).into();
            cx.notify();
        });
        again(&mut visual);
        assert_eq!(place.top(), Some(42));
        keys("tab up", &mut visual);
        assert_eq!(place.top(), Some(41), "and so is the current line");
    }

    #[gpui_kit::test]
    fn a_file_that_grew_shorter_is_left_at_its_end(cx: &mut TestAppContext) {
        let (mut visual, page, place) = opened(numbered(300), Some(200), cx);
        page.update(&mut visual, |page, cx| {
            page.text = numbered(100).into();
            cx.notify();
        });
        again(&mut visual);
        assert_eq!(place.top(), Some(91));
        keys("tab pageup", &mut visual);
        assert_eq!(place.top(), Some(90), "the last line was the current one");
    }

    #[gpui_kit::test]
    fn the_place_looked_for_comes_into_sight_down_and_across(cx: &mut TestAppContext) {
        let far = " ".repeat(200);
        let text = format!("{}{far}needle\n{}needle", numbered(99), numbered(100));
        let (mut visual, page, place) = opened(text, None, cx);
        let told: Rc<RefCell<Option<Bounds<Pixels>>>> = Rc::default();
        let look = |nth: usize, visual: &mut VisualTestContext| {
            let telling = Rc::clone(&told);
            telling.take();
            page.update(visual, |page, cx| {
                page.sought = Some(
                    Sought::new("Needle")
                        .current(nth)
                        .on_place(move |at, _, _| *telling.borrow_mut() = Some(at)),
                );
                cx.notify();
            });
            again(visual);
            told.take().expect("the place is drawn")
        };
        let first = look(0, &mut visual);
        assert_eq!(place.top(), Some(91), "line 100 is the last in sight");
        assert!(
            first.left() > px(0.) && first.right() <= px(400.),
            "{first:?}"
        );
        let second = look(1, &mut visual);
        assert_eq!(place.top(), Some(192), "line 201 is the last");
        assert!(
            second.left() > px(0.) && second.right() <= px(400.),
            "{second:?}"
        );
        // The reader goes on by themselves: the place does not call them back.
        place.go_to(1);
        again(&mut visual);
        assert_eq!(place.top(), Some(1));
    }

    #[gpui_kit::test]
    fn the_place_looked_for_comes_into_sight_in_a_broken_line_higher_than_the_view(
        cx: &mut TestAppContext,
    ) {
        let long = "word ".repeat(LONGEST / 10);
        let text = format!("{}{long}needle {long}", numbered(99));
        let (mut visual, page, _) = opened(text, None, cx);
        let told: Rc<RefCell<Option<Bounds<Pixels>>>> = Rc::default();
        let telling = Rc::clone(&told);
        page.update(&mut visual, |page, cx| {
            page.wraps = true;
            page.sought = Some(
                Sought::new("needle")
                    .current(0)
                    .on_place(move |at, _, _| *telling.borrow_mut() = Some(at)),
            );
            cx.notify();
        });
        again(&mut visual);
        let place = told.take().expect("the place is drawn");
        assert!(
            place.top() >= px(-1.) && place.bottom() <= px(201.),
            "{place:?}"
        );
    }

    #[gpui_kit::test]
    fn a_place_past_what_is_drawn_is_marked_on_the_sign_at_the_lines_end(cx: &mut TestAppContext) {
        for before in [LONGEST + 100, 8 * LONGEST] {
            let text = format!("{}needle tail", "x".repeat(before));
            let (mut visual, page, _) = opened(text, None, cx);
            let told: Rc<RefCell<Option<Bounds<Pixels>>>> = Rc::default();
            let telling = Rc::clone(&told);
            page.update(&mut visual, |page, cx| {
                page.sought = Some(
                    Sought::new("needle")
                        .current(0)
                        .on_place(move |at, _, _| *telling.borrow_mut() = Some(at)),
                );
                cx.notify();
            });
            again(&mut visual);
            let sign = told.take().expect("it is told");
            assert!(sign.size.width > px(1.), "{sign:?}");
            assert!(sign.left() > px(0.) && sign.right() <= px(400.), "{sign:?}");
        }
    }

    #[gpui_kit::test]
    fn everything_is_copied_whole_also_what_is_too_long_to_draw(cx: &mut TestAppContext) {
        let text = format!("\nfn a() {{\r\n\t{}\n}}\n\n", "x".repeat(4 * LONGEST));
        for wraps in [false, true] {
            let (mut visual, page, _) = opened(text.clone(), None, cx);
            page.update(&mut visual, |page, cx| {
                page.wraps = wraps;
                cx.notify();
            });
            keys(&format!("tab {COMMAND}-a {COMMAND}-c"), &mut visual);
            assert_eq!(copied(&mut visual).as_ref(), Some(&text));
        }
    }

    #[gpui_kit::test]
    fn a_double_click_chooses_a_word_and_a_drag_what_it_goes_over(cx: &mut TestAppContext) {
        let (mut visual, _, place) = opened("let first = second;\nlet third;", None, cx);
        assert_eq!(place.current(), None);
        // In the first line, a third into the room: past "let ".
        let over = point(px(70.), px(10.));
        visual.simulate_event(MouseDownEvent {
            button: MouseButton::Left,
            position: over,
            click_count: 2,
            ..Default::default()
        });
        visual.simulate_mouse_up(over, MouseButton::Left, Modifiers::none());
        keys(&format!("{COMMAND}-c"), &mut visual);
        assert_eq!(copied(&mut visual).as_deref(), Some("first"));
        assert_eq!(place.current(), Some(1), "the line pressed");
        let to = point(px(390.), px(30.));
        visual.simulate_mouse_down(over, MouseButton::Left, Modifiers::none());
        visual.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        visual.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        keys(&format!("{COMMAND}-c"), &mut visual);
        let both = copied(&mut visual).expect("something is copied");
        assert!(both.ends_with("second;\nlet third;"), "{both}");
    }

    #[gpui_kit::test]
    fn a_large_file_builds_only_what_is_in_sight_and_says_each_line_with_its_number(
        cx: &mut TestAppContext,
    ) {
        let (mut visual, _, _) = opened(numbered(50_000), Some(40_000), cx);
        visual.simulate_accessibility_activation();
        again(&mut visual);
        let tree = visual
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("a tree is built");
        let word = crate::lang::words().line;
        assert!(
            tree.contains(&format!("{word} 40000: let a40000;")),
            "{tree}"
        );
        let lines = tree.matches(&format!("\"{word} ")).count();
        assert!((10..100).contains(&lines), "{lines} lines are built");
    }

    #[gpui_kit::test]
    fn an_apps_own_kinds_may_be_fewer_than_the_lines_or_wrong(cx: &mut TestAppContext) {
        let (mut visual, page, place) = opened("ä\nb\nc", None, cx);
        page.update(&mut visual, |page, cx| {
            let spans: Arc<[Span]> = [Span::new(1..90, Token::Keyword)].into();
            page.spans = Some([spans].into());
            cx.notify();
        });
        again(&mut visual);
        assert_eq!(place.top(), Some(1), "drawn, not a panic");
    }
}
