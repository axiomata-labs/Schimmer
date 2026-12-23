//! Where the lines of a text that speaks of commands may break. The rules of Unicode GPUI goes by know no commands:
//! they break `--exclude` after its hyphens, and never before a `/`, not even after a space, so that `/provider` is cut
//! inside its name. Two signs without a width say otherwise: one that joins stands after the hyphens of an option, one
//! that allows a break before a word that begins with `/`, whose name the first joins to it. A path goes on breaking
//! after each further `/` in it, and a hyphenated word after its hyphen.

use std::ops::Range;
use std::panic::Location;

use gpui_kit::{
    App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, Pixels, Role,
    SharedString, Text, Window, accesskit,
};

/// Joins what stands on both sides of it.
const JOINS: char = '\u{2060}';
/// Allows a break where it stands.
const ALLOWS: char = '\u{200B}';
/// How many bytes either of them takes.
const SIGN: usize = ALLOWS.len_utf8();
const _: () = assert!(JOINS.len_utf8() == SIGN);

/// A text with the signs in it, and where they stand: what counts in the text counts elsewhere in what is drawn.
#[derive(Default)]
pub(super) struct Breaks {
    pub(super) text: String,
    /// The places in the text as it was that have a sign before them, in order.
    signs: Vec<usize>,
}

impl Breaks {
    /// `text` with the signs it needs, most often none.
    pub(super) fn of(text: &str) -> Self {
        let mut breaks = Self::default();
        let mut at = 0;
        for word in text.split_inclusive(char::is_whitespace) {
            breaks.word(word, at);
            at += word.len();
        }
        breaks
    }

    /// Takes in the next `word` with the room after it; it stands `at` in the text.
    fn word(&mut self, word: &str, at: usize) {
        let command = word.starts_with('/');
        if command && at > 0 {
            self.signs.push(at);
            self.text.push(ALLOWS);
        }
        // An option may stand in brackets or in quotes: `[--all]`.
        let option = word
            .trim_start_matches(|sign: char| !sign.is_alphanumeric() && sign != '-')
            .starts_with('-');
        let mut letters = word.char_indices().peekable();
        while let Some((_, letter)) = letters.next() {
            self.text.push(letter);
            if let Some((next, following)) = letters.peek()
                && ((option && letter == '-') || (command && *next == '/'.len_utf8()))
                && !following.is_whitespace()
            {
                self.signs.push(at + next);
                self.text.push(JOINS);
            }
        }
    }

    /// Where the byte `drawn` of what is drawn stands in the text as it was: the inverse of [`Self::range`].
    pub(super) fn given(&self, drawn: usize) -> usize {
        let before = self
            .signs
            .iter()
            .enumerate()
            .take_while(|(count, sign)| **sign + count * SIGN < drawn)
            .count();
        drawn - before * SIGN
    }

    /// Where `range` of the text as it was stands in what is drawn, without the signs at its ends.
    pub(super) fn range(&self, range: &Range<usize>) -> Range<usize> {
        let before = |end: usize| self.signs.partition_point(|sign| *sign < end);
        let start = self.signs.partition_point(|sign| *sign <= range.start);
        range.start + start * SIGN..range.end + before(range.end).max(start) * SIGN
    }
}

/// `text` with the signs it needs; the same where it needs none.
fn broken_well(text: SharedString) -> SharedString {
    let breaks = Breaks::of(&text);
    if breaks.signs.is_empty() {
        text
    } else {
        breaks.text.into()
    }
}

/// Words with a name of their own, as [`super::words`] makes them: drawn as GPUI's [`Text`] is, with the signs that say
/// where a line may break, and read by a screen reader without them.
pub struct Words {
    drawn: Text,
    said: SharedString,
}

impl Words {
    pub(super) fn new(id: ElementId, words: SharedString) -> Self {
        Self {
            drawn: Text::new(id, broken_well(words.clone())),
            said: words,
        }
    }
}

