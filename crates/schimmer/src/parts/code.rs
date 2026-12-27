//! Code, and a key that copies. The code view: lines of code in the typeface of equal widths, in a well, its words
//! told apart by their kind — keywords in the ink and heavier, strings in the colour of what went well, numbers in the
//! colour of a warning, comments quiet and slanted —, scrolled across where a line is long, with a key in its corner
//! that copies it. The kinds come from a small reader of Schimmer's own ([`tokens`]) for Rust, JavaScript and
//! TypeScript, Python, shell, TOML and JSON; any other language is shown plain. A full grammar per language
//! (tree-sitter) is for an editor, not for showing code.
//!
//! The copy key: a key that is only its sign and puts a text on the clipboard; for a moment after, its sign is a tick
//! and its name says it is done.

use std::ops::Range;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::breaks::Breaks;
use super::lines::Token;
use super::selecting::{Joint, Piece, choosable};
use super::{CONTROL_HEIGHT, Key, Sought, grown};
use crate::shell::{OnCode, Palette};

/// How long a copy key shows its tick.
const COPIED_SHOWS: Duration = Duration::from_millis(1500);
/// The room inside a code view, its corner and the room between its lines, px.
const CODE_PAD: f32 = 14.;
const CODE_CORNER: f32 = 14.;
const LINE_GAP: f32 = 2.;
/// How far the copy key stands from the view's corner, px.
const COPY_INSET: f32 = 6.;

/// The kind of a piece of code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Keyword,
    Text,
    Number,
    Comment,
}

/// What a language is written with: its keywords, how a comment begins, whether `'` quotes a string.
struct Language {
    keywords: &'static [&'static str],
    line_comment: &'static str,
    block_comment: Option<(&'static str, &'static str)>,
    single_quotes: bool,
}

const RUST: Language = Language {
    keywords: &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
        "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true",
        "type", "unsafe", "use", "where", "while",
    ],
    line_comment: "//",
    block_comment: Some(("/*", "*/")),
    // A `'` in Rust begins a lifetime as often as a character.
    single_quotes: false,
};
const SCRIPT: Language = Language {
    keywords: &[
        "async",
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "default",
        "else",
        "export",
        "extends",
        "false",
        "finally",
        "for",
        "function",
        "if",
        "import",
        "in",
        "instanceof",
        "interface",
        "let",
        "new",
        "null",
        "of",
        "return",
        "switch",
        "this",
        "throw",
        "true",
        "try",
        "type",
        "typeof",
        "undefined",
        "var",
        "while",
        "from",
    ],
    line_comment: "//",
    block_comment: Some(("/*", "*/")),
    single_quotes: true,
};
const PYTHON: Language = Language {
    keywords: &[
        "and", "as", "async", "await", "break", "class", "continue", "def", "elif", "else",
        "except", "False", "finally", "for", "from", "if", "import", "in", "is", "lambda", "None",
        "not", "or", "pass", "raise", "return", "True", "try", "while", "with", "yield",
    ],
    line_comment: "#",
    block_comment: None,
    single_quotes: true,
};
const SHELL: Language = Language {
    keywords: &[
        "case", "do", "done", "elif", "else", "esac", "export", "fi", "for", "function", "if",
        "in", "local", "return", "then", "while",
    ],
    line_comment: "#",
    block_comment: None,
    single_quotes: true,
};
const TOML: Language = Language {
    keywords: &["true", "false"],
    line_comment: "#",
    block_comment: None,
    single_quotes: true,
};
const JSON: Language = Language {
    keywords: &["true", "false", "null"],
    line_comment: "",
    block_comment: None,
    single_quotes: false,
};

/// The language a code block's name stands for ("rust", "ts", "sh"), if Schimmer reads it.
fn language(name: &str) -> Option<&'static Language> {
    match name.trim().to_ascii_lowercase().as_str() {
        "rust" | "rs" => Some(&RUST),
        "javascript" | "js" | "typescript" | "ts" | "jsx" | "tsx" => Some(&SCRIPT),
        "python" | "py" => Some(&PYTHON),
        "sh" | "bash" | "zsh" | "shell" | "console" => Some(&SHELL),
        "toml" => Some(&TOML),
        "json" | "jsonc" => Some(&JSON),
        _ => None,
    }
}

