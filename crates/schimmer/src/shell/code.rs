//! An app's own colours of code ([`super::code_theme`]): for an editor that offers its owner many schemes — a word's
//! colour, weight and slant by its kind, and the ground the code lies on. A scheme holds where code lies on a ground
//! of its own: the editor, a block of code, a diff — and the keys drawn there. On a card (a hover card, the
//! suggestions) and in a block of code laid flat on a sheet, the library's looks stay: the scheme was made for its
//! ground, not theirs. An editor laid flat on its slab keeps the scheme, and its ground where it has one. What the app
//! leaves unset stays the library's; on the scheme's ground the library's colours of meaning — a string's, a number's,
//! a removed line's — are made to read.

use gpui_kit::{FontStyle, FontWeight, Global, HighlightStyle, Hsla};

use crate::parts::Token;
use crate::parts::lines::BRACKET_COLOURS;

/// How many kinds of word a scheme holds a look for: every [`Token`] but the brackets, then a bracket per colour.
const KINDS: usize = 18;
const LOOKS: usize = KINDS + BRACKET_COLOURS as usize;

/// How a word of one kind looks in an app's scheme: its colour, its weight, whether it slants. What is left `None`
/// stays as the library draws that kind.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TokenLook {
    colour: Option<Hsla>,
    weight: Option<FontWeight>,
    italic: Option<bool>,
}

impl TokenLook {
    /// A look that changes nothing yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Its colour.
    pub fn colour(mut self, colour: impl Into<Hsla>) -> Self {
        self.colour = Some(colour.into());
        self
    }

    /// Its weight: `FontWeight::NORMAL` takes away the weight the library gives a keyword, say.
    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = Some(weight);
        self
    }

    /// Whether it slants: `false` sets upright what the library slants, a comment.
    pub fn italic(mut self, italic: bool) -> Self {
        self.italic = Some(italic);
        self
    }

    /// `style`, the library's look of the kind, with this look over it.
    pub(crate) fn over(self, style: HighlightStyle) -> HighlightStyle {
        HighlightStyle {
            color: self.colour.or(style.color),
            font_weight: self.weight.or(style.font_weight),
            font_style: self
                .italic
                .map(|italic| {
                    if italic {
                        FontStyle::Italic
                    } else {
                        FontStyle::Normal
                    }
                })
                .or(style.font_style),
            ..style
        }
    }
}

/// An app's scheme of code for one appearance: the looks of the kinds of word, and the colours of the surfaces code
/// lies on — the editor, a block of code, a diff. Built from [`CodeScheme::new`]; what is not set stays the library's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CodeScheme {
    looks: [Option<TokenLook>; LOOKS],
    pub(crate) ground: Option<Hsla>,
    pub(crate) text: Option<Hsla>,
    pub(crate) cursor: Option<Hsla>,
    pub(crate) selection: Option<Hsla>,
    pub(crate) current_line: Option<Hsla>,
    pub(crate) numbers: Option<Hsla>,
    pub(crate) current_number: Option<Hsla>,
}

impl Default for CodeScheme {
    fn default() -> Self {
        Self::new()
    }
}

impl CodeScheme {
    /// A scheme that changes nothing yet.
    pub fn new() -> Self {
        Self {
            looks: [None; LOOKS],
            ground: None,
            text: None,
            cursor: None,
            selection: None,
            current_line: None,
            numbers: None,
            current_number: None,
        }
    }

    /// How words of the kind `token` look. `Token::Bracket(depth)` sets the colour brackets of that depth go round in
    /// — three colours, so depth 3 is depth 0 again. `Token::Plain` is for words an app marks plain; the words it
    /// marks not at all take [`Self::text`].
    pub fn token(mut self, token: Token, look: TokenLook) -> Self {
        self.looks[slot(token)] = Some(look);
        self
    }

    /// The ground code lies on: the editor's, a block of code's, a diff's. Where the scheme gives no colour of text,
    /// the text takes the ink that reads on it.
    pub fn ground(mut self, ground: impl Into<Hsla>) -> Self {
        self.ground = Some(ground.into());
        self
    }