impl Element for Words {
    type RequestLayoutState = <Text as Element>::RequestLayoutState;
    type PrepaintState = <Text as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.drawn)
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        self.drawn.source_location()
    }

    fn a11y_role(&self) -> Option<Role> {
        self.drawn.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        node.set_value(self.said.to_string());
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspected: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.drawn.request_layout(id, inspected, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspected: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        laid_out: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.drawn
            .prepaint(id, inspected, bounds, laid_out, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspected: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        laid_out: &mut Self::RequestLayoutState,
        prepainted: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.drawn
            .paint(id, inspected, bounds, laid_out, prepainted, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Context, Element as _, IntoElement, ParentElement as _, Render, Role,
        Styled as _, StyledText, TestAppContext, TextLayout, VisualTestContext, Window,
        WindowOptions, accesskit, div, px,
    };

    use super::{ALLOWS, Breaks, JOINS, Words};
    use crate::testing::Opened as _;

    fn shown(text: &str) -> String {
        let signs = |text: String| text.replace(JOINS, "⁀").replace(ALLOWS, "|");
        signs(Breaks::of(text).text)
    }

    #[test]
    fn only_options_and_words_that_begin_with_a_slash_get_signs() {
        assert_eq!(
            shown("run --no-capture -v now"),
            "run -⁀-⁀no-⁀capture -⁀v now"
        );
        assert_eq!(shown("[--all] (\"-x\")"), "[-⁀-⁀all] (\"-⁀x\")");
        assert_eq!(shown("ask /provider or /a/b"), "ask |/⁀provider or |/⁀a/b");
        assert_eq!(shown("/provider / x"), "/⁀provider |/ x");
        for plain in [
            "Text-Oberfläche und/oder a - b",
            "src/parts/mod.rs",
            "1 – 2 -",
            "",
        ] {
            assert_eq!(shown(plain), plain);
        }
    }

    #[test]
    fn a_range_of_the_text_is_the_same_letters_in_what_is_drawn() {
        let text = "ä /cd --all x";
        let breaks = Breaks::of(text);
        for (range, letters) in [
            (3..6, format!("/{JOINS}cd")),
            (4..6, "cd".to_owned()),
            (0..3, "ä ".to_owned()),
            (7..12, format!("-{JOINS}-{JOINS}all")),
            (9..12, "all".to_owned()),
            (13..14, "x".to_owned()),
            (3..3, String::new()),
        ] {
            assert_eq!(breaks.text[breaks.range(&range)], letters, "{range:?}");
        }
    }

    #[test]
    fn a_letter_of_what_is_drawn_is_the_same_in_the_text() {
        let text = "ä /cd --all x";
        let breaks = Breaks::of(text);
        for (at, _) in text.char_indices() {
            let drawn = breaks.range(&(at..text.len())).start;
            assert_eq!(breaks.given(drawn), at);
        }
        assert_eq!(breaks.given(breaks.text.len()), text.len());
        assert_eq!(
            Breaks::default().given(7),
            7,
            "without signs it is the same"
        );
    }

    #[test]
    fn a_screen_reader_hears_the_words_without_the_signs() {
        let words = Words::new("said".into(), "run --all /x".into());
        let mut node = accesskit::Node::new(Role::Label);
        words.write_a11y_info(&mut node);
        assert_eq!(node.value(), Some("run --all /x"));
        assert!(words.drawn.text().contains(JOINS), "but they are drawn");
    }

    /// How wide the lines are, px: room for an option with its signs, which take a letter's width in a test.
    const WIDTH: f32 = 160.;

    /// Lines of a text, narrow.
    struct Narrow(&'static str, Rc<RefCell<Option<TextLayout>>>);

    impl Render for Narrow {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let styled = StyledText::new(Breaks::of(self.0).text);
            *self.1.borrow_mut() = Some(styled.layout().clone());
            div().w(px(WIDTH)).child(styled)
        }
    }

    #[gpui_kit::test]
    fn an_option_and_a_command_go_to_the_next_line_whole(cx: &mut TestAppContext) {
        let kept = Rc::default();
        let drawn = Rc::clone(&kept);
        let text = "cargo test --nocapture and then /provider";
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| Narrow(text, drawn))
                })
            })
            .opened(cx)
            .0;
        VisualTestContext::from_window(window, cx).run_until_parked();
        let layout: TextLayout = kept.borrow().clone().expect("it is drawn");
        let lines = layout.wrapped_text().replace([JOINS, ALLOWS], "");
        assert!(lines.lines().count() > 2, "{lines}");
        for whole in ["--nocapture", "/provider"] {
            assert!(lines.contains(whole), "{whole} in\n{lines}");
        }
    }
}
