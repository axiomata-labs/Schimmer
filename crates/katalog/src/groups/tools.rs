//! What a developer's tools show: a file's changes, a plan's steps as a graph, a terminal, an editor.

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::*;
use schimmer::parts::editor::{
    CodeCard, CommandLine, CursorShape as EditorCursorShape, EditorCursor, EditorMark,
    EditorMessage, EditorMode, EditorScreen, EditorView, MarkKind, ModeTone, Problem, Severity,
    Suggestion, SuggestionList, SymbolKind,
};
use schimmer::parts::terminal::{CursorShape, TerminalScreen, TerminalView};
use schimmer::parts::{
    Change, DiffFold, DiffLayout, DiffLine, DiffRow, DiffView, DiffWords, FileView, GraphEdge,
    GraphNode, GraphTone, GraphView, GraphWords, Hit, HitGroup, HunkAction, Key, NetworkEdge,
    NetworkNode, NetworkView, SearchHits, Sought, Span, Token, Unfold, grown, hits_in,
};
use schimmer::shell::Palette;

use super::editing::{self, Sample};
use super::{Ctx, Entry, Group, screens};
use crate::state;

/// How wide and high a diff sample is, px.
const DIFF_WIDTH: f32 = 760.;
const DIFF_HEIGHT: f32 = 300.;
/// The room under the hunk sample before what its keys did, and round and inside the comment laid under a line, px.
const SAID_GAP: f32 = 8.;
const COMMENT_ROOM: f32 = 8.;
const COMMENT_PAD: f32 = 10.;
const COMMENT_CORNER: f32 = 12.;
/// How wide and high a graph sample is, px.
const GRAPH_WIDTH: f32 = 760.;
const GRAPH_HEIGHT: f32 = 360.;
/// The room a network is shown in, px: larger, for its many dots and their names.
const NETWORK_WIDTH: f32 = 1040.;
const NETWORK_HEIGHT: f32 = 460.;
/// The broad plan: how many cards stand in each of its columns.
const BROAD: [u64; 6] = [3, 4, 3, 4, 3, 3];
/// The ids of the plan's start and goal: no card has them.
const START: u64 = 0;
const GOAL: u64 = u64::MAX;
/// How wide and high a terminal sample is, and one showing a cursor, px.
const TERMINAL_WIDTH: f32 = 740.;
const TERMINAL_HEIGHT: f32 = 300.;
const CURSOR_WIDTH: f32 = 240.;
const CURSOR_HEIGHT: f32 = 64.;
/// The room between the cursor samples, px.
const CURSOR_GAP: f32 = 12.;
/// The row the shell's prompt waits on.
pub(super) const PROMPT_ROW: u16 = 13;
/// How wide and high an editor sample is, px.
const HITS_WIDTH: f32 = 440.;
const HITS_HEIGHT: f32 = 300.;
const EDITOR_WIDTH: f32 = 760.;
const EDITOR_HEIGHT: f32 = 400.;
/// How many unchanged lines stand round a change before the rest is folded.
const CONTEXT: usize = 2;
/// How many lines the large diff has, and every how many lines one changed.
const LARGE_LINES: u32 = 10_000;
const LARGE_EVERY: u32 = 40;
/// The large file: how many lines it has, and the one its key goes to.
const FILE_LINES: u32 = 50_000;
const FAR_LINE: u32 = 40_000;

pub fn group() -> Group {
    Group {
        title: "Developer tools",
        icon: IconName::SquareTerminal,
        lead: "What a developer's tools show.",
        source: include_str!("tools.rs"),
        entries: vec![
            Entry {
                title: "Graph",
                about: "What comes after what: nodes in columns by how much lies before them; the state as colour. Tab \
                        moves through the nodes, → ← along the edges, ↑ ↓ within a column; Enter or double-click \
                        opens, Esc lets go, F shows everything; ⇧ with the arrows pans, + and − zoom.",
                states: vec![
                    state!("Plan", graph),
                    state!("Chosen", graph_chosen),
                    state!("Wide", graph_large),
                ],
            },
            Entry {
                title: "Network",
                about: "What belongs together: dots coloured by their group round one in the middle, laid out by \
                        their ties; names beside them, only those that matter when zoomed far out; a few glow now and \
                        then. Tab goes from the middle outward, the arrows to the nearest dot that way; Enter or \
                        double-click opens, Esc lets go, F shows everything; ⇧ with the arrows pans, + and − zoom.",
                states: vec![state!("Known", network), state!("Chosen", network_chosen)],
            },
            Entry {
                title: "Diff",
                about: "A file's changes, stacked or side by side; changed words marked, gaps folded. ↑ ↓ walk, ⌥↑ ⌥↓ \
                    from change to change, Enter opens the line, ⇧⌘D switches the view, dragging selects text, ⌘C \
                    copies. Long lines are scrolled across or broken, and an app may move the view itself. \
                        Several files stand in one view, each under its name.",
                states: vec![
                    state!("Unified", diff),
                    state!("Split", diff_split),
                    state!("Folded", diff_folded),
                    state!("Several files", diff_files),
                    state!("With buttons", diff_hunks),
                    state!("Large", diff_large),
                    state!("With comment", diff_insert),
                    state!("Long lines", diff_long),
                ],
            },
            Entry {
                title: "File",
                about: "A file to read: its lines with their numbers, coloured by language, however many there are. An \
                    app marks lines and goes to one, and marks what is looked for; long lines are scrolled across or \
                    broken. ↑ ↓ Page Up Page Down Home End walk, ← → scroll across, dragging selects text, a \
                    double-click a word, ⌘A everything, ⌘C copies.",
                states: vec![
                    state!("Marked", file),
                    state!("Searched", file_searched),
                    state!("Large", file_large),
                    state!("Long lines", file_long),
                ],
            },
            Entry {
                title: "Terminal",
                about: "A program's screen: cells in the 16, 256 or any colours, frames, blocks and the arrows of an \
                    input line drawn to the cell, the cursor in its shape. Typing goes to the program, dragging \
                    selects (double for a word, triple for the line), ⌘C copies, ⌘V pastes, ⌘-click opens a link, the \
                    wheel scrolls through the history. Flat, it has no well: it lies on what it fills.",
                states: vec![
                    state!("Shell", terminal),
                    state!("Colours", terminal_colours),
                    state!("Full screen", terminal_full),
                    state!("Selection", terminal_chosen),
                    state!("Cursors", terminal_cursors),
                    state!("Flat", terminal_flat),
                ],
            },
            Entry {
                title: "Editor",
                about: "An editor's surface: rows with syntax colours, line numbers, the cursor's line tinted, a \
                    selection across lines, search matches, bracket pairs and diagnostics as a wavy line; a wrapped \
                    line without a number, wide characters on two cells. The text, the wrapping and what a key does \
                    are the app's core's work; here the wheel and the scrollbar scroll, typing does nothing. Plus \
                    folds with a chevron and a pill, indent guides, headers pinned at the top, a minimap and the \
                    cursor's glide; the stops of a snippet and the trail an agent leaves in the file. Flat, it has no \
                    well: it lies on the slab or card it fills.",
                states: vec![
                    state!("Code", editor),
                    state!("Search", editor_found),
                    state!("Cursors", editor_cursors),
                    state!("Folded", editor_folded),
                    state!("Sticky", editor_sticky),
                    state!("Minimap", editor_minimap),
                    state!("Glide", editor_glide),
                    state!("Snippet", editor_snippet),
                    state!("Trail", editor_trail),
                    state!("Flat", editor_flat),
                ],
            },
            Entry {
                title: "Vi",
                about: "An editor with modes: the mode's pill at the bottom right — quiet in normal mode, in the \
                    accent where it writes —, before it a half-typed command and a macro's register; the bottom row \
                    for the command line with its own cursor or a message, errors in red. The keys go to the app's \
                    core; dead keys outside writing arrive at once as their own character (compose).",
                states: vec![
                    state!("Normal", vi_normal),
                    state!("Insert", vi_insert),
                    state!("Visual", vi_visual),
                    state!("Command", vi_command),
                    state!("Message", vi_message),
                ],
            },
            Entry {
                title: "Search hits",
                about: "A search across files, as its pane shows it: a group for each file — its name, its folder \
                    quietly, how many hits, open or shut — and a row for each hit, its line's number and the words \
                    round it with the hit lit. Groups come as they are found; what is lit and open keeps its place, \
                    by each group's key. Only the rows in sight are drawn.",
                states: vec![state!("Hits", search_hits)],
            },
            Entry {
                title: "Language server",
                about: "What an editor shows of a language server: signs for problems beside the numbers and their \
                    message after the line, a symbol as a link while ⌘ is held, the list of a completion and of code \
                    actions (SuggestionList, the lit item's documentation beside it where the window has room) and \
                    the card of a documentation or signature (CodeCard: the problems on top with the sign of the \
                    margin, the path quiet, the code flat on the card, the docs, an action at the foot with its keys; \
                    a fade while more follows). List and card leave keys and focus with the editor: the app's core \
                    moves the light.",
                states: vec![
                    state!("Problems", editor_problems),
                    state!("Completion", editor_completion),
                    state!("Code actions", editor_actions),
                    state!("Hover", editor_hover),
                    state!("Problem", editor_problem_card),
                    state!("Signature", editor_signature),
                ],
            },
        ],
    }
}