/// The pieces of `code` in `language` that are not plain, as byte ranges with their kind, in order.
pub(crate) fn tokens(code: &str, language_name: &str) -> Vec<(Range<usize>, Kind)> {
    let Some(language) = language(language_name) else {
        return Vec::new();
    };
    let bytes = code.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let rest = &code[at..];
        if !language.line_comment.is_empty() && rest.starts_with(language.line_comment) {
            let end = rest.find('\n').map_or(code.len(), |line| at + line);
            found.push((at..end, Kind::Comment));
            at = end;
            continue;
        }
        if let Some((open, close)) = language.block_comment
            && rest.starts_with(open)
        {
            let end = rest[open.len()..]
                .find(close)
                .map_or(code.len(), |inside| at + open.len() + inside + close.len());
            found.push((at..end, Kind::Comment));
            at = end;
            continue;
        }
        let byte = bytes[at];
        if byte == b'"'
            || (byte == b'\'' && language.single_quotes)
            || (byte == b'`' && language.single_quotes)
        {
            let mut end = at + 1;
            while end < bytes.len() && bytes[end] != byte && bytes[end] != b'\n' {
                // An escape takes the character after it, whatever its length in bytes.
                end += if bytes[end] == b'\\' {
                    1 + code[end + 1..].chars().next().map_or(0, char::len_utf8)
                } else {
                    1
                };
            }
            let end = (end + 1).min(bytes.len());
            found.push((at..end, Kind::Text));
            at = end;
            continue;
        }
        if byte.is_ascii_alphanumeric() || byte == b'_' {
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.'))
                .map_or(code.len(), |word| at + word);
            let word = &code[at..end];
            if byte.is_ascii_digit() {
                found.push((at..end, Kind::Number));
            } else if let Some(keyword) = word
                .split('.')
                .next()
                .filter(|first| language.keywords.contains(first))
            {
                found.push((at..at + keyword.len(), Kind::Keyword));
            }
            at = end;
            continue;
        }
        // Step over one character, whatever its length in bytes.
        at += rest.chars().next().map_or(1, char::len_utf8);
    }
    found
}

impl Kind {
    /// The kind of word it is in a diff, a file and an editor: it looks the same here ([`Token::look`]).
    pub(super) fn token(self) -> Token {
        match self {
            Kind::Keyword => Token::Keyword,
            Kind::Text => Token::String,
            Kind::Number => Token::Number,
            Kind::Comment => Token::Comment,
        }
    }
}

/// What a copy key keeps from frame to frame: when it last copied, and the wait that takes its tick away.
#[derive(Default)]
struct CopyState {
    copied: Option<Instant>,
    wait: Option<Task<()>>,
}

/// A key that copies a text.
#[derive(IntoElement)]
pub struct CopyKey {
    id: ElementId,
    text: SharedString,
    name: SharedString,
    done: SharedString,
}

impl CopyKey {
    /// A key that copies `text`, named `name` ("Kopieren"), and `done` for a moment after ("Kopiert").
    pub fn new(
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        name: impl Into<SharedString>,
        done: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            name: name.into(),
            done: done.into(),
        }
    }
}

impl RenderOnce for CopyKey {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state =
            window.use_keyed_state((self.id.clone(), "copy"), cx, |_, _| CopyState::default());
        let copied = state
            .read(cx)
            .copied
            .is_some_and(|copied| copied.elapsed() < COPIED_SHOWS);
        let (icon, name) = if copied {
            (IconName::Check, self.done)
        } else {
            (IconName::Copy, self.name)
        };
        let text = self.text;
        Key::icon_only(self.id, icon, name)
            .quiet()
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
                let kept = state.downgrade();
                let wait = cx.spawn(async move |cx| {
                    cx.background_executor().timer(COPIED_SHOWS).await;
                    // The tick goes when its time is up, whatever the clock says to `elapsed`.
                    kept.update(cx, |state, cx| {
                        state.copied = None;
                        cx.notify();
                    })
                    .ok();
                });
                state.update(cx, |state, cx| {
                    state.copied = Some(Instant::now());
                    state.wait = Some(wait);
                    cx.notify();
                });
            })
    }
}

/// Lines of code.
#[derive(IntoElement)]
pub struct CodeView {
    id: ElementId,
    code: SharedString,
    language: SharedString,
    copy: Option<(SharedString, SharedString)>,
    flat: bool,
    sought: Option<Sought>,
    begins: Piece,
    /// What stands in its corner under the copy key.
    under_copy: Option<AnyElement>,
}

