//! What shows: chips, badges, figures, rows, headings, notices, placeholders, a table and a data grid.

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use schimmer::parts::{
    ActivityEntry, ActivityFeed, Alive, Avatar, AvatarStack, Badge, BadgeTone, Card, Chip, Column,
    DataGrid, Divider, EmptyState, Facts, Figure, GridColumn, Kbd, Key, Notice, NoticeTone, Order,
    Progress, Row, SectionHeading, Skeleton, Spinner, Table, Trend, grown, words,
};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Display",
        icon: IconName::Eye,
        lead: "What shows what is: figures, rows, notices.",
        source: include_str!("shows.rs"),
        entries: vec![
            Entry {
                title: "Chip and badge",
                about: "A filter to switch on and off, a badge for a number or a state.",
                states: vec![
                    state!("Filter", chips),
                    state!("With ×", chip_removable),
                    state!("Badges", badges),
                    state!("Hues", hues),
                ],
            },
            Entry {
                title: "Figure",
                about: "A number with its name and how it moves.",
                states: vec![state!("With trend", figure), state!("Plain", figure_plain)],
            },
            Entry {
                title: "Row",
                about: "A row of a list: title, detail, something before and behind.",
                states: vec![state!("Row", row), state!("Chosen", row_chosen)],
            },
            Entry {
                title: "Progress",
                about: "How far a piece of work is, or that it is running.",
                states: vec![
                    state!("Measured", progress),
                    state!("Unmeasured", progress_running),
                    state!("Spinner", spinner),
                ],
            },
            Entry {
                title: "Alive",
                about: "A card where something lives — a task that runs — glows in the accent and breathes slowly; \
                        still, under less motion.",
                states: vec![state!("At work", alive), state!("At rest", alive_resting)],
            },
            Entry {
                title: "Notice",
                about: "A bar with one sentence, in four tones, with an action and × if wanted.",
                states: vec![
                    state!("Info", notice_info),
                    state!("Success", notice_success),
                    state!("Warning", notice_warning),
                    state!("Error", notice_danger),
                ],
            },
            Entry {
                title: "Empty state",
                about: "Where something loads, its shape is already there.",
                states: vec![state!("Lines", skeleton)],
            },
            Entry {
                title: "Heading, divider, avatar",
                about: "The head of a section, a fine line, a picture or initials.",
                states: vec![
                    state!("Heading", heading),
                    state!("Avatar", avatars),
                    state!("Stack", avatar_stack),
                    state!("Empty", empty),
                ],
            },
            Entry {
                title: "Activity",
                about: "What happened, one under the other along a line: a dot or a sign, when, and what \
                        more there is to say.",
                states: vec![state!("History", activity)],
            },
            Entry {
                title: "Facts and keys",
                about: "Term and value one under the other; key shortcuts as the system writes them.",
                states: vec![state!("Facts", facts), state!("Keys", keys_shown)],
            },
            Entry {
                title: "Table",
                about: "Columns, sortable; a row chosen as in a list.",
                states: vec![state!("Table", table)],
            },
            Entry {
                title: "Data grid",
                about: "A hundred thousand rows, only the visible ones built. Drag, rearrange and sort columns; \
                        choose rows with ⌘ and ⇧; change a name with Enter or a double click.",
                states: vec![state!("100,000 rows", grid)],
            },
        ],
    }
}

fn chips(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .gap(grown(8.))
        .child(
            Chip::new("chip-de", "German")
                .chosen(true)
                .on_click(|_, _, _| {}),
        )
        .child(Chip::new("chip-en", "English").on_click(|_, _, _| {}))
        .into_any_element()
}

fn chip_removable(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Chip::new("chip-jazz", "Jazz")
        .on_remove("Remove: Jazz", |_, _| {})
        .into_any_element()
}

fn badges(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .gap(grown(8.))
        .child(Badge::new("12"))
        .child(Badge::new("Live").tone(BadgeTone::Live))
        .child(Badge::new("Error").tone(BadgeTone::Grave))
        .into_any_element()
}

fn hues(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    // A label's hue from its name, the same each time: an app may take it from wherever it likes.
    let hue = |name: &str| super::space::hue_of(name);
    v_flex()
        .gap(grown(12.))
        .child(
            h_flex()
                .gap(grown(8.))
                .children(
                    ["kanban", "motion", "studio", "review", "git", "docs"]
                        .map(|label| Badge::new(label).hue(hue(label))),
                )
                .child(Badge::new("due tomorrow").tone(BadgeTone::Warn)),
        )
        .child(
            h_flex()
                .gap(grown(8.))
                .child(
                    Chip::new("hue-kanban", "kanban")
                        .hue(hue("kanban"))
                        .on_click(|_, _, _| {}),
                )
                .child(
                    Chip::new("hue-review", "review")
                        .hue(hue("review"))
                        .on_click(|_, _, _| {}),
                )
                .child(
                    Chip::new("hue-chosen", "studio")
                        .hue(hue("studio"))
                        .chosen(true)
                        .on_click(|_, _, _| {}),
                ),
        )
        .into_any_element()
}