/// The screen is held (`TerminalScreen`) and updated by the app; here a stand-in echoes what is typed, and the
/// history is made up on asking (`screens.rs`).
fn terminal(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let screen = window.use_keyed_state("terminal-shell", cx, |_, cx| {
        screens::screen(screens::shell(), cx)
    });
    let typed = window.use_keyed_state("terminal-typed", cx, |_, _| String::new());
    let (echoed, asked) = (screen.clone(), screen.clone());
    terminal_framed(
        TerminalView::new("terminal-shell", screens::name("Shell"), &screen)
            .on_input(move |input, _, cx| {
                let update = typed.update(cx, |typed, _| screens::echo(typed, input, PROMPT_ROW));
                if let Some(update) = update {
                    echoed.update(cx, |screen, cx| screen.apply(update, cx));
                }
            })
            .on_history(move |ask, _, cx| {
                let lines = screens::history(&ask);
                asked.update(cx, |screen, cx| {
                    screen.give_history(ask.serial, ask.lines.start, lines, cx)
                });
            }),
    )
}

fn terminal_colours(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let screen = window.use_keyed_state("terminal-colours", cx, |_, cx| {
        screens::screen(screens::colours(), cx)
    });
    terminal_framed(TerminalView::new(
        "terminal-colours",
        screens::name("Colours"),
        &screen,
    ))
}

fn terminal_full(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let screen = window.use_keyed_state("terminal-full", cx, |_, cx| {
        screens::screen(screens::full_screen(), cx)
    });
    terminal_framed(TerminalView::new(
        "terminal-full",
        screens::name("Processes"),
        &screen,
    ))
}

fn terminal_chosen(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let screen = window.use_keyed_state("terminal-chosen", cx, |_, cx| {
        let mut screen = screens::screen(screens::shell(), cx);
        // From the listing's third line into its fifth, as a drag would choose it.
        screen.choose(Some(((3, 34), (5, 48))), cx);
        screen
    });
    terminal_framed(TerminalView::new(
        "terminal-chosen",
        screens::name("Selection"),
        &screen,
    ))
}

fn terminal_cursors(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let shapes = [
        ("Block", CursorShape::Block, "ls"),
        ("Underline", CursorShape::Underline, "cd .."),
        ("Bar", CursorShape::Bar, "git status"),
    ];
    let mut row = div().flex().gap(grown(CURSOR_GAP));
    for (name, shape, command) in shapes {
        let id = SharedString::from(format!("terminal-cursor-{name}"));
        let screen: Entity<TerminalScreen> = window.use_keyed_state(id.clone(), cx, |_, cx| {
            screens::screen(screens::cursor(shape, command), cx)
        });
        row = row.child(
            div()
                .w(grown(CURSOR_WIDTH))
                .h(grown(CURSOR_HEIGHT))
                .child(TerminalView::new(id, screens::name(name), &screen)),
        );
    }
    row.into_any_element()
}

/// A terminal that fills a pane lies on its slab's ground; here on the card's. What is inverted reads on it too.
fn terminal_flat(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let screen = window.use_keyed_state("terminal-flat", cx, |_, cx| {
        screens::screen(screens::full_screen(), cx)
    });
    terminal_framed(
        TerminalView::new("terminal-flat", screens::name("Processes"), &screen).flat(true),
    )
}

fn terminal_framed(view: TerminalView) -> AnyElement {
    div()
        .w(grown(TERMINAL_WIDTH))
        .h(grown(TERMINAL_HEIGHT))
        .child(view)
        .into_any_element()
}

/// The editor's frames come from the app's core; here a stand-in gives the rows in view of a fixed sample
/// (`editing.rs`) and scrolls them. A selection over two lines, an error waved under.
fn editor(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let chosen = editing::find(4, "seen", 0).1.start;
    let (wrong, wrong_cells) = editing::find(13, "\"1\"", 0);
    let cursors = vec![editing::cursor(5, 7, EditorCursorShape::Bar)];
    let marks = vec![
        // To the line's end and one cell past it: the line break is chosen too.
        editing::mark(4, chosen..35, MarkKind::Selection),
        editing::mark(5, 0..7, MarkKind::Selection),
        editing::mark(wrong, wrong_cells, MarkKind::Error),
    ];
    let sample = Sample {
        current: 5,
        cursors,
        marks,
        ..Sample::default()
    };
    editor_sample("editor-code", sample, 0., window, cx)
}

/// A search for "and" in what was chosen, standing on its second match; the cursor's word where it occurs again,
/// a bracket pair, and the other diagnostics.
fn editor_found(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let mut marks: Vec<EditorMark> = [12, 13]
        .into_iter()
        .flat_map(|line| editing::whole_line(line, MarkKind::FindScope))
        .collect();
    marks.extend((0..3).map(|nth| {
        let (row, cells) = editing::find(12, "and", nth);
        let kind = if nth == 1 {
            MarkKind::MatchCurrent
        } else {
            MarkKind::Match
        };
        editing::mark(row, cells, kind)
    }));
    for (line, nth) in [(4, 0), (6, 0), (8, 0)] {
        let (row, cells) = editing::find(line, "seen", nth);
        marks.push(editing::mark(row, cells, MarkKind::WordHighlight));
    }
    let (open, open_cells) = editing::find(3, "{", 0);
    marks.push(editing::mark(open, open_cells, MarkKind::BracketPair));
    marks.push(editing::mark(9, 0..1, MarkKind::BracketPair));
    for (line, needle, kind) in [
        (4, "mut", MarkKind::Info),
        (14, "unwrap_or_default", MarkKind::Warning),
        (14, "found", MarkKind::Hint),
    ] {
        let (row, cells) = editing::find(line, needle, 0);
        marks.push(editing::mark(row, cells, kind));
    }
    let cursors = vec![editing::cursor(8, 4, EditorCursorShape::Block)];
    let sample = Sample {
        current: 8,
        cursors,
        marks,
        ..Sample::default()
    };
    editor_sample("editor-found", sample, 0., window, cx)
}

/// Several cursors at once, as a core gives them: one on each of three lines.
fn editor_cursors(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let cursors: Vec<EditorCursor> = (4..7)
        .map(|row| editing::cursor(row, 4, EditorCursorShape::Bar))
        .collect();
    let sample = Sample {
        current: 5,
        cursors,
        ..Sample::default()
    };
    editor_sample("editor-cursors", sample, 0., window, cx)
}

