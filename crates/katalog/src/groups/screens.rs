//! The terminal samples' screens: what a program would have drawn — a shell with its prompt, the colours a terminal
//! knows, a program that fills the screen with boxes and bars —, made as cells, the way an app's parser hands them
//! over. And a stand-in for a program that only echoes what is typed.

use gpui_kit::{Context, SharedString};
use schimmer::parts::terminal::{
    CursorShape, HistoryAsk, TermCell, TermColor, TermCursor, TermInput, TermUpdate, TerminalScreen,
};

/// How many columns the sample screens are wide.
pub const COLS: usize = 88;
/// The shell's one link.
const LINK: &str = "https://example.org/schimmer/terminal";
/// How many lines the shell's history holds.
const HISTORY: u64 = 120;
/// How many columns a colour of the sixteen, and a grey, take.
const SWATCH: usize = 4;
/// How many of the 256 colours' cube stand in one line.
const CUBE_LINE: u8 = 72;
/// How wide a box of the full-screen program is, and its bars.
const BOX: usize = 44;
const BAR: usize = 24;
/// The partial blocks, one eighth to seven eighths wide.
const EIGHTHS: [char; 7] = ['▏', '▎', '▍', '▌', '▋', '▊', '▉'];

/// How a stretch of a line looks.
#[derive(Clone, Copy)]
struct Ink {
    fg: TermColor,
    bg: TermColor,
    bold: bool,
    inverse: bool,
    link: u32,
}

const PLAIN: Ink = Ink {
    fg: TermColor::Default,
    bg: TermColor::Default,
    bold: false,
    inverse: false,
    link: 0,
};

/// Text in colour `index` of the sixteen.
fn fg(index: u8) -> Ink {
    Ink {
        fg: TermColor::Indexed(index),
        ..PLAIN
    }
}

/// Text in colour `index`, bold.
fn bold(index: u8) -> Ink {
    Ink {
        bold: true,
        ..fg(index)
    }
}

/// A segment of the prompt: on colour `index`, its text in the ground's colour.
fn segment(index: u8) -> Ink {
    Ink {
        inverse: true,
        ..fg(index)
    }
}

/// The arrow from a segment in colour `from` to one in `to` (or the ground).
fn arrow(from: u8, to: Option<u8>) -> (&'static str, Ink) {
    let ink = Ink {
        bg: to.map_or(TermColor::Default, TermColor::Indexed),
        ..fg(from)
    };
    ("\u{e0b0}", ink)
}

/// A ground of `colour`.
fn ground(colour: TermColor) -> Ink {
    Ink {
        bg: colour,
        ..PLAIN
    }
}

/// Whether `ch` takes two columns: the wide characters the samples use.
fn wide(ch: char) -> bool {
    matches!(u32::from(ch), 0x1100..=0x115f | 0x2e80..=0xa4cf | 0xac00..=0xd7a3 | 0xf900..=0xfaff | 0xff00..=0xff60)
}

/// A line of the screen: `stretches` laid into cells, filled to the screen's width.
fn line(stretches: &[(&str, Ink)]) -> Vec<TermCell> {
    let mut cells = Vec::with_capacity(COLS);
    for (text, ink) in stretches {
        for ch in text.chars() {
            let cell = TermCell {
                fg: ink.fg,
                bg: ink.bg,
                bold: ink.bold,
                inverse: ink.inverse,
                link: ink.link,
                ..TermCell::new(ch)
            };
            if wide(ch) {
                cells.push(cell.wide());
                cells.push(TermCell::spacer());
            } else {
                cells.push(cell);
            }
        }
    }
    cells.resize(COLS, TermCell::default());
    cells.truncate(COLS);
    cells
}

/// The prompt, then `command`.
fn prompt(command: &str) -> Vec<TermCell> {
    line(&[
        (" ✔ ", segment(2)),
        arrow(2, Some(4)),
        (" ~/Entwicklung/Schimmer ", segment(4)),
        arrow(4, Some(8)),
        (" main ", segment(8)),
        arrow(8, None),
        (" ", PLAIN),
        (command, PLAIN),
    ])
}