fn figure(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Figure::new("Visibility", "48 %")
        .icon(IconName::Eye)
        .trend(Trend::Up, "+6 since last week")
        .into_any_element()
}

fn figure_plain(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Figure::new("Sources", "37")
        .note("12 of them new")
        .into_any_element()
}

fn row(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Row::new("row", "Aurora")
        .detail("German · 3 sentences")
        .leading(Avatar::new("Aurora"))
        .trailing(Badge::new("new"))
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn row_chosen(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Row::new("row-chosen", "Ben")
        .detail("English · 7 sentences")
        .chosen(true)
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn progress(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(260.))
        .child(Progress::new("progress", "Loading voice").done(64.))
        .into_any_element()
}

fn progress_running(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(260.))
        .child(Progress::new("progress-running", "Searching"))
        .into_any_element()
}

fn alive(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let job = Card::new().title("Export").child("Writing 1,204 rows …");
    div()
        .w(grown(260.))
        .child(Alive::new("export", job).on(true))
        .into_any_element()
}

fn alive_resting(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let job = Card::new().title("Export").child("Done at 14:02.");
    div()
        .w(grown(260.))
        .child(Alive::new("export", job).on(false))
        .into_any_element()
}

fn spinner(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Spinner::new("spinner", "Loading").into_any_element()
}

fn notice_info(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Notice::new(
        "notice-info",
        NoticeTone::Info,
        "Three voices are waiting for their sentences.",
    )
    .action("View", |_, _, _| {})
    .closable("Close notice", |_, _, _| {})
    .into_any_element()
}

fn notice_success(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Notice::new("notice-success", NoticeTone::Success, "Saved.").into_any_element()
}

fn notice_warning(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Notice::new(
        "notice-warning",
        NoticeTone::Warning,
        "Storage is almost full.",
    )
    .text("2 GB still free.")
    .into_any_element()
}

fn notice_danger(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Notice::new("notice-danger", NoticeTone::Danger, "The recording failed.").into_any_element()
}

fn skeleton(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .w(grown(320.))
        .gap(grown(12.))
        .child(Skeleton::circle("skeleton-face", 40.))
        .child(div().flex_1().child(Skeleton::lines("skeleton-lines", 3)))
        .into_any_element()
}

fn heading(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    v_flex()
        .w(grown(320.))
        .gap(grown(8.))
        .child(SectionHeading::new("heading", "Voices").note("12"))
        .child(Divider::new())
        .into_any_element()
}

fn avatars(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .gap(grown(8.))
        .child(Avatar::new("Ada Lovelace"))
        .child(Avatar::new("Ben Kessler").side(40.))
        .into_any_element()
}

fn avatar_stack(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let names = [
        "Ada Lovelace",
        "Ben Kessler",
        "Clara White",
        "David Ohm",
        "Eva Lind",
        "Frank Moll",
        "Gina Roth",
    ];
    v_flex()
        .gap(grown(12.))
        .child(AvatarStack::new(
            "team",
            "Ada, Ben, Clara, David and 3 more",
            names.map(Avatar::new),
        ))
        .child(
            AvatarStack::new(
                "pair",
                "Ada and Ben",
                names[..2].iter().map(|name| Avatar::new(*name)),
            )
            .side(24.),
        )
        .into_any_element()
}

fn activity(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let entries = [
        ActivityEntry::new("Ada cut the recording")
            .time("5 minutes ago")
            .icon(IconName::Check),
        ActivityEntry::new("Ben changed a sentence")
            .time("2 hours ago")
            .detail("“The voice sounds calmer now.”"),
        ActivityEntry::new("Clara created the project").time("yesterday"),
    ];
    div()
        .w(grown(420.))
        .child(ActivityFeed::new("activity", "History", entries))
        .into_any_element()
}

fn empty(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    EmptyState::new(IconName::Inbox, "No voices yet.")
        .lead("A voice is made from a few sentences.")
        .key(Key::new("empty-key", "Create voice").on_click(|_, _, _| {}))
        .into_any_element()
}

fn facts(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Facts::new("facts")
        .fact("Language", "German")
        .fact("Sentences", "37")
        .fact("Last", "yesterday")
        .into_any_element()
}

fn keys_shown(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .gap(grown(8.))
        .child(Kbd::new("cmd-k"))
        .child(Kbd::new("cmd-shift-s"))
        .child(Kbd::new("escape"))
        .into_any_element()
}