impl CodeView {
    /// A view of `code`, shown plain until its language is told.
    pub fn new(id: impl Into<ElementId>, code: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            code: code.into(),
            language: SharedString::default(),
            copy: None,
            flat: false,
            sought: None,
            begins: Piece::default(),
            under_copy: None,
        }
    }

    /// How it is joined to what stands before it when both are copied, and with which bullet: as `piece`, whose text
    /// does not count.
    pub(super) fn begins(mut self, piece: Piece) -> Self {
        self.begins = piece;
        self
    }

    /// A key, or a sign as large, in its corner under the copy key.
    pub(super) fn under_copy(mut self, key: impl IntoElement) -> Self {
        self.under_copy = Some(key.into_any_element());
        self
    }

    /// The language it is written in ("rust", "ts", "py", "sh", "toml", "json"): its words are told apart.
    pub fn language(mut self, language: impl Into<SharedString>) -> Self {
        self.language = language.into();
        self
    }

    /// A key in its corner that copies it, named `name` ("Kopieren") and `done` for a moment after ("Kopiert").
    pub fn copy(mut self, name: impl Into<SharedString>, done: impl Into<SharedString>) -> Self {
        self.copy = Some((name.into(), done.into()));
        self
    }

    /// Without a ground and room of its own: on a sheet that already is the ground — a hover card's code.
    pub fn flat(mut self, flat: bool) -> Self {
        self.flat = flat;
        self
    }

    /// Marks what is looked for in it, line's ends passing for room ([`super::hits_in`] of the code without the empty
    /// lines at its end).
    pub fn found(mut self, sought: Sought) -> Self {
        self.sought = Some(sought);
        self
    }
}

/// The lines of `code` as they are copied, the first joined to what stands before it as `begins` says.
pub(super) fn copied_lines(code: &str, begins: &Piece) -> impl Iterator<Item = Piece> {
    code.split('\n').enumerate().map(|(index, line)| Piece {
        text: line.to_string().into(),
        ..if index == 0 {
            begins.clone()
        } else {
            Piece {
                joint: Joint::Line,
                ..Piece::default()
            }
        }
    })
}

/// The ground of a block of code, unless it lies `flat` on a sheet that is one: `shown` on it, which ends before the
/// `keys` in its corner, one under the other.
pub(super) fn on_ground(
    id: ElementId,
    flat: bool,
    palette: &Palette,
    shown: Stateful<Div>,
    keys: Vec<AnyElement>,
) -> AnyElement {
    let view = div()
        .id(id)
        .relative()
        .w_full()
        .when(!flat, |view| {
            view.rounded(grown(CODE_CORNER)).bg(palette.code_ground())
        })
        // A block lower than its keys would let them hang out of it; one key is as high as a line in its room.
        .when(keys.len() > 1, |view| {
            view.min_h(grown(CONTROL_HEIGHT * keys.len() as f32 + COPY_INSET * 2.))
        })
        .text_color(palette.ink)
        .child(
            shown
                .when(!flat, |shown| shown.p(grown(CODE_PAD)))
                .when(!keys.is_empty(), |shown| {
                    shown.mr(grown(CONTROL_HEIGHT + COPY_INSET))
                }),
        )
        .when(!keys.is_empty(), |view| {
            view.child(
                div()
                    .absolute()
                    .top(grown(COPY_INSET))
                    .right(grown(COPY_INSET))
                    .flex()
                    .flex_col()
                    .debug_selector(|| "code-keys".into())
                    .children(keys),
            )
        });
    // On its own ground, the keys draw in the ground's palette too.
    if flat {
        view.into_any_element()
    } else {
        OnCode::new(view).into_any_element()
    }
}