/// Where the cursor stands after the prompt and `typed`: the prompt's arrow, a space, what is typed.
fn prompt_end(typed: &str) -> u16 {
    let arrow = prompt("")
        .iter()
        .rposition(|cell| cell.ch != ' ')
        .map_or(0, |last| last + 1);
    u16::try_from(arrow + 1 + typed.chars().count()).unwrap_or(u16::MAX)
}

/// A whole screen of `lines`, the cursor at `cursor`.
fn whole(lines: Vec<Vec<TermCell>>, cursor: TermCursor) -> TermUpdate {
    TermUpdate {
        whole: true,
        rows: lines.into_iter().map(Some).collect(),
        cursor,
        ..TermUpdate::default()
    }
}

/// A screen showing `update`, for a sample to keep.
pub fn screen(update: TermUpdate, cx: &mut Context<TerminalScreen>) -> TerminalScreen {
    let mut screen = TerminalScreen::new(cx);
    screen.apply(update, cx);
    screen
}

/// A shell after a listing and a test run, a link in its output, waiting at the prompt; with a history.
pub fn shell() -> TermUpdate {
    let listing = |rights: &str, size: &str, name: &str, ink: Ink, rest: &str| {
        line(&[
            (rights, PLAIN),
            ("  1 roman  staff ", PLAIN),
            (size, PLAIN),
            (" 3 Dez 09:12 ", PLAIN),
            (name, ink),
            (rest, PLAIN),
        ])
    };
    let lines = vec![
        prompt("ls -l"),
        line(&[("insgesamt 48", PLAIN)]),
        listing("drwxr-xr-x", "  160", "crates", bold(4), ""),
        listing("-rw-r--r--", " 1204", "Cargo.toml", PLAIN, ""),
        listing("-rwxr-xr-x", "  388", "bauen.sh", bold(2), ""),
        listing("lrwxr-xr-x", "   18", "docs", fg(6), " -> ../Schimmer-docs"),
        listing("-rw-r--r--", " 2210", "説明.md", PLAIN, ""),
        prompt("cargo test"),
        line(&[
            ("   Compiling", bold(2)),
            (" schimmer v0.12.0 (crates/schimmer)", PLAIN),
        ]),
        line(&[("warning", bold(3)), (": unused variable: `rest`", PLAIN)]),
        line(&[("error[E0308]", bold(1)), (": mismatched types", PLAIN)]),
        line(&[
            ("test result: ", PLAIN),
            ("ok", fg(2)),
            (". 224 passed; 0 failed", PLAIN),
        ]),
        line(&[("Anleitung: ", PLAIN), (LINK, Ink { link: 1, ..fg(4) })]),
        prompt(""),
    ];
    let cursor = TermCursor {
        row: 13,
        col: prompt_end(""),
        ..TermCursor::default()
    };
    TermUpdate {
        scrollback: HISTORY,
        new_links: vec![LINK.into()],
        ..whole(lines, cursor)
    }
}

/// The history's lines `ask` asks for, as the app's terminal would give them.
pub fn history(ask: &HistoryAsk) -> Vec<Vec<TermCell>> {
    ask.lines
        .clone()
        .take_while(|back| *back <= HISTORY)
        .map(|back| {
            let number = format!("{:>4}", HISTORY + 1 - back);
            line(&[
                (number.as_str(), fg(8)),
                ("  früher: eine Zeile des Verlaufs", PLAIN),
            ])
        })
        .collect()
}