fn table(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, row| store.row = Some(row));
    let mut table = Table::new(
        "voices",
        "Voices",
        [
            Column::new("Name").shares(2.),
            Column::new("Language").shares(1.),
            Column::new("Length").fixed(80.).end(),
        ],
    )
    .chosen(ctx.store.row)
    .on_pick(move |row, _, cx| set(row, cx));
    for (name, language, length) in [
        ("Aurora", "German", "12 s"),
        ("Ben", "English", "8 s"),
        ("Clara", "German", "21 s"),
    ] {
        // Words a screen reader reads, not only sees.
        table = table.row([
            words("name", name),
            words("language", language),
            words("length", length),
        ]);
    }
    div().w(grown(420.)).child(table).into_any_element()
}

fn grid(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let sort = ctx.set(|store, (key, order)| sort_voices(store, key, order));
    let select = ctx.set(|store, rows| store.voices_chosen = Rc::new(rows));
    let rename = ctx.set(|store, (voice, name)| {
        store.voice_names.insert(voice, name);
    });
    let keep_layout = ctx.set(|store, layout| store.voices_layout = Some(layout));
    // The rows stand in the order sorted; each row's voice is found by its place.
    let (voices, names) = (Rc::clone(&ctx.store.voices), ctx.store.voice_names.clone());
    let voice_at = Rc::clone(&voices);
    let mut grid = DataGrid::new(
        "voices-grid",
        "Voices",
        [
            GridColumn::new("name", "Name")
                .width(200.)
                .sortable()
                .editable(),
            GridColumn::new("language", "Language")
                .width(140.)
                .sortable(),
            GridColumn::new("length", "Length")
                .width(100.)
                .end()
                .sortable(),
            GridColumn::new("takes", "Takes").width(120.).end(),
            GridColumn::new("place", "Place").width(220.),
        ],
        voices.len(),
        move |row, key| voice_cell(voices[row], key, &names),
    )
    .frozen(1)
    .height(320.)
    .order_names("ascending", "descending")
    .selected(&ctx.store.voices_chosen)
    .on_sort(move |key, order, _, cx| sort((key.clone(), order), cx))
    .on_select(move |rows, _, cx| select(rows, cx))
    .on_edit(move |row, _, name, _, cx| rename((voice_at[row], name), cx))
    .on_layout(move |layout, _, cx| keep_layout(layout, cx));
    if let Some((key, order)) = &ctx.store.voices_sorted {
        grid = grid.sorted(key.clone(), *order);
    }
    if let Some(layout) = &ctx.store.voices_layout {
        grid = grid.layout(layout.clone());
    }
    div().w(grown(560.)).child(grid).into_any_element()
}

/// How many voices the data grid holds.
pub const VOICES: u32 = 100_000;
/// The languages and places the grid's voices are made up from.
const LANGUAGES: [&str; 4] = ["German", "English", "French", "Spanish"];
const PLACES: [&str; 5] = ["Hamburg", "Berlin", "Vienna", "Zurich", "Cologne"];
/// What the made-up figures are spread by: primes, so neighbouring voices differ.
const LENGTH_SPREAD: u32 = 7919;
const LENGTH_MOST: u32 = 600;
const TAKES_SPREAD: u32 = 31;
const TAKES_MOST: u32 = 97;

/// The made-up voice `voice`'s words in the column `key`.
fn voice_cell(voice: u32, key: &SharedString, names: &HashMap<u32, SharedString>) -> SharedString {
    match key.as_ref() {
        "name" => voice_name(voice, names),
        "language" => LANGUAGES[voice as usize % LANGUAGES.len()].into(),
        "length" => format!("{} s", voice_length(voice)).into(),
        "takes" => (voice * TAKES_SPREAD % TAKES_MOST).to_string().into(),
        _ => PLACES[voice as usize % PLACES.len()].into(),
    }
}

/// The voice's name: as written in the grid, or as made up.
fn voice_name(voice: u32, names: &HashMap<u32, SharedString>) -> SharedString {
    names
        .get(&voice)
        .cloned()
        .unwrap_or_else(|| format!("Voice {voice:06}").into())
}

fn voice_length(voice: u32) -> u32 {
    voice.wrapping_mul(LENGTH_SPREAD) % LENGTH_MOST
}

/// Sorts the grid's voices by the column `key`, as `order` asks.
fn sort_voices(store: &mut super::Store, key: SharedString, order: Order) {
    let mut voices: Vec<u32> = store.voices.to_vec();
    match key.as_ref() {
        "language" => {
            voices.sort_by_key(|voice| (LANGUAGES[*voice as usize % LANGUAGES.len()], *voice))
        }
        "length" => voices.sort_by_key(|voice| (voice_length(*voice), *voice)),
        _ => {
            let names = &store.voice_names;
            voices.sort_by_cached_key(|voice| (voice_name(*voice, names), *voice));
        }
    }
    if order == Order::Falling {
        voices.reverse();
    }
    store.voices = Rc::new(voices);
    store.voices_sorted = Some((key, order));
    // The rows chosen were places among the rows: sorted anew, they would choose others.
    store.voices_chosen = Rc::default();
}