/// A snippet's loop filled in: its first stop, "word", chosen with the cursor at its end; its second, "text", framed;
/// its last, at the end of the body, a line where it takes no cell.
fn editor_snippet(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let (row, word) = editing::find(5, "word", 0);
    let (_, text) = editing::find(5, "text", 0);
    let (body, end) = editing::find(6, ";", 0);
    let sample = Sample {
        current: 5,
        cursors: vec![editing::cursor(row, word.end, EditorCursorShape::Bar)],
        marks: vec![
            editing::mark(row, word, MarkKind::Selection),
            editing::mark(row, text, MarkKind::SnippetStop),
            editing::mark(body, end.end..end.end, MarkKind::SnippetStop),
        ],
        ..Sample::default()
    };
    editor_sample("editor-snippet", sample, 0., window, cx)
}

/// An agent changed three lines on the disc: they glow, the oldest fading, its name at the end of the last.
fn editor_trail(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let sample = Sample {
        current: 11,
        cursors: vec![editing::cursor(11, 11, EditorCursorShape::Bar)],
        trail: vec![(4, 0.55), (5, 0.8), (6, 1.)],
        flag: Some((6, "Agent")),
        ..Sample::default()
    };
    editor_sample("editor-trail", sample, 0., window, cx)
}

/// A language server's problems: signs beside the numbers, each line's message after it, waves under the words;
/// ⌘ held over the call of `count`, a link under it and a hand for the pointer.
fn editor_problems(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let problems = vec![
        (4, Severity::Info, "variable does not need to be mutable"),
        (13, Severity::Error, "cannot add `&str` to `u8`"),
        (
            14,
            Severity::Warning,
            "`unwrap_or_default` hides a missing word",
        ),
        (15, Severity::Hint, "`found` could be inlined"),
    ];
    let mut marks: Vec<EditorMark> = [
        (4, "mut", MarkKind::Info),
        (13, "\"1\"", MarkKind::Error),
        (14, "unwrap_or_default", MarkKind::Warning),
        (15, "found", MarkKind::Hint),
    ]
    .into_iter()
    .map(|(line, needle, kind)| {
        let (row, cells) = editing::find(line, needle, 0);
        editing::mark(row, cells, kind)
    })
    .collect();
    let (row, cells) = editing::find(12, "count", 0);
    marks.push(editing::mark(row, cells, MarkKind::Link));
    let sample = Sample {
        current: 13,
        cursors: vec![editing::cursor(14, 4, EditorCursorShape::Bar)],
        marks,
        problems,
        pointer_link: true,
        ..Sample::default()
    };
    editor_sample("editor-problems", sample, 0., window, cx)
}

/// A completion after "words.ge": what matched firmer, the kinds as badges, the types at the right, the lit item's
/// documentation beside it; the core moves the light, the editor keeps the keys.
fn editor_completion(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let (row, cells) = editing::find(14, "get", 0);
    let items = [
        ("get", SymbolKind::Method, "fn(&self, &Q) -> Option<&V>"),
        (
            "get_mut",
            SymbolKind::Method,
            "fn(&mut self, &Q) -> Option<&mut V>",
        ),
        (
            "get_key_value",
            SymbolKind::Method,
            "fn(&self, &Q) -> Option<(&K, &V)>",
        ),
        ("hasher", SymbolKind::Method, "fn(&self) -> &S"),
        ("GREETING", SymbolKind::Constant, "&str"),
        ("generic", SymbolKind::Snippet, "fn …<T>() {}"),
    ]
    .map(|(label, kind, detail)| {
        let matched = if label.starts_with("ge") { 0..2 } else { 0..0 };
        Suggestion::new(label)
            .kind(kind)
            .matched([matched])
            .detail(detail)
    });
    // The lit item's documentation beside the list: right of it, or left where the window ends.
    let doc = CodeCard::new("editor-completion-doc", "Documentation")
        .code("rust", "fn get<Q>(&self, k: &Q) -> Option<&V>")
        .markdown("Returns a reference to the value of the key, if the map holds it.")
        .most(size(px(360.), px(200.)));
    let list = SuggestionList::new("editor-completion-list", "Suggestions", items)
        .lit(Some(0))
        .beside(doc);
    let sample = Sample {
        current: 14,
        cursors: vec![editing::cursor(
            row,
            cells.start + 2,
            EditorCursorShape::Bar,
        )],
        ..Sample::default()
    };
    let laid = vec![(row, cells.start, false, list.into_any_element())];
    editor_with("editor-completion", sample, 0., laid, window, cx)
}

/// What can be done at "mut", numbered as the keys that take it; what cannot is greyed, its reason a tooltip.
fn editor_actions(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let (row, cells) = editing::find(4, "mut", 0);
    let items = [
        Suggestion::new("Remove `mut`"),
        Suggestion::new("Rename `seen`"),
        Suggestion::new("Inline `seen`"),
        Suggestion::new("Extract into function").disabled("Select an expression first"),
    ];
    let list = SuggestionList::new("editor-actions-list", "Actions", items)
        .numbered(true)
        .width(280.)
        .lit(Some(0));
    let sample = Sample {
        current: 4,
        cursors: vec![editing::cursor(row, cells.start, EditorCursorShape::Bar)],
        marks: vec![editing::mark(row, cells.clone(), MarkKind::Info)],
        ..Sample::default()
    };
    let laid = vec![(row, cells.start, false, list.into_any_element())];
    editor_with("editor-actions", sample, 0., laid, window, cx)
}

/// The pointer rests on the call of `count`: its documentation on a card above it.
fn editor_hover(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let (row, cells) = editing::find(12, "count", 0);
    let card = CodeCard::new("editor-hover-card", "Documentation")
        .path("katalog::sample")
        .code("rust", "fn count(text: &str) -> HashMap<&str, usize>")
        .markdown(
            "Counts how often each word occurs — ideographs as well. Words are split at **white space**; \
             punctuation stays with its word.\n\n# Examples\n\n```rust\nlet seen = count(\"a b a\");\n\
             assert_eq!(seen[\"a\"], 2);\n```\n\nSee also `str::split_whitespace`.",
        )
        .most(size(px(460.), px(220.)));
    let sample = Sample {
        current: 14,
        cursors: vec![editing::cursor(14, 4, EditorCursorShape::Bar)],
        marks: vec![editing::mark(row, cells.clone(), MarkKind::WordHighlight)],
        ..Sample::default()
    };
    let laid = vec![(row, cells.start, true, card.into_any_element())];
    editor_with("editor-hover", sample, 0., laid, window, cx)
}

/// The pointer rests on a mistake: the problem on top of the card, then what the thing is, a fix at its foot.
fn editor_problem_card(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let (row, cells) = editing::find(13, "\"1\"", 0);
    let card = CodeCard::new("editor-problem-card", "Documentation")
        .problems([
            Problem::new(
                Severity::Error,
                "cannot add `&str` to `u8`\nno implementation for `u8 + &str`",
            )
            .source("rustc E0277")
            .spoken("Error"),
            Problem::new(
                Severity::Hint,
                "consider parsing the string: `\"1\".parse::<u8>()`",
            )
            .source("rustc")
            .spoken("Hint"),
        ])
        .path("core::primitive")
        .code("rust", "&'static str")
        .markdown("String slices: a view into a string, borrowed for as long as the program runs.")
        .action("Fix…", Some("cmd-.".into()), |_, _| {});
    let sample = Sample {
        current: 13,
        cursors: vec![editing::cursor(row, cells.start, EditorCursorShape::Bar)],
        marks: vec![editing::mark(row, cells.clone(), MarkKind::Error)],
        problems: vec![(13, Severity::Error, "cannot add `&str` to `u8`")],
        ..Sample::default()
    };
    let laid = vec![(row, cells.start, true, card.into_any_element())];
    editor_with("editor-problem-card", sample, 0., laid, window, cx)
}