/// The sixteen colours, the 256, and colours given as red, green and blue.
pub fn colours() -> TermUpdate {
    let swatches = |from: u8| {
        let mut cells = Vec::new();
        for index in from..from + 8 {
            let label = format!("{index:>3} ");
            cells.extend(line(&[(&label, fg(index))]).into_iter().take(SWATCH));
            cells.extend(
                line(&[(&" ".repeat(SWATCH), ground(TermColor::Indexed(index)))])
                    .into_iter()
                    .take(SWATCH),
            );
        }
        cells.resize(COLS, TermCell::default());
        cells
    };
    let cube = |from: u8| {
        let mut cells: Vec<TermCell> = (from..from.saturating_add(CUBE_LINE).min(232))
            .map(|index| TermCell::new(' ').bg(TermColor::Indexed(index)))
            .collect();
        cells.resize(COLS, TermCell::default());
        cells
    };
    let greys = {
        let mut cells: Vec<TermCell> = (232..=255)
            .flat_map(|index| {
                std::iter::repeat_n(TermCell::new(' ').bg(TermColor::Indexed(index)), 3)
            })
            .collect();
        cells.resize(COLS, TermCell::default());
        cells
    };
    let gradient = |shade: fn(f32) -> (u8, u8, u8)| {
        let mut cells: Vec<TermCell> = (0..CUBE_LINE)
            .map(|at| {
                let (r, g, b) = shade(f32::from(at) / f32::from(CUBE_LINE - 1));
                TermCell::new(' ').bg(TermColor::Rgb(r, g, b))
            })
            .collect();
        cells.resize(COLS, TermCell::default());
        cells
    };
    let lines = vec![
        prompt("farben"),
        line(&[("Die sechzehn", bold(7))]),
        swatches(0),
        swatches(8),
        line(&[("Die 256: ein Würfel aus sechs Stufen, dann Grau", bold(7))]),
        cube(16),
        cube(88),
        cube(160),
        greys,
        line(&[("Rot, Grün und Blau", bold(7))]),
        gradient(|t| (level(1. - t), level(t), level(0.5 - (t - 0.5).abs()))),
        gradient(|t| (level(t), level(t * 0.6), level(1. - t))),
        line(&[
            ("fett", bold(7)),
            ("  ", PLAIN),
            ("schwach", PLAIN),
            ("  kursiv  unterstrichen  durchgestrichen  ", PLAIN),
            ("vertauscht", segment(5)),
        ]),
        prompt(""),
    ];
    let mut update = whole(
        lines,
        TermCursor {
            row: 13,
            col: prompt_end(""),
            ..TermCursor::default()
        },
    );
    // The faint, slanted, underlined and struck words of the last line but one.
    if let Some(Some(cells)) = update.rows.get_mut(12) {
        let styled =
            |cells: &mut [TermCell], from: usize, len: usize, style: fn(TermCell) -> TermCell| {
                for cell in cells.iter_mut().skip(from).take(len) {
                    *cell = style(*cell);
                }
            };
        styled(cells, 6, 7, TermCell::dim);
        styled(cells, 15, 6, TermCell::italic);
        styled(cells, 23, 13, TermCell::underline);
        styled(cells, 38, 15, TermCell::strike);
    }
    update
}

/// A channel `t` of the way from none to full.
fn level(t: f32) -> u8 {
    // The channel runs from 0 to 255: the cast keeps it.
    (t.clamp(0., 1.) * 255.).round() as u8
}

/// A bar `share` full, `BAR` columns wide, in partial blocks.
fn bar(share: f32) -> String {
    // Eighths of a column: the bar is never wider than its columns.
    let eighths = (share.clamp(0., 1.) * (BAR * 8) as f32).round() as usize;
    let mut bar = "█".repeat(eighths / 8);
    if !eighths.is_multiple_of(8) {
        bar.push(EIGHTHS[eighths % 8 - 1]);
    }
    let filled = bar.chars().count();
    bar.push_str(&" ".repeat(BAR - filled));
    bar
}

/// A line of a box: `left` and `right` inside its sides.
fn boxed(left: &str, right: &str) -> String {
    let inner = BOX - 2;
    let room = inner.saturating_sub(left.chars().count() + right.chars().count());
    format!("│{left}{}{right}│", " ".repeat(room))
}

/// A box's top with its title, and its bottom.
fn box_top(title: &str) -> String {
    let rest = BOX - 4 - title.chars().count();
    format!("╭─ {title} {}╮", "─".repeat(rest.saturating_sub(1)))
}

fn box_bottom() -> String {
    format!("╰{}╯", "─".repeat(BOX - 2))
}

