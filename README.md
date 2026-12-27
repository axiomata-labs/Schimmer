# Schimmer

[![CI](https://github.com/axiomata-labs/Schimmer/actions/workflows/ci.yml/badge.svg)](https://github.com/axiomata-labs/Schimmer/actions/workflows/ci.yml)
![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)
![Rust 1.89+](https://img.shields.io/badge/rust-1.89%2B-orange)
![Platforms](https://img.shields.io/badge/platforms-macOS%20%7C%20Linux%20%7C%20Windows-lightgrey)

**A GUI library for desktop apps in Rust, on GPUI through [gpui-kit](https://crates.io/crates/gpui-kit).** Your
window is a set of slabs that float over the desktop. There is a rail to move between pages, two themes (Graphit,
dark, and Papier, light) and glass the desktop can shine through. Schimmer draws every part on the slabs itself, from
a key to an editor's surface.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/hero-light.png">
  <img alt="The Schimmer catalog: a rail of pages on the left and a slab with keys and switches, over glass"
       src="https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/hero-dark.png">
</picture>

## What is in it

- **The shell**
  - Slabs over the desktop and a rail on the left, top or bottom that folds — or a dock at the top. In a low window
    the folded rail shows its signs alone, and the page chosen is always in sight.
  - Slabs give way as drawers when the window narrows, or fold out of the row by hand behind a tab on their
    neighbour's edge — one may do both —, and floats lie over the window or over one slab, which they follow
    (`Float::over_slab`).
  - The system's blur is masked to the slabs.
  - A margin around them resizes the window, with its own frame on Linux.
- **The parts a full GUI framework needs**
  - Keys, switches, choices, sliders and fields — a number with its fraction as the region writes it
    (`NumberField::regional`) —, and tabs that grow fainter towards the side where more follow.
  - Forms, menus, a command palette and a finder whose rows the app finds (`Finder`, as on ⌘P), popovers, dialogs
    and toasts, of which a named one takes the place of the last (`Toast::named`).
  - What stands beside a page and leads through it (`Shelf`): rows with a sign, a state, a menu and keys of their own,
    in groups or in one another; the one shown lies on it as a card, of thousands only those in sight are drawn, and
    a row may be dragged off it onto what takes it (`ShelfRow::carries`). Under a name stand lines of short words or a
    passage with the words looked for marked (`ShelfWords`), before it a small sign of how it stands (`ShelfMark`) —
    a closed row shows the one in it that wants the reader most —, and a search leads through the rows from its field
    (`Shelf::ringed`, `Shelf::ring_after`).
  - Dates and times — a date that may be emptied again —, trees, breadcrumbs, long lists, a table and a data grid
    for many rows, and a search's hits grouped by file (`SearchHits`).
  - Charts, Markdown and code, a media player, a colour picker, a picture to crop, and a plane that zooms. Links are
    gone through with the arrows and heard by a screen reader, and so is code in a sentence that leads somewhere — the
    app says which and where (`Markdown::on_code`).
  - A block of code shown as the picture an app draws from it — a diagram, a formula (`Markdown::code_pictures`, in a
    conversation too): in its own size and never higher than its place allows, large by a click, its code by a key and
    in what is copied. Schimmer knows no such language: the app hands in the picture.
  - Pictures alone or in a set, opening large in a light box (`LightBox`) that zooms and goes through them by keys,
    wheel, trackpad and hand; an app opens one itself over its own list and gives it keys of its own.
  - A picture to draw on (`ImageMarkup`): a line by hand, an arrow, a rectangle and words in four colours, by hand or
    by keys, with steps back and forward. The app gets the marks as a value and paints them into the picture's own
    pixels, without a window, just as they were seen (`Markup::draw_on`).
  - Steps of work: what was done, to what and how it stands, each unfolding what came of it (`WorkSteps`).
  - A chat: messages in Markdown, an answer streaming in, and a field that offers commands and files as they are
    written (`/`, `@`), speaks into work under way and queues messages for after it.
  - Long conversations (`ChatHistory`): only what is in sight is drawn, and the place you read stays where it is.
    An app reads that place and gives it back (`ChatPlace::spot`), and scrolls by lines and pages with its own keys.
    Text is chosen over as many messages as you like and copied as it is read (`Selectable` elsewhere; an app's own
    plain words with `words(…).selectable()`). A search finds "ü" however it is written.
  - Boards whose items are dragged into order — lanes of a set width with their own heads, each scrolling its cards,
    the board sideways; a card follows the pointer whole, a lane may refuse it, lanes move by their heads; a card at
    work glows (`Alive`); a key of the app's own acts on the lane that holds the focus (`SortLane::on_key`).
- **Every part is complete**
  - It takes focus and answers Enter and Space.
  - It has a name a screen reader can say; headings, lists and tables say what they are.
  - It moves in one measure (`schimmer::motion`): menus, popovers, toasts, tooltips and notices fade in, chevrons
    turn, the rail glides as it folds — and all of it is there at once under reduced motion.
  - It keeps its click to itself.
- **The system's settings for access**
  - Reduced motion, more contrast and less transparency are read from macOS and GNOME, and followed while the app
    runs: edges and quiet words grow stronger, the slabs turn solid.
  - The words scale with GNOME's text size, or with an app's own setting (`shell::set_text_scale`), up to twice
    their size; every part grows with them (`parts::grown`).
  - What is read — a conversation, a diff, a page of Markdown — may have a typeface and a size of its own
    (`Reading`), chosen from every typeface there is (`FontPicker`); a menu that opens out of it stays the interface's.
- **Tools for developers**
  - A file's changes, or those of several with each file's name over them (`DiffView`), a graph of steps
    (`GraphView`) and a network of what belongs together (`NetworkView`).
  - A file to read (`FileView`): its lines with their numbers, coloured by language, only those in sight drawn; lines
    an app marks and goes to, what is looked for marked, text to choose and copy.
  - A studio's panes (`Panes`): splits across and down as deep as wanted, with seams that move, and groups of
    tabs in them — a tab dragged to a group's edge splits it, into its middle or its row joins it; the app keeps the
    tree and may give its own rule of where a drag lands.
  - A terminal's screen (feature `terminal`) and an editor's surface (feature `editor`), with a language server's
    suggestions and hover card. The app keeps its own parser and editor core; Schimmer draws them and passes on the
    keys, text and pointer. In a well of their own, or `flat` on the slab they fill.
  - An app's own schemes of code (`shell::code_theme`): each kind of word's colour, weight and slant, the ground,
    the cursor, the selection, the current line and the line numbers — in the editor, a block of code and a diff,
    where every colour of the library's on that ground is made to read.
- **Everything else an app needs**
  - Inter and JetBrains Mono built in, and for a terminal the symbols of a Nerd Font.
  - One undo history (⌘Z / ⇧⌘Z).
  - Menus written once: the system's menu bar on macOS, a bar in the window elsewhere.
  - Toolbars: one stop for the Tab key, the arrows from tool to tool, what does not fit in a menu for more; signs,
    names or both; a palette of tools down a slab's side, one of them chosen; a slab's head for an app without a
    rail (`Slab::head`, `Head`).
  - A window that opens again where it was left, on its screen (`window::keep_place`, `Opening::at`); where the place
    is kept is the app's.
  - The system's file dialogs.
  - Two languages for an app's texts, and the parts' own words in both: "Mehr", a calendar's months, "Strg". For any
    other language an app brings those words itself (`lang::set_words`).
  - Numbers, days and times as the system's region writes them — 1.284,5, 21.11.2026, 14:05 —, with the owner's own
    settings on macOS (the 24-hour switch, the first day of the week) and Linux's `LC_TIME` and `LC_NUMERIC`.

## Everyday parts

The parts most windows are made of, in Graphit and Papier.

| | |
|---|---|
| ![Keys: plain, primary in orange, quiet, destructive, icon only and disabled](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-key.png) | ![A choice of day, week and month, enabled and disabled](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-choice.png) |
| ![A checkbox and a group of radios, in the light theme](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-check.png) | ![Two switches, on and disabled, in the light theme](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-switch.png) |
| ![Text fields: plain, with an error, a search and a password](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-field.png) | ![Two selects, one chosen and one empty](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-select.png) |
| ![Tabs as a line with a count, as pills, and more than there is room for, the last of them faint, in the light theme](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-tabs.png) | ![A slider and a range with two handles, in the light theme](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-slider.png) |
| ![A form with labels beside the fields, a required mark, an error and a menu key](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-form.png) | ![A setting's row: its title, a sentence, an info key and a switch](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-setting.png) |
| ![Notices in four tones, in the light theme](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-notice.png) | ![Chips to filter, one with a cross, badges, and labels in hues with one due tomorrow, in the light theme](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-chips.png) |
| ![A table with a chosen row](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-table.png) | ![Progress: measured, unmeasured and a spinner](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-progress.png) |
| ![A toolbar: undo and redo, bold pressed, italic, underline and a menu to insert, in the light theme](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-toolbar.png) | ![A toolbar in a narrow room: the last tools in the menu behind the key for more, in the light theme](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-toolbar-narrow.png) |
| ![Toolbars whose tools show their names beside their signs, under them, and alone](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-toolbar-labels.png) | ![Palettes of drawing tools, one chosen: signs only, with names, and one too low for all](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/part-palette.png) |

## Gallery

The larger parts from the catalog, each in one of its states and with its code.

| | |
|---|---|
| ![An editor: syntax colours, the cursor's line, a selection, matched brackets and a squiggle](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/editor.png) | ![A language server's hover card: problems with their signs, the path, the signature and the docs](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/language-server.png) |
| **Editor** — the surface of a code editor; the app's core lays out the rows. | **Language server** — problems, the hover card, suggestions and a fix at its foot. |
| ![A terminal: a prompt, colours, the 256-colour palette and true colour](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/terminal.png) | ![A diff, unified and side by side, with changed words marked](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/diff.png) |
| **Terminal** — the cells an app's parser made, drawn and listened to. | **Diff** — unified or side by side, changed words marked, gaps folded, long lines broken or scrolled. |
| ![Line, bar, donut and scatter charts](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/charts.png) | ![A data grid in the light theme: sortable heads and a hundred thousand rows](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/data-grid.png) |
| **Charts** — lines and areas, bars, shares, points, a heatmap. | **Data grid** — 100,000 rows, only the visible ones built; sort, resize, reorder. |
| ![Two calendars: a single day and a range](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/calendar.png) | ![A colour picker with a field, hue and alpha sliders and swatches](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/colour.png) |
| **Calendar** — a day or a range, moved through with the arrow keys. | **Colour** — area, hue, opacity, hex and swatches. |
| ![A conversation: messages in Markdown with an attachment, and the field to write in](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/chat.png) | ![A graph of steps laid out in columns](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/graph.png) |
| **Chat** — messages in Markdown, attachments, an answer streaming in. | **Graph** — what comes after what, in columns on a plane that zooms. |
| ![The chat's field while an answer is written: two waiting messages over it, and keys to queue, to say it now and to stop](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/chat-at-work.png) | ![The chat's field with a slash in it: a list of commands over it, in the light theme](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/chat-suggestions.png) |
| **Chat, at work** — Enter speaks into the work, ⇥ queues a message for after it. | **Chat, suggestions** — commands and files, found as they are written. |
| ![Steps of work in a frame: a file read, a command that failed with its result unfolded, one refused, one that waits and one that runs](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/steps.png) | ![A search in a conversation: the words looked for marked in sentences and in code, the current place in ink, in the light theme](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/chat-search.png) |
| **Steps of work** — what was done, to what and how it stands; a step unfolds what came of it. | **Chat, search** — what is looked for is marked in words and code, and the place gone to comes into sight. |
| ![A long conversation: text chosen from the middle of one message to a later one, and keys that load earlier ones and go to the first](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/chat-long.png) | ![A diff of prose in the light theme: long lines broken, each number beside the beginning of its line](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/diff-long.png) |
| **Chat, long** — only what is in sight is drawn; text is chosen over many messages and copied as it is read. | **Diff, long lines** — broken where the app wants it, or scrolled across; an app moves the view itself. |
| ![A network of people and places round one dot in the middle, coloured by group](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/network.png) | ![A board of tasks: lanes with a name and a count, cards with labels in their hues and what is due](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/board.png) |
| **Network** — what belongs together, dots round a middle, coloured by group. | **Board** — lanes of a set width that refuse what may not go there and move by their heads; labels in hues. |
| ![Panes: code at the left, a terminal at work above a diff at the right, and a tab dragged onto the code's right edge, which marks half of it](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/panes.png) | ![A conversation in larger words than its settings above it: a picker of its typeface and a choice of its size, in the light theme](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/reading.png) |
| **Panes** — splits across and down as deep as wanted, groups of tabs; a tab dragged to an edge splits a group. | **Reading** — content in a typeface and a size of its own, apart from the interface's. |
| ![A shelf of projects: a project open with today's conversations, one running, one failed and shown as a card, one that waits](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/shelf.png) | ![A shelf of settings in the light theme: signs in circles, groups with a heading, the part shown lying on it as a card](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/shelf-settings.png) |
| **Shelf** — what stands beside a page: rows in rows, how each stands, a menu and keys per row. | **Shelf, settings** — the part shown lies on it as a card; in a window it folds, or is a drawer. |
| ![A shelf of sessions: one at work shown as a card, two more on a quiet ground, one that failed, and two closed groups with the sign of what is in them](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/shelf-beside.png) | ![A search on a shelf in the light theme: under each name the passage found with the word in it marked, a ring round the second](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/shelf-searched.png) |
| **Shelf, side by side** — small signs before the names; a closed group shows the one that wants the reader most. | **Shelf, searched** — ↑ and ↓ lead through what was found, and the field is written in all the while. |
| ![A light box over the window: dunes at one and a half times their size, which of the set it is, a key of the app's own beside the one that closes, and under it the caption and the zoom](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/light-box.png) | ![A set of four pictures with their captions, two side by side, in the light theme](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/pictures.png) |
| **Light box** — a picture large over the window: zoomed, moved and gone through by keys, wheel and hand. | **Pictures** — a set with its captions; a press opens the light box. |
| ![A file to read: fifteen lines of Rust with their numbers, four of them on a quiet ground](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/file.png) | ![A file searched in the light theme: every place marked, the one the reader is at on ink, and two keys that go on](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/file-searched.png) |
| **File** — its lines with their numbers, those an app asks for marked. | **File, searched** — the view goes to the place itself, down and across. |
| ![A picture to draw on: dunes with words and an arrow in red and a rectangle in yellow, the tools and colours under it, the steps, the zoom and Done over it](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/markup.png) | ![A diff of several files in the light theme: over each file's changes its folder in pale and its name in strong letters](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/diff-files.png) |
| **Drawing on a picture** — to show what is meant; the app paints the marks into the picture's own pixels. | **Diff, several files** — each under its name, which stays whole where its folder has no room. |
| ![Words in Markdown and between them a diagram on the ground of a block of code, in the light theme: four boxes with arrows, and at the side the keys that copy its code and show it](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/code-picture.png) | ![Two blocks of code: one with a quiet sign at its side while its picture is drawn, one with a line under it that says why there is none](https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/code-picture-under-way.png) |
| **Code as a picture** — a diagram the app drew from a block of code; a key shows the code, a click opens it. | **Pictures under way** — the code stands there until its picture comes, or with why there is none. |

The rail folds to its icons, by its arrow or with ⌘0, and where the window grows narrow:

<img alt="The catalog in the light theme over glass, the rail folded to its icons with their names beneath"
     src="https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/rail-folded-light.png">

It can stand at the top as well, here in Papier:

<img alt="The catalog in the light theme with the rail along the top" src="https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/rail-top-light.png">

Or the navigation is a dock: one pill at the window's top, in its middle, only as wide as what it holds — the app's
sign and name, its pages, a slot for its own parts, its keys at the end. Where the room grows short the pages' names
go first, then the last pages go into a menu behind a key for more. A dot of the accent marks a page where something
lives, a count what waits there:

<img alt="The catalog in the dark theme over glass with a dock at the top: the app's sign, the pages as signs, two
     keys at the end" src="https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/dock-dark.png">

An app needs no rail: then a slab's head holds its tools, its title and the window's three buttons, and a drag on it
moves the window:

<img alt="A window without a rail in the light theme: a head with tools at both ends and a title in the middle"
     src="https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/head-light.png">

A slab can fold out of the row by hand (`Slab::folds`): a small tab on its neighbour's edge folds it and opens it
again, gliding — a stop for the Tab key, named for a screen reader. A slab that joins the row glides in: here a card
of the board opened (`SortLane::on_open`) beside it:

<img alt="A window in the light theme: a slab with a list of boards, beside it a board whose edge holds the tab that
     folds the list, and at the right a slab with the details of a card" src="https://raw.githubusercontent.com/axiomata-labs/Schimmer/main/docs/images/slab-fold-light.png">

## The catalog

`crates/katalog` is an app that shows every part in its states. Each sample's code is shown beside it, and it is the
code that runs.

```sh
cargo run -p schimmer-katalog                       # Graphit
cargo run -p schimmer-katalog -- --light --glass    # Papier, with the desktop shining through
cargo run -p schimmer-katalog -- --rail top         # the rail along the top (or: bottom)
cargo run -p schimmer-katalog -- --rail dock        # a dock at the top instead of a rail
cargo run -p schimmer-katalog -- --fold             # the rail folded to its icons
cargo run -p schimmer-katalog -- --contrast --text-scale 1.25   # more contrast, larger words
```

The pictures in this README are the catalog's, taken without a window by `tools/pictures/take.sh`; CI takes them
again and fails where one differs (`take.sh --check`).

## Getting started

Schimmer is on [crates.io](https://crates.io/crates/schimmer). It pins gpui-kit exactly, so an app pins the same
version:

```toml
[dependencies]
schimmer = { version = "0.7", features = ["editor", "terminal"] }
gpui-kit = "=0.13.0"
```

The smallest app is a window with a rail and one slab. Shortened here; the whole file is
[`examples/hello.rs`](https://github.com/axiomata-labs/Schimmer/blob/main/crates/schimmer/examples/hello.rs):

```rust
fn main() {
    application().with_assets(Assets).run(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
        shell::bind_keys(cx);
        shell::dress(Appearance::System, Glass::default(), None, cx);
        let opening = Opening::main(900., 600.).title("Hello");
        // The window opens on the app's next turn; a task dropped before would take it back.
        window::open(&opening, cx, |_, cx| cx.new(|_| Hello { page: 0 })).detach_and_log_err(cx);
        cx.activate(true);
    });
}

impl Render for Hello {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rail = Rail::new()
            .pages([/* Page::new(icon, label, on_pick), … */])
            .chosen(self.page);
        let content = v_flex()
            .child(div().text_lg().child("Hello, Schimmer"))
            .child(Key::new("greet", "Greet").primary().on_click(|_, _, _| {}));
        Shell::new("hello").rail(rail).slab(Slab::new("only", content))
    }
}
```

```sh
cargo run -p schimmer --example hello
```

### Feature flags

| Feature | What it adds |
|---|---|
| `editor` | `parts::editor`: an editor's surface, with `SuggestionList` and `CodeCard` for a language server |
| `terminal` | `parts::terminal`: a terminal's screen |
| `shots` | `look::shoot`: draws a window into a PNG without a screen, for an app's sample mode and tests |

### Platforms

macOS, Linux and Windows; the gate runs on all three in CI. Rust 1.89 or newer, edition 2024. On
Linux, GPUI needs the usual development packages (`libxkbcommon-dev`, `libwayland-dev`, `libvulkan-dev`,
`libfontconfig-dev`, …). [`tools/linux/Dockerfile`](https://github.com/axiomata-labs/Schimmer/blob/main/tools/linux/Dockerfile) lists them all, and
[`tools/linux/README.md`](https://github.com/axiomata-labs/Schimmer/blob/main/tools/linux/README.md) shows how to run the gate in Docker.

## Further reading

- [`docs/plans/library.md`](https://github.com/axiomata-labs/Schimmer/blob/main/docs/plans/library.md) — what Schimmer is becoming, and in which order.
- [`docs/accessibility.md`](https://github.com/axiomata-labs/Schimmer/blob/main/docs/accessibility.md) — what a screen reader is told, the pass over the whole catalog,
  and what an app must still do.
- [`docs/pitfalls.md`](https://github.com/axiomata-labs/Schimmer/blob/main/docs/pitfalls.md) — what GPUI gives, how a page is looked at without a screen, and what cost
  time to find out.
- [`AGENTS.md`](https://github.com/axiomata-labs/Schimmer/blob/main/AGENTS.md) — the rules of this repository: no app's texts in the library, one recipe per surface,
  orange only for what lives or the one primary action, no magic values.

```sh
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

## License

The code is licensed under either of [Apache License, Version 2.0](https://github.com/axiomata-labs/Schimmer/blob/main/LICENSE-APACHE) or [MIT license](https://github.com/axiomata-labs/Schimmer/blob/main/LICENSE-MIT),
at your option. The bundled fonts, Inter and JetBrains Mono, are under the SIL Open Font License 1.1. An app that ships
Schimmer ships their `OFL.txt` too (`crates/schimmer/fonts/*/OFL.txt`).

With the feature `terminal` comes a third file, JetBrains Mono with the symbols of [Nerd Fonts](https://github.com/ryanoasis/nerd-fonts), under the same license.
The symbols come from 14 sets under licenses of their own, some of which ask that their authors be named: an app with
that feature ships the three texts beside the file too (`crates/schimmer/fonts/jetbrains-mono-nerd/*.txt`).