/// Writing the call of `count`: its signature above, the parameter being written firmer, its words below.
fn editor_signature(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let (row, cells) = editing::find(12, "count(", 0);
    let code = "fn count(text: &str) -> HashMap<&str, usize>";
    let spans = editing::spans_of(3);
    let card = CodeCard::new("editor-signature-card", "Signature")
        .signature(code, spans, Some(9..19))
        .markdown("`text` — the words to count, split at white space.");
    let sample = Sample {
        current: 12,
        cursors: vec![editing::cursor(row, cells.end, EditorCursorShape::Bar)],
        ..Sample::default()
    };
    let laid = vec![(row, cells.start, true, card.into_any_element())];
    editor_with("editor-signature", sample, 0., laid, window, cx)
}

/// An editor that fills its pane, on the slab's own ground — here on the card's: the cursor's line, what is chosen, the
/// minimap and the mode's pill tell themselves from it.
fn editor_flat(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let sample = Sample {
        current: 5,
        cursors: vec![editing::cursor(5, 7, EditorCursorShape::Block)],
        marks: vec![editing::mark(4, 4..35, MarkKind::Selection)],
        minimap: true,
        mode: Some(editing::mode("NORMAL", ModeTone::Normal)),
        flat: true,
        ..Sample::default()
    };
    editor_sample("editor-flat", sample, 0., window, cx)
}

/// Vi waiting for a command: a block cursor, "2d" half typed before the quiet pill.
fn vi_normal(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let sample = Sample {
        current: 5,
        cursors: vec![editing::cursor(5, 8, EditorCursorShape::Block)],
        mode: Some(EditorMode {
            pending: "2d".into(),
            ..editing::mode("NORMAL", ModeTone::Normal)
        }),
        ..Sample::default()
    };
    editor_sample("vi-normal", sample, 0., window, cx)
}

/// Vi writing, while a macro is recorded into `q`: a bar for the cursor, the pill in the accent.
fn vi_insert(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let sample = Sample {
        current: 8,
        cursors: vec![editing::cursor(8, 8, EditorCursorShape::Bar)],
        mode: Some(EditorMode {
            recording: Some("q".into()),
            ..editing::mode("INSERT", ModeTone::Insert)
        }),
        ..Sample::default()
    };
    editor_sample("vi-insert", sample, 0., window, cx)
}

/// A block chosen across three lines: a selection on each of its rows, the pill neutral as a selection is.
fn vi_visual(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let marks = (4..7)
        .map(|row| editing::mark(row, 4..12, MarkKind::Selection))
        .collect();
    let sample = Sample {
        current: 6,
        cursors: vec![editing::cursor(6, 11, EditorCursorShape::Block)],
        marks,
        mode: Some(editing::mode("VISUAL BLOCK", ModeTone::Visual)),
        ..Sample::default()
    };
    editor_sample("vi-visual", sample, 0., window, cx)
}

/// A substitution being written in the bottom row, its cursor its own; the matches of "and" in the text.
fn vi_command(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let marks = (0..3)
        .map(|nth| {
            let (row, cells) = editing::find(12, "and", nth);
            editing::mark(row, cells, MarkKind::Match)
        })
        .collect();
    let text = "%s/and/or/g";
    let sample = Sample {
        current: 12,
        cursors: vec![editing::cursor(12, 4, EditorCursorShape::Block)],
        marks,
        mode: Some(editing::mode("COMMAND", ModeTone::Normal)),
        command_line: Some(CommandLine {
            prompt: ":".into(),
            text: text.into(),
            cursor: text.len(),
            waiting_register: false,
        }),
        ..Sample::default()
    };
    editor_sample("vi-command", sample, 0., window, cx)
}

/// What went wrong, in the bottom row in the colour of danger.
fn vi_message(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let sample = Sample {
        current: 0,
        cursors: vec![editing::cursor(0, 0, EditorCursorShape::Block)],
        mode: Some(editing::mode("NORMAL", ModeTone::Normal)),
        message: Some(EditorMessage {
            text: "E492: Not an editor command: wq!!".into(),
            error: true,
        }),
        ..Sample::default()
    };
    editor_sample("vi-message", sample, 0., window, cx)
}

/// An editor on the sample from the row the wheel and the scrollbar moved it to.
fn editor_sample(
    id: &'static str,
    sample: Sample,
    top: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    editor_with(id, sample, top, Vec::new(), window, cx)
}

/// Where a sample's overlay is laid: its row, its cell, and whether it hangs above the row.
type Laid = (usize, u32, bool, AnyElement);

/// An editor on the sample, with what the app lays over its text.
fn editor_with(
    id: &'static str,
    sample: Sample,
    top: f32,
    overlays: Vec<Laid>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let screen = window.use_keyed_state(id, cx, |_, cx| EditorScreen::new(cx));
    // Where the view stands, in rows and a fraction; how many rows are shown; a row's height, a cell's width.
    let view = window.use_keyed_state(SharedString::from(format!("{id}-view")), cx, move |_, _| {
        (top, 0usize, px(1.), px(1.))
    });
    let (top, shown, row_height, cell_width) = *view.read(cx);
    let first_row = top.floor() as usize;
    let mut frame = editing::frame(first_row, shown, &sample, cell_width, row_height);
    frame.offset = row_height * top.fract();
    screen.update(cx, |screen, cx| {
        if screen.frame() != &frame {
            screen.show(frame, cx);
        }
    });
    let last = editing::rows(sample.current, sample.folded)
        .len()
        .saturating_sub(1) as f32;
    let (scrolled, dragged, sized) = (view.clone(), view.clone(), view);
    div()
        .w(grown(EDITOR_WIDTH))
        .h(grown(EDITOR_HEIGHT))
        .child(
            overlays
                .into_iter()
                .fold(
                    EditorView::new(id, "main.rs", &screen)
                        .glow(sample.glide.is_some())
                        .flat(sample.flat),
                    |view, (row, cell, above, element)| {
                        if above {
                            view.overlay_above(row, cell, element)
                        } else {
                            view.overlay(row, cell, element)
                        }
                    },
                )
                .on_scroll(move |delta, _, _, cx| {
                    scrolled.update(cx, |(top, _, height, _), cx| {
                        *top = (*top - f32::from(delta.y) / f32::from(*height)).clamp(0., last);
                        cx.notify();
                    });
                })
                .on_scroll_to(move |row, _, cx| {
                    dragged.update(cx, |(top, _, _, _), cx| {
                        *top = row.clamp(0., last);
                        cx.notify();
                    });
                })
                .on_resize(move |metrics, _, cx| {
                    sized.update(cx, |(_, shown, height, width), cx| {
                        (*shown, *height, *width) =
                            (metrics.shown, metrics.row_height, metrics.cell_width);
                        cx.notify();
                    });
                }),
        )
        .into_any_element()
}

/// The first function's body folded: a closed chevron beside its head, a pill after it; the other blocks' chevrons
/// show while the pointer is over the gutter.
fn editor_folded(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let sample = Sample {
        current: 3,
        cursors: vec![editing::cursor(3, 3, EditorCursorShape::Bar)],
        folded: true,
        ..Sample::default()
    };
    editor_sample("editor-folded", sample, 0., window, cx)
}

/// Scrolled into the loop: the heads of the function and of the loop stay pinned at the top.
fn editor_sticky(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let sample = Sample {
        current: 8,
        cursors: vec![editing::cursor(8, 8, EditorCursorShape::Bar)],
        ..Sample::default()
    };
    editor_sample("editor-sticky", sample, 6., window, cx)
}

/// The document in small at the right, its slider over the rows in view.
fn editor_minimap(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let sample = Sample {
        current: 5,
        cursors: vec![editing::cursor(5, 7, EditorCursorShape::Bar)],
        minimap: true,
        ..Sample::default()
    };
    editor_sample("editor-minimap", sample, 0., window, cx)
}

/// One frame of a glide: the cursor on its way from the function's head down into the loop, its streak behind it,
/// glowing.
fn editor_glide(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let sample = Sample {
        current: 6,
        cursors: vec![editing::cursor(6, 9, EditorCursorShape::Block)],
        glide: Some(((14., 5.4), (30., 3.))),
        ..Sample::default()
    };
    editor_sample("editor-glide", sample, 0., window, cx)
}