/// A program that fills the screen: boxes with bars, a table of processes, a row chosen, its keys at the foot.
pub fn full_screen() -> TermUpdate {
    let meter = |label: &str, share: f32, said: &str| {
        let bar = bar(share);
        boxed(&format!(" {label} ▕{bar}▏"), &format!("{said} "))
    };
    let pair =
        |left: String, right: String, left_ink: Ink| line(&[(&left, left_ink), (&right, fg(6))]);
    let header = format!(
        "{:<7}{:<10}{:>6}{:>10}  {:<52}",
        "  PID", "NUTZER", "CPU%", "SPEICHER", "BEFEHL"
    );
    let process = |pid: &str, user: &str, cpu: &str, memory: &str, command: &str| {
        format!("{pid:>5}  {user:<10}{cpu:>6}{memory:>10}  {command:<52}")
    };
    let keys = [
        ("F1", "Hilfe "),
        ("F3", "Suche "),
        ("F5", "Baum  "),
        ("F6", "Ordnen"),
        ("F9", "Beenden"),
        ("F10", "Ende  "),
    ];
    let mut foot: Vec<(String, Ink)> = Vec::new();
    for (key, said) in keys {
        foot.push((key.to_owned(), PLAIN));
        foot.push((said.to_owned(), segment(6)));
    }
    let foot: Vec<(&str, Ink)> = foot
        .iter()
        .map(|(text, ink)| (text.as_str(), *ink))
        .collect();
    let lines = vec![
        pair(box_top("Prozessor"), box_top("Speicher"), fg(2)),
        pair(
            meter("1", 0.52, " 52 %"),
            meter("Belegt", 0.59, "9,4 G"),
            fg(2),
        ),
        pair(
            meter("2", 0.81, " 81 %"),
            meter("Cache ", 0.19, "3,1 G"),
            fg(2),
        ),
        pair(
            meter("3", 0.07, "  7 %"),
            meter("Tausch", 0.02, "0,1 G"),
            fg(2),
        ),
        pair(
            meter("4", 0.33, " 33 %"),
            boxed(" Aufgaben 312, 1204 Fäden; 3 laufen", ""),
            fg(2),
        ),
        pair(box_bottom(), box_bottom(), fg(2)),
        line(&[(&header, segment(2))]),
        line(&[(
            &process("4211", "roman", "38.2", "1.2 G", "cargo test --workspace"),
            PLAIN,
        )]),
        line(&[(
            &process("4187", "roman", "21.7", "640 M", "rust-analyzer"),
            PLAIN,
        )]),
        line(&[(
            &process("3990", "roman", "12.4", "2.8 G", "katalog --page 7"),
            segment(4),
        )]),
        line(&[(
            &process("812", "root", "4.0", "96 M", "WindowServer"),
            PLAIN,
        )]),
        line(&[(&process("77", "root", "1.1", "48 M", "launchd"), PLAIN)]),
        line(&[(&process("4302", "roman", "0.6", "22 M", "zsh"), PLAIN)]),
        line(&[(
            &process("4303", "roman", "0.2", "12 M", "less README.md"),
            fg(8),
        )]),
        line(&[]),
        line(&foot),
    ];
    TermUpdate {
        alt_screen: true,
        ..whole(
            lines,
            TermCursor {
                visible: false,
                ..TermCursor::default()
            },
        )
    }
}

/// A short screen whose cursor has `shape`: a prompt, and the cursor after it.
pub fn cursor(shape: CursorShape, command: &str) -> TermUpdate {
    let lines = vec![line(&[("$ ", fg(2)), (command, PLAIN)]), line(&[])];
    let col = u16::try_from(2 + command.chars().count()).unwrap_or(u16::MAX);
    whole(
        lines,
        TermCursor {
            row: 0,
            col,
            shape,
            ..TermCursor::default()
        },
    )
}

/// A stand-in for the program: what is typed shows after the prompt; Backspace takes it back, Enter starts anew.
/// An app gives the input to its program instead.
pub fn echo(typed: &mut String, input: &TermInput, row: u16) -> Option<TermUpdate> {
    match input {
        TermInput::Text(text) | TermInput::Paste(text) => typed.push_str(text),
        TermInput::Key { key, .. } if key == "backspace" => {
            typed.pop();
        }
        TermInput::Key { key, .. } if key == "enter" => typed.clear(),
        _ => return None,
    }
    let mut rows = vec![None; usize::from(row)];
    rows.push(Some(prompt(typed)));
    Some(TermUpdate {
        rows,
        cursor: TermCursor {
            row,
            col: prompt_end(typed),
            ..TermCursor::default()
        },
        scrollback: HISTORY,
        // The shell's link stays: the table goes on after it.
        links_from: 1,
        ..TermUpdate::default()
    })
}

/// The text a sample's screen is called by.
pub fn name(of: &str) -> SharedString {
    SharedString::from(format!("Terminal: {of}"))
}
