# AGENTS.md

Guidance for coding agents working in this repository — Claude Code reads it through `CLAUDE.md`. Short and
pointer-heavy: it is loaded on every turn.

**Worktrees**: every worktree lives under `~/Worktrees/schimmer/<name>/`, never under `~/Documents` (iCloud syncs it
and chokes on `target/`). Remove the worktree with its folder once its branch is merged.

## What this is

**Schimmer** (since 2026-11-14; until then `hauch-ui` in Hauch and `gui/kit` in Lirvel): the look and the parts the
family's apps are made of, on GPUI through gpui-kit. Used by path (`../Schimmer/crates/schimmer`) by Hauch and
Lirvel, later by Glut's window and the Studio. Beside the library, `crates/katalog` is the catalog (Q23): an app that
shows every part in its states with its code — each sample's body is the code shown. The library is one crate:

- `crates/schimmer` — `theme` (Graphit and Papier, the appearance and the glass the owner picks), `lang` (which of an
  app's two catalogs of texts to show, set once with `lang::set`, and the library's own words in German and English —
  `lang::words()`, which a part takes wherever the app gives none: "Mehr", a calendar's months, "Strg"; for another
  language an app gives its own whole `Words`, `lang::set_words`), `formats` (how
  numbers, days and times are written: by the system's region apart from its language, with the owner's own settings on
  macOS — `shell/native.rs` — and Linux's `LC_TIME`/`LC_NUMERIC`; `formats::set` for an app's own), `audio` (a waveform,
  a level meter), `look` (a painted desktop behind the glass and the window drawn into a picture, feature `shots`),
  `shell` (since 2026-11-19: the window as slabs floating over the desktop — a rail at the left, top or bottom that
  folds, or a dock at the top (`DockBar`, `shell/dock.rs`, since 2026-12-10: one pill in the window's middle whose
  pages' names go where the room grows short) — or none, and a slab's head (`Slab::head`, `parts::Head`) holds the tools
  and the window's buttons —, slabs that yield as drawers or fold by hand behind a tab on their neighbour's edge
  (`Slab::folds`) and glide in as they join the row, floats over the window or over one slab (`Float::over_slab`), the
  system's blur masked to the slabs, a 16 px margin round them that resizes the window; `shell/layout.rs` shares the
  room, `shell/paint.rs` holds the palette and the surfaces, `shell/dress.rs` dresses gpui-kit's theme for what it still
  draws, `shell/native.rs` holds what only macOS does, `shell/frame.rs` the frame the shell draws on Linux — the
  window's keys and the margin told to the compositor, `shell/needs.rs` the system's settings for access: less motion,
  more contrast, solid slabs, the words' size), `grid` (twelve columns measured by a slab's own width, and `Columns`
  whose cards fill each column from the top), `parts` (the parts of the floating look, drawn by Schimmer itself — every
  part of Q13's version 1: keys, choices, tabs, fields, sliders, chips, figures, the table, overlays, the picture; since
  2026-11-21 the parts of a full GUI framework: hints, forms, more input, commands and tools, days and times, structure,
  room, colour, Markdown and code, a data grid for many rows, lanes and boards whose items are dragged into order, a
  sheet from the window's top, a plane to draw on that zooms and moves (`Plane`), a conversation's messages and the
  field they are written in (`ChatMessage`, `ChatInput` — which also speaks into work under way, shows what waits for
  its end (`ChatQueued`), lists what the app finds for a word behind a sign, `/` or `@` (`ChatSuggestion`), brings
  earlier messages back and takes files; `ChatHistory` for a long one, which draws only what is in sight and keeps the
  reader's place, `ChatPlace`), text to choose and copy over paragraphs and messages (`Selectable`; a conversation has
  it by itself), steps of work that unfold what came of them (`WorkSteps`), words looked for and marked in Markdown,
  code and messages (`Sought`, `into_sight` to go to one), what stands beside a page and leads through it (`Shelf`,
  `parts/shelf.rs`, "Spalte" in German: rows in groups or in rows, the one shown lying on it as a card —
  `Palette::lifted`, which `Tree` and `LongList` wear there too —, only those in sight drawn; lines the
  app describes under a name, `ShelfWords`, a small sign before it, `ShelfMark`; `Shelf::slab` makes its slab,
  which folds and is a drawer where there is no room), a media player's controls and a video's surface
  (`MediaPlayer`), a rating of stars, an activity feed, a stack of avatars, a card at work that glows (`Alive`), a
  finder whose rows the app finds (`Finder`, ⌘P) and a search's hits by file (`SearchHits`), content in a typeface and a
  size of its own (`Reading`, `parts/reading.rs`; what opens out of it is wrapped in `reading::interface`) and a picker
  of typefaces (`FontPicker`, from `font::families`), pictures that open in a light box an app may also open itself
  (`LightBox`, `parts/light_box.rs`: zoomed, moved and gone through by keys, wheel, trackpad and hand, with keys of the
  app's own), code in a sentence that is a link where the app knows where it leads (`Markdown::on_code`), a block of
  code shown as the picture an app has for it (`Markdown::code_pictures`, `CodePicture`), a picture to
  crop (`ImageCrop`), one to draw on (`ImageMarkup`, `parts/markup/`: in the light box's room; what is drawn is a value,
  `Markup`, which an app paints into the picture's pixels without a window, `Markup::draw_on`), scatter charts and
  heatmaps, a file's changes (`DiffView`, those of several under each file's name, `DiffRow::File`; long lines scrolled
  across or broken, moved by the app with a `DiffPlace`; its lines of code in `parts/lines.rs`, which the editor
  shares; an app's own schemes of code over them, `shell::code_theme`), a file to read on the same ground (`FileView`,
  `parts/file.rs`: numbered lines, marked ones, one gone to with a `FilePlace`, what is looked for), a graph of what
  comes after what (`GraphView`, laid out in columns on a `Plane`), a studio's panes as a tree — splits across and down,
  groups of tabs, a tab dragged to a group's edge splits it (`Panes`, `parts/panes.rs`), a terminal's screen
  (`parts::terminal`, feature `terminal`: the cells an app's parser made, drawn and listened to — no parser, no process
  in Schimmer; a link or a path in its text ⌘-clicked told, `TermInput::OpenPath`), an editor's surface (`parts::editor`, feature
  `editor`: the rows an app's core laid out, drawn, and its keys, text, mouse and size told — the core, not Schimmer,
  changes the text; for a language server `SuggestionList` and `CodeCard`, laid over it, which leave it the keys and
  the focus — a card beside a list with `SuggestionList::beside`, placed where the window has room) — and
  `parts::page`), `font` (Inter in four fixed weights, the library's typeface; an app may `choose` its own. Inter is
  SIL OFL 1.1: an app ships `fonts/inter/OFL.txt`; code is set in JetBrains Mono, `fonts/jetbrains-mono/OFL.txt`,
  `choose_mono` for another; a terminal's symbols come from a Nerd Font, feature `terminal`, whose app ships
  `fonts/jetbrains-mono-nerd/*.txt`), `undo` (the app's one history of steps back and forward: ⌘Z and ⇧⌘Z, bound in
  the shell's context so a focused field's own history comes first; an app calls `undo::init` once), `window` (an
  app's windows in the floating look — `window::open`, and `open_once` for its settings, which comes to the front when
  asked again; a window's `Place`, told to the app by `keep_place` once it stands still and given back with
  `Opening::at`), `files` (the system's dialogs to open files, choose a folder and save as; the answer comes back
  later, on the main thread), `menus` (the app's menus described once: the keys bound in the shell's context, the
  system's menu bar on macOS, a `MenuBar` drawn in the window elsewhere, and the keys a hint shows read back with
  `menus::keys_of`), `motion` (one measure of motion for every part and an app's own: how long a thing comes and goes,
  how far it rises, the springs it turns by, `Turning` for what stays drawn while it goes, `comes` to fade a thing in
  — at once under less motion).

**Becoming a library** ([`docs/plans/library.md`](docs/plans/library.md), owner 2026-11-19): one look of floating slabs
for every app, every visible part drawn by Schimmer itself (`parts`); the old whole-window `glass` is gone (2026-11-21).
Since 2026-11-21 Schimmer is the base of every GUI app of the family, and the parts a full GUI framework needs are built
now, not only when an app asks for them. The spike that showed what the platform allows:
[`docs/slabs-spike.md`](docs/slabs-spike.md).

[`docs/pitfalls.md`](docs/pitfalls.md) says what GPUI gives, how a page is looked at without a screen, and what cost
time to find out. Measurements and pitfalls go to `docs/`.

## Rules

- **Schimmer knows no app**: no text, page or setting of Hauch, Lirvel, Glut or Axiomata, and no crate of theirs. A
  part takes plain values and closures; an app keeps its own texts.
- **Public** (since 2026-12-02; the gate runs on macOS, Linux and Windows in `.github/workflows/ci.yml`): licences
  MIT OR Apache-2.0 (the crate says `AND OFL-1.1` for the typefaces it carries), no dependency on a private
  repository; `deny.toml` keeps git sources and GPL out (`cargo deny check sources licenses`). On crates.io as
  `schimmer` since 0.1.0 (2026-12-13, `docs/plans/library.md` Q1): a new version is published only on the owner's word.
- **gpui-kit is pinned here, exactly** (`=x.y.z`): the apps pin the same version. One version step every week or two;
  after one, build and test every app that wears Schimmer before it is merged.
- **A change here shows in every app at its next build** (path dependencies): when a public item changes, run the
  apps' gates too, and say in the commit what they must change.
- **A new word in `lang::Words` is a larger version step** (0.5, not 0.4.8; owner 2026-12-23): an app that
  lists words of its own does not build until it has it.
- **Orange only where something lives or for the one primary action.** A selection is neutral glass, never orange.
- **One recipe per surface** (`shell/paint.rs`): no part mixes its own fills, edges or shadows.
- **Every part is whole**: it takes focus, answers Enter and Space, has a name a screen reader can say, is there at
  once under reduced motion (`cx.reduce_motion()`), and **keeps its click** — it calls `cx.stop_propagation()`, so
  nothing under it is clicked too.
- **Cross-platform** (macOS, Windows, Linux): what exists on one system only — the window's three buttons in the
  navigation's head — is an extra an app asks for, never what a part depends on.
- **No magic values**: sizes, radii and durations are named constants with their unit; how long a part comes and
  goes, and its springs, come from `motion`.
- **Every length grows with the words**: a part's sizes are `grown(n)` — `n` px at the words' own size, a rem length —
  so it holds its words at any text scale. `px` only for what belongs to the window (its margins, a popover's
  distance from its edge) or to a drawing (a stroke, a measured point); `grown_px` where a grown length is counted —
  while drawing, never in a handler: a handler does not know the size of a `Reading` round the part.

## Commands

```sh
cargo build --workspace
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
cargo deny check sources licenses
cargo run -p schimmer --example gallery -- [--light] [--glass] [--rail left|top|bottom] [--slabs N] [--red]
cargo run -p schimmer --example gallery --features shots -- --shot FILE.png [--window WxH]   # without a screen
cargo run -p schimmer-katalog -- [--light] [--glass] [--rail left|top|bottom|dock] [--fold] [--page N]   # the catalog
cargo run -p schimmer-katalog --features shots -- [--entry TITLE [--state LABEL]] --shot FILE.png [--window WxH]
                                                        # … and `--scale 2` for a screen of double density
tools/pictures/take.sh                                  # the README's pictures, again, into docs/images
tools/pictures/take.sh --check                          # compared with docs/images, as CI does
```

On Linux — the gate, and a look at an app under Wayland, from a Mac too — through Docker: `tools/linux/README.md`.

Pictures of a part are taken in an app that wears it: `lirvel look --page … --desk --shot FILE.png` and
`hauch look --page … --desk --shot FILE.png` (each built with `--features shots`) draw a page with samples into a
picture, without a screen (`look::shoot`).

## Folders, worktrees and probes

The owner's rules for every agent in the family's repositories (2026-12-19; the same stands in Claude Code's global
`~/.claude/CLAUDE.md`, the plan behind it is Axiomata-Foundation `docs/plans/projects.md`):

- **One folder per repository**, `~/Development/<Repo>`: work and build there, and run a session in the repository
  it works on — tools file sessions and memory by folder. Never keep a lasting clone or copy of a repository.
- **Sibling repositories** named by relative path (`../other`) are the real neighbours in `~/Development`, at their
  current state. A change that would break a neighbour's build is agreed with that repository's session first.
- **A worktree** only for work that must run beside another session's on the same repository: under
  `~/Worktrees/<project>/<name>/`, removed with its folder once its branch is merged. The worktrees an app makes for
  its card agents are the app's own and stay.
- **Probes and tests** only in the session's scratch or temp folder, with a throwaway home for every app they start
  (`GLUT_HOME`, `LOHE_HOME`, `AXIOMATA_HOME`, else `HOME`): never the owner's real `~/.glut`, `~/.lohe`,
  `~/.axiomata` …, never a test folder under `~` or `~/Worktrees`. A probe in a real home leaves projects and sessions
  in the owner's apps (289 of Glut's 341 sessions were such leftovers).
- **Each session cleans up after itself**: what it made and no longer needs, it removes; what is not its own, it asks
  about.