/// The plan's nodes and edges are the app's data, made once (`Plan::small` below); the graph lays them out.
fn graph(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let (chose, opened) = (
        ctx.set(|store, id| store.graph_chosen = id),
        ctx.set(|store, said: SharedString| store.graph_said = said),
    );
    let plan = &ctx.store.plan;
    let named = plan.nodes.clone();
    div()
        .flex()
        .flex_col()
        .gap(grown(SAID_GAP))
        .child(graph_framed(
            GraphView::new("graph", "Plan", plan.nodes.clone(), plan.edges.clone())
                .chosen(ctx.store.graph_chosen)
                .words(graph_words())
                .on_choose(move |id, _, cx| chose(id, cx))
                .on_open(move |id, _, cx| {
                    let title = named
                        .iter()
                        .find(|node| node.id == id)
                        .map(|node| node.title.clone());
                    opened(format!("Opened: {}", title.unwrap_or_default()).into(), cx)
                }),
        ))
        .child(ctx.store.graph_said.clone())
        .into_any_element()
}

fn graph_chosen(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let plan = &ctx.store.plan;
    graph_framed(
        GraphView::new(
            "graph-chosen",
            "Plan",
            plan.nodes.clone(),
            plan.edges.clone(),
        )
        .chosen(Some(3))
        .words(graph_words()),
    )
}

fn graph_large(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let large = &ctx.store.large_plan;
    graph_framed(
        GraphView::new(
            "graph-large",
            "Large plan",
            large.nodes.clone(),
            large.edges.clone(),
        )
        .words(graph_words()),
    )
}

/// Someone's people, places and topics, round them: the app's data, made anew for each sample.
fn known() -> (Vec<NetworkNode>, Vec<NetworkEdge>) {
    // Groups: 1 people, 2 places, 3 topics, 4 projects, 5 work.
    let node = |id: u64, name: &'static str, group: usize, about: &'static str| {
        NetworkNode::new(id, name).group(group).about(about)
    };
    let nodes = vec![
        NetworkNode::new(1, "You").middle(),
        node(2, "Ada", 1, "person, sister"),
        node(3, "Ben", 1, "person, friend"),
        node(4, "Cara", 1, "person, Ada's daughter"),
        node(5, "Dan", 1, "person, Ada's husband"),
        node(6, "Elsa", 1, "person, grandmother"),
        node(7, "Finn", 1, "person, climbing partner"),
        node(8, "Gia", 1, "person, neighbour"),
        node(9, "Hugo", 1, "person, chess club"),
        node(10, "Lisbon", 2, "place, holidays"),
        node(11, "Porto", 2, "place"),
        node(12, "Berlin", 2, "place, where you live"),
        node(13, "Allotment", 2, "place, the garden"),
        node(14, "Old flat", 2, "place, no longer").faded(),
        node(15, "Chess", 3, "topic"),
        node(16, "Jazz", 3, "topic"),
        node(17, "Bouldering", 3, "topic"),
        node(18, "Sourdough", 3, "topic"),
        node(19, "Rust", 3, "topic"),
        node(20, "Garden shed", 4, "project"),
        node(21, "Openings book", 4, "project, on chess openings"),
        node(22, "Bike repair", 4, "project"),
        node(23, "New kitchen", 4, "project"),
        node(24, "Studio", 5, "work, the company"),
        node(25, "Iris", 5, "person, team lead"),
        node(26, "Jonas", 5, "person, colleague"),
        node(27, "Kai", 5, "person, colleague"),
        node(28, "Release 2.0", 5, "work, due in March"),
        node(29, "Hiring", 5, "work").faded(),
    ];
    let ties = [
        (1, 2),
        (1, 3),
        (1, 6),
        (1, 7),
        (1, 8),
        (1, 12),
        (1, 15),
        (1, 16),
        (1, 17),
        (1, 18),
        (1, 19),
        (1, 20),
        (1, 23),
        (1, 24),
        (1, 13),
        (1, 10),
        (2, 4),
        (2, 5),
        (2, 6),
        (4, 5),
        (2, 10),
        (5, 11),
        (10, 11),
        (3, 15),
        (3, 16),
        (3, 22),
        (9, 15),
        (9, 21),
        (15, 21),
        (1, 21),
        (7, 17),
        (7, 3),
        (8, 13),
        (8, 18),
        (13, 20),
        (13, 18),
        (12, 13),
        (12, 22),
        (12, 23),
        (6, 18),
        (24, 25),
        (24, 26),
        (24, 27),
        (24, 28),
        (25, 28),
        (26, 28),
        (27, 19),
        (19, 28),
        (26, 16),
        (24, 12),
    ];
    let mut edges: Vec<NetworkEdge> = ties
        .into_iter()
        .map(|(from, to)| NetworkEdge::new(from, to))
        .collect();
    edges.push(NetworkEdge::new(1, 14).faded());
    edges.push(NetworkEdge::new(25, 29).faded());
    (nodes, edges)
}

fn network(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let (nodes, edges) = known();
    network_room(NetworkView::new("network", "What is known", nodes, edges).into_any_element())
}

fn network_chosen(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let (nodes, edges) = known();
    network_room(
        NetworkView::new("network-chosen", "What is known", nodes, edges)
            .chosen(Some(2))
            .into_any_element(),
    )
}

/// The room a network is shown in.
fn network_room(view: AnyElement) -> AnyElement {
    div()
        .w(grown(NETWORK_WIDTH))
        .h(grown(NETWORK_HEIGHT))
        .child(view)
        .into_any_element()
}

fn graph_framed(view: GraphView) -> AnyElement {
    div()
        .w(grown(GRAPH_WIDTH))
        .h(grown(GRAPH_HEIGHT))
        .child(view)
        .into_any_element()
}

/// What the graph says of its states, in English.
fn graph_words() -> GraphWords {
    GraphWords {
        neutral: "not started".into(),
        live: "running".into(),
        attention: "needs attention".into(),
        waiting: "waiting".into(),
        done: "done".into(),
        failed: "failed".into(),
    }
}

/// A plan's steps as nodes and edges.
pub struct Plan {
    pub nodes: Arc<[GraphNode]>,
    pub edges: Arc<[GraphEdge]>,
}

impl Plan {
    /// A plan of six cards, two reviews, a start and a goal.
    pub fn small() -> Self {
        let card = |id: u64, kind: &str, title: &str, foot: &str, tone: GraphTone| {
            GraphNode::card(id, title)
                .badge(format!("#{id} · {kind}"))
                .subtitle(foot)
                .tone(tone)
        };
        let nodes = vec![
            GraphNode::pill(START, "Start"),
            card(
                1,
                "Schema",
                "Extend cards with dependencies",
                "Worker · merged",
                GraphTone::Done,
            ),
            card(
                2,
                "View",
                "Show the plan as a graph",
                "Worker · working",
                GraphTone::Live,
            ),
            card(
                3,
                "Check",
                "Reject cycles in dependencies",
                "Worker · asking",
                GraphTone::Attention,
            ),
            card(
                4,
                "Text",
                "Documentation of the flow",
                "Writer · open",
                GraphTone::Neutral,
            ),
            card(
                5,
                "Tests",
                "Tests for the layout",
                "Tester · open",
                GraphTone::Neutral,
            ),
            card(
                6,
                "Data",
                "Import old plans",
                "Worker · failed",
                GraphTone::Failed,
            ),
            card(
                101,
                "Review",
                "Review of #1",
                "Reviewer · approved",
                GraphTone::Done,
            ),
            card(
                102,
                "Review",
                "Review of #2",
                "Reviewer · waiting",
                GraphTone::Waiting,
            ),
            GraphNode::pill(GOAL, "Goal").subtitle("Open"),
        ];
        let edges = vec![
            GraphEdge::new(START, 1),
            GraphEdge::new(START, 2),
            GraphEdge::new(START, 6),
            GraphEdge::new(1, 101),
            GraphEdge::new(101, 3),
            GraphEdge::new(2, 102).dashed(),
            GraphEdge::new(102, 4).dashed(),
            GraphEdge::new(3, 5),
            GraphEdge::new(4, GOAL),
            GraphEdge::new(5, GOAL),
            GraphEdge::new(6, GOAL),
        ];
        Self {
            nodes: nodes.into(),
            edges: edges.into(),
        }
    }