impl RenderOnce for CodeView {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        // On a sheet that is the ground already the sheet's ink reads; on its own ground, the app's scheme of code.
        let palette = if self.flat {
            Palette::of(cx)
        } else {
            Palette::of(cx).for_code(cx)
        };
        let mono = cx.theme().mono_font_family.clone();
        let code = self.code.trim_end_matches('\n');
        let found = tokens(code, &self.language);
        let marks = self
            .sought
            .map(|sought| sought.hits(code, 0))
            .unwrap_or_default();
        // Each line is drawn on its own, with the pieces that fall in it.
        let mut start = 0;
        let lines: Vec<AnyElement> = copied_lines(code, &self.begins)
            .enumerate()
            .map(|(index, piece)| {
                let line = piece.text.clone();
                let range = start..start + line.len();
                start = range.end + 1;
                let highlights: Vec<(Range<usize>, HighlightStyle)> = found
                    .iter()
                    .filter(|(piece, _)| {
                        piece.start < range.end
                            && piece.end > range.start
                            && piece.end > piece.start
                    })
                    .map(|(piece, kind)| {
                        let from = piece.start.max(range.start) - range.start;
                        let to = piece.end.min(range.end) - range.start;
                        (from..to, kind.token().look(&palette))
                    })
                    .collect();
                let marks = marks.in_line(&range);
                // An empty line keeps its height.
                let shown = if line.is_empty() {
                    " ".into()
                } else {
                    line.clone()
                };
                let styled =
                    StyledText::new(shown).with_highlights(marks.over(highlights, &palette));
                let telling = marks.telling(styled.layout());
                let layout = styled.layout().clone();
                // Each line is read as words: a screen reader hears no drawn text by itself.
                div()
                    .id(index)
                    .relative()
                    .role(Role::Label)
                    .aria_value(line)
                    .whitespace_nowrap()
                    .child(choosable(styled, &layout, Breaks::default(), piece))
                    .children(telling)
                    .into_any_element()
            })
            .collect();
        let copy = self.copy.map(|(name, done)| {
            CopyKey::new((self.id.clone(), "copy"), self.code.clone(), name, done)
                .into_any_element()
        });
        let shown = div()
            .id((self.id.clone(), "lines"))
            // A long line scrolls, rather than running under the keys.
            .overflow_x_scroll()
            .debug_selector(|| "code-lines".into())
            .font_family(mono)
            .text_sm()
            .flex()
            .flex_col()
            .gap(grown(LINE_GAP))
            .children(lines);
        let keys = copy.into_iter().chain(self.under_copy).collect();
        on_ground(self.id, self.flat, &palette, shown, keys)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{
        AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _,
        TestAppContext, VisualTestContext, Window, WindowOptions, div, px,
    };

    use super::{CodeView, Kind, tokens};
    use crate::testing::Opened as _;

    struct Page;

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let code = CodeView::new("code", "lang ".repeat(80)).copy("Kopieren", "Kopiert");
            div().w(px(300.)).child(code)
        }
    }

    #[gpui_kit::test]
    fn a_long_line_ends_before_the_copy_key(cx: &mut TestAppContext) {
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| cx.new(|_| Page))
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        let lines = visual.debug_bounds("code-lines").expect("they are drawn");
        let copy = visual.debug_bounds("code-keys").expect("it is drawn");
        assert!(lines.right() <= copy.left(), "{lines:?} {copy:?}");
        assert!(copy.right() <= px(300.));
    }

    fn kinds<'a>(code: &'a str, language: &str) -> Vec<(&'a str, Kind)> {
        tokens(code, language)
            .into_iter()
            .map(|(range, kind)| (&code[range], kind))
            .collect()
    }

    #[test]
    fn rust_has_keywords_strings_numbers_and_comments() {
        assert_eq!(
            kinds("let x = \"hi\"; // a\nfn f() -> u8 { 42 }", "rust"),
            vec![
                ("let", Kind::Keyword),
                ("\"hi\"", Kind::Text),
                ("// a", Kind::Comment),
                ("fn", Kind::Keyword),
                ("42", Kind::Number),
            ]
        );
    }

    #[test]
    fn a_lifetime_is_no_string_in_rust_but_quotes_are_in_python() {
        assert!(
            kinds("fn f<'a>(x: &'a str)", "rust")
                .iter()
                .all(|(_, kind)| *kind != Kind::Text)
        );
        assert_eq!(
            kinds("x = 'ja'  # Kommentar", "py"),
            vec![("'ja'", Kind::Text), ("# Kommentar", Kind::Comment)]
        );
    }

    #[test]
    fn an_escaped_quote_stays_inside_its_string_and_unknown_languages_are_plain() {
        assert_eq!(
            kinds(r#""a\"b" 1"#, "json"),
            vec![(r#""a\"b""#, Kind::Text), ("1", Kind::Number)]
        );
        assert!(tokens("let x = 1", "cobol").is_empty());
        assert_eq!(kinds("/* ä */ x", "ts"), vec![("/* ä */", Kind::Comment)]);
    }
}