    /// The colour of plain text — of words of no kind — and what quieter words are measured from. Without
    /// [`Self::ground`] it lies on the library's ground: a colour that reads there is the app's to choose.
    pub fn text(mut self, text: impl Into<Hsla>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// The editor's cursor: the library's is the accent.
    pub fn cursor(mut self, cursor: impl Into<Hsla>) -> Self {
        self.cursor = Some(cursor.into());
        self
    }

    /// What is selected in the editor, laid over the words: best see-through.
    pub fn selection(mut self, selection: impl Into<Hsla>) -> Self {
        self.selection = Some(selection.into());
        self
    }

    /// The row of the cursor in the editor, laid under the words: best see-through.
    pub fn current_line(mut self, current_line: impl Into<Hsla>) -> Self {
        self.current_line = Some(current_line.into());
        self
    }

    /// The numbers of the lines, in the editor and a diff, and that of the cursor's row.
    pub fn numbers(mut self, numbers: impl Into<Hsla>, current: impl Into<Hsla>) -> Self {
        self.numbers = Some(numbers.into());
        self.current_number = Some(current.into());
        self
    }

    /// The look this scheme gives the kind `token`, if any.
    pub(crate) fn look(&self, token: Token) -> Option<TokenLook> {
        self.looks[slot(token)]
    }
}

/// An app's schemes of code for Graphit (`dark`) and Papier (`light`), set with [`super::code_theme`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CodeTheme {
    pub dark: CodeScheme,
    pub light: CodeScheme,
}

impl Global for CodeTheme {}

/// Where the look of `token` is kept in a scheme.
fn slot(token: Token) -> usize {
    match token {
        Token::Plain => 0,
        Token::Keyword => 1,
        Token::String => 2,
        Token::Comment => 3,
        Token::Number => 4,
        Token::Type => 5,
        Token::Function => 6,
        Token::Variable => 7,
        Token::Constant => 8,
        Token::Operator => 9,
        Token::Punctuation => 10,
        Token::Attribute => 11,
        Token::Tag => 12,
        Token::Property => 13,
        Token::Heading => 14,
        Token::Link => 15,
        Token::Emphasis => 16,
        Token::Code => 17,
        Token::Bracket(depth) => KINDS + usize::from(depth % BRACKET_COLOURS),
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{FontStyle, FontWeight, HighlightStyle, hsla};

    use super::{CodeScheme, LOOKS, TokenLook, slot};
    use crate::parts::Token;

    #[test]
    fn every_kind_has_a_slot_of_its_own_and_brackets_go_round_in_three() {
        let kinds = [
            Token::Plain,
            Token::Keyword,
            Token::String,
            Token::Comment,
            Token::Number,
            Token::Type,
            Token::Function,
            Token::Variable,
            Token::Constant,
            Token::Operator,
            Token::Punctuation,
            Token::Attribute,
            Token::Tag,
            Token::Property,
            Token::Heading,
            Token::Link,
            Token::Emphasis,
            Token::Code,
            Token::Bracket(0),
            Token::Bracket(1),
            Token::Bracket(2),
        ];
        // A kind added to `Token` gets its slot below the brackets', and `KINDS` grows with it.
        assert_eq!(slot(Token::Code) + 1, super::KINDS);
        assert!(
            kinds[..super::KINDS]
                .iter()
                .all(|kind| slot(*kind) < super::KINDS)
        );
        let mut slots: Vec<usize> = kinds.iter().map(|kind| slot(*kind)).collect();
        slots.sort_unstable();
        slots.dedup();
        assert_eq!(slots.len(), LOOKS);
        assert!(slots.iter().all(|at| *at < LOOKS));
        assert_eq!(slot(Token::Bracket(3)), slot(Token::Bracket(0)));
    }

    #[test]
    fn a_look_changes_only_what_it_sets() {
        let library = HighlightStyle {
            color: Some(hsla(0., 0., 0.5, 1.)),
            font_weight: Some(FontWeight::SEMIBOLD),
            font_style: Some(FontStyle::Italic),
            ..Default::default()
        };
        let red = hsla(0., 0.8, 0.5, 1.);
        let changed = TokenLook::new().colour(red).italic(false).over(library);
        assert_eq!(changed.color, Some(red));
        assert_eq!(changed.font_weight, Some(FontWeight::SEMIBOLD));
        assert_eq!(changed.font_style, Some(FontStyle::Normal));
        assert_eq!(TokenLook::new().over(library), library);
        let scheme = CodeScheme::new().token(Token::Bracket(4), TokenLook::new().colour(red));
        assert!(scheme.look(Token::Bracket(1)).is_some());
        assert!(scheme.look(Token::Keyword).is_none());
    }
}