    /// A plan of twenty cards in six columns, each following one or two of the column before.
    pub fn large() -> Self {
        let tones = [
            GraphTone::Live,
            GraphTone::Neutral,
            GraphTone::Waiting,
            GraphTone::Attention,
            GraphTone::Neutral,
            GraphTone::Failed,
        ];
        let mut nodes = vec![GraphNode::pill(START, "Start")];
        let mut edges = Vec::new();
        let mut before: Vec<u64> = vec![START];
        let mut next = 1;
        for (column, &rows) in BROAD.iter().enumerate() {
            let mut this = Vec::new();
            for row in 0..rows {
                let tone = if column < 2 {
                    GraphTone::Done
                } else {
                    tones[(column + row as usize) % tones.len()]
                };
                nodes.push(
                    GraphNode::card(next, format!("Step {} of stage {}", row + 1, column + 1))
                        .badge(format!("#{next}"))
                        .subtitle("Worker")
                        .tone(tone),
                );
                let first = before[row as usize % before.len()];
                edges.push(GraphEdge::new(first, next));
                let second = before[(row as usize + 1) % before.len()];
                if second != first && row % 2 == 1 {
                    edges.push(GraphEdge::new(second, next));
                }
                this.push(next);
                next += 1;
            }
            // A card of the column before that none of this column follows leads to its last card.
            if let Some(&end) = this.last() {
                for &unfollowed in &before {
                    if !edges.iter().any(|edge| edge.from == unfollowed) {
                        edges.push(GraphEdge::new(unfollowed, end));
                    }
                }
            }
            before = this;
        }
        for &last in &before {
            edges.push(GraphEdge::new(last, GOAL));
        }
        nodes.push(GraphNode::pill(GOAL, "Goal").subtitle("Open"));
        Self {
            nodes: nodes.into(),
            edges: edges.into(),
        }
    }
}

fn diff(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let (row, layout) = (
        ctx.set(|store, row| store.diff_row = Some(row)),
        ctx.set(|store, layout| store.diff_layout = layout),
    );
    framed(
        DiffView::new("diff", "Changes in take.rs", ctx.store.diffs.small.clone())
            .layout(ctx.store.diff_layout)
            .current(ctx.store.diff_row)
            .words(english())
            .on_current(move |at, _, cx| row(at, cx))
            .on_layout(move |to, _, cx| layout(to, cx)),
    )
}

fn diff_split(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let row = ctx.set(|store, row| store.diff_row = Some(row));
    framed(
        DiffView::new(
            "diff-split",
            "Changes in take.rs",
            ctx.store.diffs.small.clone(),
        )
        .layout(DiffLayout::Split)
        .current(ctx.store.diff_row)
        .words(english())
        .on_current(move |at, _, cx| row(at, cx)),
    )
}

fn diff_folded(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let open = ctx.set(|store, _: Unfold| store.diff_unfolded = true);
    let rows = if ctx.store.diff_unfolded {
        ctx.store.diffs.unfolded.clone()
    } else {
        ctx.store.diffs.folded.clone()
    };
    framed(
        DiffView::new("diff-folded", "Changes in mixer.rs", rows)
            .words(english())
            .on_unfold(move |_gap, way, _, cx| open(way, cx)),
    )
}

fn diff_files(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let diffs = &ctx.store.diffs;
    let rows: Vec<DiffRow> = [
        ("crates/hall/src/take.rs", &diffs.small),
        ("crates/hall/src/mixer.rs", &diffs.folded),
    ]
    .into_iter()
    .flat_map(|(path, rows)| {
        std::iter::once(DiffRow::File(path.into())).chain(rows.iter().cloned())
    })
    .collect();
    framed(DiffView::new("diff-files", "Changes in two files", rows.into()).words(english()))
}

fn diff_hunks(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let said = ctx.set(|store, said: SharedString| store.diff_said = said);
    div()
        .flex()
        .flex_col()
        .gap(grown(SAID_GAP))
        .child(framed(
            DiffView::new(
                "diff-hunks",
                "Changes in mixer.rs",
                ctx.store.diffs.folded.clone(),
            )
            .hunk_actions([HunkAction::Stage, HunkAction::Discard])
            .words(english())
            .on_hunk(move |hunk, action, _, cx| {
                let done = match action {
                    HunkAction::Discard => "Discarded",
                    HunkAction::Stage => "Staged",
                    HunkAction::Unstage => "Unstaged",
                };
                said(format!("{done}: change {}", hunk + 1).into(), cx)
            }),
        ))
        .child(ctx.store.diff_said.clone())
        .into_any_element()
}

fn diff_large(_: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let rows = cx.default_global::<LargeDiff>().0.clone();
    framed(DiffView::new("diff-large", "Changes in table.rs", rows).words(english()))
}

fn diff_insert(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    framed(
        DiffView::new(
            "diff-insert",
            "Changes in take.rs",
            ctx.store.diffs.small.clone(),
        )
        .words(english())
        .insert(5, |_, cx| {
            let palette = Palette::of(cx);
            div()
                .m(grown(COMMENT_ROOM))
                .p(grown(COMMENT_PAD))
                .rounded(grown(COMMENT_CORNER))
                .bg(palette.card)
                .border_1()
                .border_color(schimmer::parts::line(&palette))
                .font_family(".SystemUIFont")
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Ada"))
                .child("Better to compare the duration itself here, not the seconds.")
                .into_any_element()
        }),
    )
}

fn diff_long(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let rows = ctx.store.diffs.long.clone();
    let commented = rows.len() - 3;
    let view = DiffView::new("diff-long", "Changes in notes.md", rows)
        .words(english())
        .wraps(true)
        .track(&ctx.store.diff_place)
        .insert(commented, |_, cx| {
            let palette = Palette::of(cx);
            div()
                .m(grown(COMMENT_ROOM))
                .p(grown(COMMENT_PAD))
                .rounded(grown(COMMENT_CORNER))
                .bg(palette.card)
                .child("Two sentences would read better here.")
                .into_any_element()
        });
    let down = ctx.set(|store, pages| store.diff_place.scroll_pages(pages));
    let up = down.clone();
    let reach = ctx.set(|store, row| store.diff_place.reach(row));
    div()
        .flex()
        .flex_col()
        .gap(grown(SAID_GAP))
        .child(
            div()
                .flex()
                .gap(grown(SAID_GAP))
                .child(Key::new("up", "Page up").on_click(move |_, _, cx| up(-1., cx)))
                .child(Key::new("down", "Page down").on_click(move |_, _, cx| down(1., cx)))
                .child(
                    Key::new("reach", "To the comment")
                        .on_click(move |_, _, cx| reach(commented, cx)),
                ),
        )
        .child(framed(view))
        .into_any_element()
}

fn file(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    framed(
        FileView::new("file", "take.rs", TAKE_NEW)
            .language("rust")
            .marks(6..=9),
    )
}

fn file_searched(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let all = hits_in(MIXER_NEW, "take").len();
    let at = ctx.store.file_hit;
    let to = ctx.set(|store, hit| store.file_hit = hit);
    let back = to.clone();
    let view = FileView::new("file-searched", "mixer.rs", MIXER_NEW)
        .language("rust")
        .found(Sought::new("take").current(at));
    div()
        .flex()
        .flex_col()
        .gap(grown(SAID_GAP))
        .child(
            h_flex()
                .gap(grown(SAID_GAP))
                .child(
                    Key::icon_only("previous", IconName::ArrowUp, "Previous")
                        .on_click(move |_, _, cx| back((at + all - 1) % all, cx)),
                )
                .child(
                    Key::icon_only("next", IconName::ArrowDown, "Next")
                        .on_click(move |_, _, cx| to((at + 1) % all, cx)),
                )
                .child(format!("“take”: {} of {all}", at + 1)),
        )
        .child(framed(view))
        .into_any_element()
}

fn file_large(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let text = cx.default_global::<LargeFile>().0.clone();
    let view = FileView::new("file-large", "table.rs", text)
        .language("rust")
        .marks(FAR_LINE..=FAR_LINE)
        .track(&ctx.store.file_place);
    let go = ctx.set(|store, line| store.file_place.go_to(line));
    div()
        .flex()
        .flex_col()
        .gap(grown(SAID_GAP))
        .child(
            Key::new("go", format!("To line {FAR_LINE}"))
                .on_click(move |_, _, cx| go(FAR_LINE, cx)),
        )
        .child(framed(view))
        .into_any_element()
}

fn file_long(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    framed(FileView::new("file-long", "notes.md", NOTES_NEW).wraps(true))
}

/// A diff or a file in a frame of its size.
fn framed(view: impl IntoElement) -> AnyElement {
    div()
        .w(grown(DIFF_WIDTH))
        .h(grown(DIFF_HEIGHT))
        .child(view)
        .into_any_element()
}

/// What the diffs say, in English.
fn english() -> DiffWords {
    DiffWords {
        added: "added".into(),
        removed: "removed".into(),
        unchanged: "unchanged".into(),
        line: "Line".into(),
        hidden: std::rc::Rc::new(|count| {
            if count == 1 {
                "1 line hidden".into()
            } else {
                format!("{count} lines hidden").into()
            }
        }),
        unfold_up: "Show lines above".into(),
        unfold_down: "Show lines below".into(),
        unfold_all: "Show all lines".into(),
        discard: "Discard".into(),
        stage: "Stage".into(),
        unstage: "Unstage".into(),
    }
}

/// The diffs the samples show, worked out once.
pub struct Diffs {
    pub small: Arc<[DiffRow]>,
    pub folded: Arc<[DiffRow]>,
    pub unfolded: Arc<[DiffRow]>,
    pub long: Arc<[DiffRow]>,
}

impl Diffs {
    pub fn new() -> Self {
        Self {
            small: rows_of(TAKE_OLD, TAKE_NEW, false).into(),
            folded: rows_of(MIXER_OLD, MIXER_NEW, true).into(),
            unfolded: rows_of(MIXER_OLD, MIXER_NEW, false).into(),
            long: rows_of(NOTES_OLD, NOTES_NEW, false).into(),
        }
    }
}

/// The large diff, made when it is first shown.
struct LargeDiff(Arc<[DiffRow]>);

impl Default for LargeDiff {
    fn default() -> Self {
        let mut rows = Vec::new();
        let (mut old, mut new) = (1, 1);
        for at in 1..=LARGE_LINES {
            let text = format!("    let cell_{at} = sheet.value({at}).unwrap_or_default();");
            if at % LARGE_EVERY == 0 {
                let changed =
                    format!("    let cell_{at} = sheet.value({at}).unwrap_or(Cell::EMPTY);");
                let hunk = (at / LARGE_EVERY - 1) as usize;
                let words = changed_words(&text, &changed);
                rows.push(DiffRow::Line(
                    DiffLine::new(Change::Removed, Some(old), None, text.clone())
                        .spans(spans_of(&text))
                        .words(vec![words.0])
                        .hunk(hunk)
                        .head(format!("@@ −{old} +{new} @@")),
                ));
                rows.push(DiffRow::Line(
                    DiffLine::new(Change::Added, None, Some(new), changed.clone())
                        .spans(spans_of(&changed))
                        .words(vec![words.1])
                        .hunk(hunk),
                ));
            } else {
                rows.push(DiffRow::Line(
                    DiffLine::new(Change::Same, Some(old), Some(new), text.clone())
                        .spans(spans_of(&text)),
                ));
            }
            old += 1;
            new += 1;
        }
        Self(rows.into())
    }
}

impl Global for LargeDiff {}

/// The large file, made when it is first shown.
struct LargeFile(SharedString);

impl Default for LargeFile {
    fn default() -> Self {
        let line = |at| format!("let cell_{at} = sheet.value({at}).unwrap_or_default();\n");
        Self((1..=FILE_LINES).map(line).collect::<String>().into())
    }
}

impl Global for LargeFile {}

const TAKE_OLD: &str = "use std::time::Duration;

/// How long a take may run.
const LONGEST: u64 = 600;

pub fn trim(take: &Take) -> Take {
    let end = take.len().min(LONGEST);
    take.cut(0, end)
}

pub fn louder(take: &mut Take, by: f32) {
    for sample in take.samples_mut() {
        *sample *= by;
    }
}";

const TAKE_NEW: &str = "use std::time::Duration;

/// How long a take may run, in seconds.
const LONGEST: Duration = Duration::from_secs(600);

pub fn trim(take: &Take) -> Take {
    let end = take.length().min(LONGEST);
    take.cut(Duration::ZERO, end)
}

pub fn louder(take: &mut Take, by: f32) {
    for sample in take.samples_mut() {
        *sample = (*sample * by).clamp(-1.0, 1.0);
    }
}";

const NOTES_OLD: &str = "# Notes on the mixer

A take is trimmed to the longest a take may run before it goes to the mixer, so that no take can hold the others up.

- Each take has a level of its own, from silent to full, and keeps it when another take is added or taken away again.
- What is louder than full is cut.

The mix is written when the last take has ended. Until then it can be stopped, and what was mixed so far is thrown away.

## Open

- How is a take named that has no name of its own, and who says so: the mixer, or whoever hands the take in?
- Does the level of a take move at once, or does it glide there within a few milliseconds, so that no click is heard?";

const NOTES_NEW: &str = "# Notes on the mixer

A take is trimmed to the longest a take may run, ten minutes, before it goes to the mixer, so that no take can hold the \
others up.

- Each take has a level of its own, from silent to full, and keeps it when another take is added or taken away again.
- What is louder than full is clamped to the range a sample may have, one by one, and never makes the whole mix quieter.

The mix is written when the last take has ended. Until then it can be stopped, and what was mixed so far is thrown away.

## Open

- How is a take named that has no name of its own, and who says so: the mixer, or whoever hands the take in?
- Does the level of a take glide there within a few milliseconds, so that no click is heard?";

const MIXER_OLD: &str = "use crate::take::Take;

/// A mixer of takes: each with its own level.
pub struct Mixer {
    takes: Vec<Take>,
    levels: Vec<f32>,
}

impl Mixer {
    pub fn new() -> Self {
        Self { takes: Vec::new(), levels: Vec::new() }
    }

    pub fn add(&mut self, take: Take) {
        self.takes.push(take);
        self.levels.push(1.0);
    }

    pub fn level(&self, at: usize) -> f32 {
        self.levels[at]
    }

    pub fn set_level(&mut self, at: usize, level: f32) {
        self.levels[at] = level;
    }

    pub fn len(&self) -> usize {
        self.takes.len()
    }

    pub fn mix(&self) -> Vec<f32> {
        let mut out = Vec::new();
        for (take, level) in self.takes.iter().zip(&self.levels) {
            take.add_into(&mut out, *level);
        }
        out
    }
}";

const MIXER_NEW: &str = "use crate::take::Take;

/// A mixer of takes: each with its own level, from silent to full.
pub struct Mixer {
    takes: Vec<Take>,
    levels: Vec<f32>,
}

impl Mixer {
    pub fn new() -> Self {
        Self { takes: Vec::new(), levels: Vec::new() }
    }

    pub fn add(&mut self, take: Take) {
        self.takes.push(take);
        self.levels.push(1.0);
    }

    pub fn level(&self, at: usize) -> f32 {
        self.levels[at]
    }

    pub fn set_level(&mut self, at: usize, level: f32) {
        self.levels[at] = level.clamp(0.0, 1.0);
    }

    pub fn len(&self) -> usize {
        self.takes.len()
    }

    pub fn mix(&self) -> Vec<f32> {
        let longest = self.takes.iter().map(Take::len).max().unwrap_or(0);
        let mut out = vec![0.0; longest];
        for (take, level) in self.takes.iter().zip(&self.levels) {
            take.add_into(&mut out, *level);
        }
        out
    }
}";

/// The words of the language the samples are in.
const KEYWORDS: &[&str] = &[
    "use", "const", "pub", "fn", "let", "mut", "for", "in", "impl", "struct", "self", "Self",
    "return", "if", "else",
];

/// The kinds of the words of a line of Rust, roughly: enough for a sample.
fn spans_of(line: &str) -> Vec<Span> {
    let bytes = line.as_bytes();
    let mut spans = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let rest = &line[at..];
        let byte = bytes[at];
        let (length, token) = if rest.starts_with("//") {
            (rest.len(), Token::Comment)
        } else if byte == b'"' {
            (
                rest[1..].find('"').map_or(rest.len(), |end| end + 2),
                Token::String,
            )
        } else if byte.is_ascii_digit() {
            (
                rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_'))
                    .unwrap_or(rest.len()),
                Token::Number,
            )
        } else if byte.is_ascii_alphabetic() || byte == b'_' {
            let length = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            let word = &rest[..length];
            let token = if KEYWORDS.contains(&word) {
                Token::Keyword
            } else if word.chars().all(|c| c.is_ascii_uppercase() || c == '_') && word.len() > 1 {
                Token::Constant
            } else if word.starts_with(|c: char| c.is_ascii_uppercase()) {
                Token::Type
            } else if rest[length..].starts_with('(') {
                Token::Function
            } else {
                Token::Plain
            };
            (length, token)
        } else if "=+-*/<>!&|".contains(byte as char) {
            (1, Token::Operator)
        } else if "(){}[];:,.".contains(byte as char) {
            (1, Token::Punctuation)
        } else {
            (rest.chars().next().map_or(1, char::len_utf8), Token::Plain)
        };
        if token != Token::Plain {
            spans.push(Span::new(at..at + length, token));
        }
        at += length;
    }
    spans
}

/// The words that differ between two lines: what lies between their common start and their common end.
fn changed_words(old: &str, new: &str) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
    let start = old
        .char_indices()
        .zip(new.chars())
        .find(|((_, a), b)| a != b)
        .map_or(old.len().min(new.len()), |((at, _), _)| at);
    let tail = old[start..]
        .chars()
        .rev()
        .zip(new[start..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum::<usize>();
    (start..old.len() - tail, start..new.len() - tail)
}

/// The rows of the diff between `old` and `new`, by their longest common lines; unchanged lines further than
/// `CONTEXT` from a change are folded where `folded`.
fn rows_of(old: &str, new: &str, folded: bool) -> Vec<DiffRow> {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    // The longest common lines, from the end.
    let mut common = vec![vec![0usize; new.len() + 1]; old.len() + 1];
    for a in (0..old.len()).rev() {
        for b in (0..new.len()).rev() {
            common[a][b] = if old[a] == new[b] {
                common[a + 1][b + 1] + 1
            } else {
                common[a + 1][b].max(common[a][b + 1])
            };
        }
    }
    let mut steps = Vec::new();
    let (mut a, mut b) = (0, 0);
    while a < old.len() || b < new.len() {
        if a < old.len() && b < new.len() && old[a] == new[b] {
            steps.push((Change::Same, Some(a), Some(b)));
            (a, b) = (a + 1, b + 1);
        } else if a < old.len() && (b == new.len() || common[a + 1][b] >= common[a][b + 1]) {
            // What goes comes before what comes in its place.
            steps.push((Change::Removed, Some(a), None));
            a += 1;
        } else {
            steps.push((Change::Added, None, Some(b)));
            b += 1;
        }
    }
    let near = |at: usize| {
        steps[at.saturating_sub(CONTEXT)..(at + CONTEXT + 1).min(steps.len())]
            .iter()
            .any(|(change, ..)| *change != Change::Same)
    };
    let mut rows = Vec::new();
    let (mut hunk, mut gap, mut hidden, mut in_hunk) = (0, 0, 0u32, false);
    for (at, &(change, a, b)) in steps.iter().enumerate() {
        let text = a.map_or_else(|| new[b.unwrap_or_default()], |a| old[a]);
        if !near(at) {
            if in_hunk {
                hunk += 1;
                in_hunk = false;
            }
            if folded {
                hidden += 1;
                continue;
            }
        } else if hidden > 0 {
            rows.push(DiffRow::Fold(
                DiffFold::new(gap, hidden).label("impl Mixer").ways([
                    Unfold::Up,
                    Unfold::Down,
                    Unfold::All,
                ]),
            ));
            gap += 1;
            hidden = 0;
        }
        let number = |at: Option<usize>| at.map(|at| at as u32 + 1);
        let mut line = DiffLine::new(change, number(a), number(b), text).spans(spans_of(text));
        if near(at) {
            if !in_hunk {
                line = line.head(format!(
                    "@@ −{} +{} @@",
                    a.map_or(0, |a| a + 1),
                    b.map_or(0, |b| b + 1)
                ));
                in_hunk = true;
            }
            line = line.hunk(hunk);
        }
        rows.push(DiffRow::Line(line));
    }
    if hidden > 0 {
        rows.push(DiffRow::Fold(
            DiffFold::new(gap, hidden).ways([Unfold::Up, Unfold::All]),
        ));
    }
    // A run of removed lines followed by a run of added ones: their changed words, the first against the first.
    let mut at = 0;
    while at < rows.len() {
        let run = |from: usize, change: Change| {
            rows[from..]
                .iter()
                .take_while(|row| matches!(row, DiffRow::Line(line) if line.change == change))
                .count()
        };
        let removed = run(at, Change::Removed);
        let added = run(at + removed, Change::Added);
        for step in 0..removed.min(added) {
            let (before, after) = rows.split_at_mut(at + removed);
            if let (DiffRow::Line(old), DiffRow::Line(new)) =
                (&mut before[at + step], &mut after[step])
            {
                let (old_words, new_words) = changed_words(&old.text, &new.text);
                old.words = vec![old_words].into();
                new.words = vec![new_words].into();
            }
        }
        at += (removed + added).max(1);
    }
    rows
}

fn search_hits(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    // Where the hit stands in the words round it, in UTF-16 units: here plain ASCII, where they are bytes too.
    let hit = |line: u32, text: &'static str| {
        let at = text.find("Palette").unwrap_or_default();
        Hit::new(line, text, at..at + "Palette".len())
    };
    let file = |root_and_way: &'static str, name: &'static str, place: &'static str| {
        HitGroup::new(root_and_way, name)
            .place(place)
            .icon(IconName::File)
    };
    div()
        .w(grown(HITS_WIDTH))
        .child(
            SearchHits::new(
                "search-hits",
                "Hits",
                [
                    file("0:shell/paint.rs", "paint.rs", "crates/schimmer/src/shell").hits([
                        hit(352, "pub struct Palette {"),
                        hit(397, "impl Palette {"),
                        hit(812, "fn dressed(appearance: Appearance) -> Palette {"),
                    ]),
                    file("0:parts/card.rs", "card.rs", "crates/schimmer/src/parts")
                        .hits([hit(11, "use crate::shell::{OnCard, Palette};")]),
                    file("0:parts/hits.rs", "hits.rs", "crates/schimmer/src/parts").hits([
                        hit(20, "use crate::shell::Palette;"),
                        hit(240, "    palette: Palette,"),
                    ]),
                ],
            )
            .summary("6 hits in 3 files")
            .height(HITS_HEIGHT)
            .on_pick(|_, _, _, _| {}),
        )
        .into_any_element()
}
