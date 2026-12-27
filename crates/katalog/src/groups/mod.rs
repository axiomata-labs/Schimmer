//! The catalog's pages: one per group of parts, each part an entry with its states, each state a sample — a function
//! here that draws it, and whose body is the code shown beside it ([`crate::sample::code_of`]).

pub mod commands;
pub mod content;
pub mod controls;
mod editing;
pub mod forms;
pub mod layers;
mod screens;
pub mod shows;
pub mod space;
pub mod time;
pub mod tools;
pub mod tree;
pub mod ways;
pub mod windows;

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::base::slider::SliderState;
use gpui_kit::base::{OtpState, TimeFieldState};
use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::*;
use schimmer::parts::{
    ChatAsk, ChatInput, ChatPlace, ColumnLayout, DiffLayout, DiffPlace, FilePlace, Markup,
    NaiveDate, Order, SortMove,
};

use crate::Catalog;

/// What draws a sample: the catalog's state, read and changed through `ctx`.
pub type Show = fn(&Ctx, &mut Window, &mut App) -> AnyElement;

/// A state of a part, and the sample that shows it.
pub struct State {
    pub label: &'static str,
    /// The name of the function that draws it, in the group's source: its code is shown.
    pub name: &'static str,
    pub show: Show,
}

/// A part: what it is called, what it is for, and its states.
pub struct Entry {
    pub title: &'static str,
    pub about: &'static str,
    pub states: Vec<State>,
}

/// A page of the catalog: a group of parts.
pub struct Group {
    pub title: &'static str,
    pub icon: IconName,
    pub lead: &'static str,
    /// The source of the group's samples, from which their code is read.
    pub source: &'static str,
    pub entries: Vec<Entry>,
}

/// A state, from the function `$name` that draws it.
#[macro_export]
macro_rules! state {
    ($label:expr, $name:ident) => {
        $crate::groups::State {
            label: $label,
            name: stringify!($name),
            show: $name,
        }
    };
}

/// Every page, in the rail's order.
pub fn all() -> Vec<Group> {
    vec![
        controls::group(),
        shows::group(),
        forms::group(),
        layers::group(),
        commands::group(),
        time::group(),
        ways::group(),
        space::group(),
        content::group(),
        tools::group(),
        windows::group(),
    ]
}

/// What the samples change as they are used: each part is controlled, so the catalog keeps what it was asked for.
pub struct Store {
    pub switch: bool,
    pub check: bool,
    pub radio: usize,
    pub choice: usize,
    pub tab: usize,
    pub picked: Option<usize>,
    /// The typefaces the font pickers chose, and the one the reading sample is set in.
    pub font: Option<SharedString>,
    pub font_code: Option<SharedString>,
    pub reading_font: Option<SharedString>,
    /// Which of its sizes the reading sample has.
    pub reading_size: usize,
    /// The stars the rating sample was given.
    pub stars: u8,
    pub marks: Vec<bool>,
    /// Which of the toolbar's styles are on: bold, italic, underlined.
    pub styles: Vec<bool>,
    /// The palette's chosen tool.
    pub pen: usize,
    pub day: Option<NaiveDate>,
    /// When the task of the date field that may be emptied is due.
    pub due: Option<NaiveDate>,
    pub span: (Option<NaiveDate>, Option<NaiveDate>),
    pub page: usize,
    pub step: usize,
    pub folder: Option<Vec<usize>>,
    pub row: Option<usize>,
    pub list_row: Option<usize>,
    /// The rows shown on the shelf samples, and which of the rows that hold others are closed.
    pub shelf_part: SharedString,
    pub shelf_talk: SharedString,
    pub shelf_row: SharedString,
    pub shelf_closed: HashSet<SharedString>,
    /// What is searched for on the shelf, and the row the search's ring was last put on.
    pub shelf_sought: Entity<InputState>,
    pub shelf_led: Option<SharedString>,
    /// What a key or the menu of a row on the shelf did last.
    pub shelf_said: SharedString,
    /// The row dragged off the shelf last.
    pub shelf_dropped: Option<SharedString>,
    pub colour: Hsla,
    /// The things chosen on the plane, by their place among `PLANE_THINGS`.
    pub plane_chosen: Vec<usize>,
    /// The frames over the pictures to crop, freely and square, in shares of the picture.
    pub crop: Bounds<f32>,
    pub crop_square: Bounds<f32>,
    /// The diff samples' current row, layout, whether the folded gap was opened, and what a change's key did.
    pub diff_row: Option<usize>,
    pub diff_layout: DiffLayout,
    pub diff_unfolded: bool,
    pub diff_said: SharedString,
    /// Where the reader stands in the diff the app moves.
    pub diff_place: DiffPlace,
    pub diffs: tools::Diffs,
    /// Which place of what is looked for the reader is at in the searched file, and where they stand in the large one.
    pub file_hit: usize,
    pub file_place: FilePlace,
    /// The graph sample's chosen node, what opening one said, and the plans it shows.
    pub graph_chosen: Option<u64>,
    pub graph_said: SharedString,
    pub plan: tools::Plan,
    pub large_plan: tools::Plan,
    pub slide: usize,
    pub popover: bool,
    pub disclosure: bool,
    pub section: Option<usize>,
    pub dialog: bool,
    /// Whether the dialog that asks for a name is open.
    pub naming: bool,
    pub palette: bool,
    /// Whether the finder is open, and the words it last asked for.
    pub finding: bool,
    pub found_for: String,
    pub volume: Entity<SliderState>,
    /// The span of the slider with two thumbs.
    pub price: Entity<SliderState>,
    pub name: Entity<InputState>,
    pub search: Entity<InputState>,
    pub mail: Entity<InputState>,
    pub form_name: Entity<InputState>,
    /// The name a new project gets in the sheet sample.
    pub project: Entity<InputState>,
    pub form_mail: Entity<InputState>,
    pub command: Entity<InputState>,
    pub finder: Entity<InputState>,
    pub city: Entity<InputState>,
    /// A weight in kilograms, as the region writes it.
    pub weight: Entity<InputState>,
    pub tag: Entity<InputState>,
    pub password: Entity<InputState>,
    pub code: Entity<OtpState>,
    pub time: Entity<TimeFieldState>,
    pub tags: Vec<SharedString>,
    pub shortcut: Option<SharedString>,
    /// The panes sample's tree, the group with the focus, and how many groups a split has made.
    pub panes: tree::Pane,
    pub panes_focus: String,
    pub panes_made: usize,
    /// The data grid's rows: each a voice's number, in the order shown; how they are sorted, which are chosen, the
    /// names written in, and the columns as the owner left them.
    pub voices: Rc<Vec<u32>>,
    pub voices_sorted: Option<(SharedString, Order)>,
    pub voices_chosen: Rc<BTreeSet<usize>>,
    pub voice_names: HashMap<u32, SharedString>,
    pub voices_layout: Option<Vec<ColumnLayout>>,
    /// The lanes of the samples that are dragged into order: each its key and its items' names.
    pub lanes: Vec<(&'static str, Vec<&'static str>)>,
    pub board: Vec<(&'static str, Vec<&'static str>)>,
    /// The tasks of the wide board, by lane.
    pub tasks: Vec<(&'static str, Vec<&'static str>)>,
    /// The tree's files and folders.
    pub files: Vec<Node>,
    /// The figure the undo sample changes and takes back.
    pub count: i32,
    /// Whether the sheet sample stands open, and what the file dialogs answered last.
    pub sheet: bool,
    /// Whether the sheet holding a terminal stands open.
    pub terminal_sheet: bool,
    /// The picture the light box sample shows, while it is open.
    pub light_box: Option<usize>,
    /// What is drawn on the picture, whether the room to draw in stands open, and whether it asks before it is lost.
    pub markup: Markup,
    pub markup_open: bool,
    pub markup_asks: bool,
    /// Whether the diagram of the Markdown sample stands open, large.
    pub diagram_open: bool,
    /// The code of the Markdown sample that was followed last.
    pub followed: Option<String>,
    pub chosen_paths: Vec<SharedString>,
    /// The conversation sample: what was said, the field, the files waiting in it, whether an answer is being
    /// written — `chat_turn` counts the answers begun, so a stopped one stops coming —, and what a screen reader says.
    pub chat: Vec<Said>,
    pub chat_input: Entity<TextareaState>,
    pub chat_files: Vec<SharedString>,
    pub chat_busy: bool,
    pub chat_turn: usize,
    pub chat_said: SharedString,
    /// The messages that wait until the answer is whole, each under a number of its own, and how many ever waited.
    pub chat_queue: Vec<(usize, SharedString)>,
    pub chat_queued: usize,
    /// Which of the messages sent the field shows again, counted from the last, and what was written before.
    pub chat_recalled: usize,
    pub chat_draft: SharedString,
    /// The long conversation: the number of the first message loaded, and where the reader stands in it.
    pub long_first: usize,
    pub long_place: ChatPlace,
    /// The conversation with steps: which of them stand unfolded.
    pub steps_open: BTreeSet<usize>,
    /// The search in a conversation: its field, which place it is at, whether that is to be brought into sight, and
    /// the area it stands in.
    pub sought: Entity<InputState>,
    pub sought_at: usize,
    pub sought_goes: Rc<Cell<bool>>,
    pub sought_in: ScrollHandle,
    /// The field of the sample at work, what waits there, and what was last handed to the work.
    pub work_input: Entity<TextareaState>,
    pub work_queue: Vec<(usize, SharedString)>,
    pub work_heard: SharedString,
    /// The field that suggests commands and files, and what is asked for in it.
    pub ask_input: Entity<TextareaState>,
    pub ask: Option<ChatAsk>,
    /// The media player samples: a recording and a video, each played by a clock of the catalog's, and the
    /// recording's waveform.
    pub audio: Media,
    pub video: Media,
    pub peaks: Rc<[f32]>,
}

/// A media player sample as its app keeps it: whether it plays, where it stands and how long it is, seconds, how
/// loud, whether muted, how fast — and how often playing began, so the clock of a run since paused stops.
pub struct Media {
    pub playing: bool,
    pub at: f32,
    pub length: f32,
    pub volume: f32,
    pub muted: bool,
    pub speed: f32,
    pub run: usize,
}

impl Media {
    /// Paused at the start of something `length` seconds long, at most of full volume and at normal speed.
    fn new(length: f32) -> Self {
        Self {
            playing: false,
            at: 0.,
            length,
            volume: MEDIA_VOLUME,
            muted: false,
            speed: 1.,
            run: 0,
        }
    }
}

/// Which of the store's media player samples is meant.
pub type MediaOf = fn(&mut Store) -> &mut Media;

/// How long the recording and the video of the samples are, seconds, and how loud they start.
const AUDIO_LENGTH: f32 = 200.;
const VIDEO_LENGTH: f32 = 95.;
const MEDIA_VOLUME: f32 = 0.8;
/// How often a playing sample's clock moves it on.
const MEDIA_TICK: Duration = Duration::from_millis(50);
/// The recording's waveform: how many columns, from how many samples of a made-up voice; how long its syllables are
/// and how many make a phrase, in samples; how fast its tone swings, radians a sample.
const WAVE_COLUMNS: usize = 160;
const WAVE_SAMPLES: usize = 16_000;
const SYLLABLE: f32 = 900.;
const PHRASE: f32 = 7.;
const TONE: f32 = 0.3;

/// A message of the conversation sample: whose it is, its words, its files.
pub struct Said {
    pub mine: bool,
    pub words: String,
    pub files: Vec<SharedString>,
}

/// The answer the conversation sample writes, in Markdown.
const ANSWER: &str = "Gladly. A part reads its colours from the **palette**:\n\n```rust\nlet palette = \
                      Palette::of(cx);\n```\n\nSo the roles hold on every slab, light and dark.";
/// The answer as a screen reader says it.
const ANSWER_SAID: &str = "Gladly. A part reads its colours from the palette, with Palette of cx. So the roles \
                           hold on every slab, light and dark.";
/// How long the sample waits between the pieces of its answer.
const ANSWER_STEP: Duration = Duration::from_millis(60);

/// A file or a folder of the tree sample.
pub struct Node {
    pub name: &'static str,
    pub folder: bool,
    pub children: Vec<Node>,
}

impl Node {
    fn folder(name: &'static str, children: Vec<Node>) -> Self {
        Self {
            name,
            folder: true,
            children,
        }
    }

    fn file(name: &'static str) -> Self {
        Self {
            name,
            folder: false,
            children: Vec::new(),
        }
    }
}

/// The undo sample's figure as it stands now: read when clicked, not when drawn, so quick clicks each count.
pub fn count(catalog: &WeakEntity<Catalog>, cx: &App) -> Option<i32> {
    catalog
        .upgrade()
        .map(|catalog| catalog.read(cx).store.count)
}

/// Sets the undo sample's figure, and draws the catalog again: what a step and its taking back both do.
pub fn set_count(catalog: &WeakEntity<Catalog>, count: i32, cx: &mut App) {
    catalog
        .update(cx, |catalog, cx| {
            catalog.store.count = count;
            cx.notify();
        })
        .ok();
}

/// The node at `path` among `nodes`, taken out.
pub fn take(nodes: &mut Vec<Node>, path: &[usize]) -> Node {
    match path {
        [index] => nodes.remove(*index),
        [index, rest @ ..] => take(&mut nodes[*index].children, rest),
        [] => unreachable!("a tree's way is never empty"),
    }
}

/// `node` put in at `path` among `nodes`.
pub fn put(nodes: &mut Vec<Node>, path: &[usize], node: Node) {
    match path {
        [index] => nodes.insert((*index).min(nodes.len()), node),
        [index, rest @ ..] => put(&mut nodes[*index].children, rest, node),
        [] => unreachable!("a tree's way is never empty"),
    }
}

impl Store {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            switch: true,
            check: true,
            radio: 1,
            choice: 1,
            tab: 0,
            picked: Some(0),
            font: None,
            font_code: Some(schimmer::font::JETBRAINS_MONO.into()),
            reading_font: None,
            reading_size: 2,
            marks: vec![true, false, false],
            styles: vec![true, false, false],
            pen: 1,
            day: NaiveDate::from_ymd_opt(2026, 11, 24),
            due: NaiveDate::from_ymd_opt(2026, 11, 26),
            span: (
                NaiveDate::from_ymd_opt(2026, 12, 3),
                NaiveDate::from_ymd_opt(2026, 12, 9),
            ),
            page: 4,
            step: 2,
            folder: Some(vec![0, 1]),
            row: Some(2),
            list_row: Some(3),
            shelf_part: "looks".into(),
            shelf_talk: "tests".into(),
            shelf_row: "2500".into(),
            shelf_closed: HashSet::from(["radio", "older", "week", "before"].map(Into::into)),
            shelf_sought: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("Search sessions")
                    .default_value("retry")
            }),
            shelf_led: Some("queue".into()),
            shelf_said: SharedString::default(),
            shelf_dropped: None,
            colour: hsla(0.56, 0.62, 0.5, 1.),
            plane_chosen: Vec::new(),
            crop: Bounds {
                origin: point(0.15, 0.2),
                size: size(0.6, 0.55),
            },
            crop_square: Bounds {
                origin: point(0.3, 0.1),
                size: size(0.4, 0.6),
            },
            diff_row: Some(6),
            diff_layout: DiffLayout::Unified,
            diff_unfolded: false,
            diff_said: "A change's key says here what it did.".into(),
            diff_place: DiffPlace::new(),
            file_hit: 0,
            file_place: FilePlace::new(),
            diffs: tools::Diffs::new(),
            graph_chosen: None,
            graph_said: "Enter or a double click opens a node.".into(),
            plan: tools::Plan::small(),
            large_plan: tools::Plan::large(),
            slide: 0,
            popover: false,
            disclosure: false,
            section: Some(0),
            dialog: false,
            naming: false,
            palette: false,
            finding: false,
            found_for: String::new(),
            stars: 4,
            price: cx.new(|_| {
                SliderState::new()
                    .min(0.)
                    .max(100.)
                    .step(5.)
                    .default_value((20., 65.))
            }),
            volume: cx.new(|_| {
                SliderState::new()
                    .min(0.)
                    .max(100.)
                    .step(1.)
                    .default_value(64.)
            }),
            name: cx.new(|cx| InputState::new(window, cx).default_value("Aurora")),
            search: cx.new(|cx| InputState::new(window, cx).placeholder("Search voices")),
            mail: cx.new(|cx| InputState::new(window, cx).default_value("ada@example")),
            form_name: cx.new(|cx| InputState::new(window, cx).default_value("Ada Lovelace")),
            project: cx.new(|cx| InputState::new(window, cx).default_value("The Snow Queen")),
            form_mail: cx.new(|cx| InputState::new(window, cx).default_value("ada@example")),
            command: cx.new(|cx| InputState::new(window, cx).placeholder("Search commands")),
            finder: cx.new(|cx| InputState::new(window, cx).placeholder("Search files by name")),
            weight: cx.new(|cx| {
                let weight = schimmer::formats::current().figure(1.5);
                InputState::new(window, cx).default_value(weight)
            }),
            city: cx.new(|cx| InputState::new(window, cx).placeholder("City")),
            tag: cx.new(|cx| InputState::new(window, cx).placeholder("Tag and Enter")),
            password: cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(true)
                    .default_value("secret123")
            }),
            code: cx.new(|cx| OtpState::new(6, window, cx).default_value("482")),
            time: cx.new(|cx| TimeFieldState::new(window, cx)),
            tags: vec!["Jazz".into(), "Soul".into()],
            shortcut: Some("cmd-shift-k".into()),
            panes: space::studio(),
            panes_focus: "code".into(),
            panes_made: 0,
            voices: Rc::new((0..crate::groups::shows::VOICES).collect()),
            voices_sorted: None,
            voices_chosen: Rc::default(),
            voice_names: HashMap::new(),
            voices_layout: None,
            lanes: vec![(
                "todo",
                vec!["Read script", "Choose voice", "Record", "Edit"],
            )],
            count: 3,
            sheet: false,
            terminal_sheet: false,
            light_box: None,
            markup: content::drawn_already(),
            markup_open: false,
            markup_asks: false,
            diagram_open: false,
            followed: None,
            chosen_paths: Vec::new(),
            chat: vec![
                Said {
                    mine: true,
                    words: "How does a part find its colours?".into(),
                    files: vec!["Sketch.png".into()],
                },
                Said {
                    mine: false,
                    words: ANSWER.into(),
                    files: Vec::new(),
                },
            ],
            long_first: content::LONG_LOADED,
            long_place: ChatPlace::new(),
            chat_input: cx.new(|cx| ChatInput::state("Write a message", window, cx)),
            chat_files: Vec::new(),
            chat_busy: false,
            chat_turn: 0,
            chat_said: SharedString::default(),
            chat_queue: Vec::new(),
            chat_queued: 0,
            chat_recalled: 0,
            chat_draft: SharedString::default(),
            steps_open: BTreeSet::from([1]),
            sought: cx.new(|cx| InputState::new(window, cx).default_value("palette")),
            sought_at: 0,
            sought_goes: Rc::new(Cell::new(true)),
            sought_in: ScrollHandle::new(),
            work_input: cx.new(|cx| {
                let mut input = ChatInput::state("Say something meanwhile", window, cx);
                input.set_value("Take the light theme too", window, cx);
                input
            }),
            work_queue: vec![
                (0, "Then run the tests".into()),
                (1, "And write down what changed, in a few words".into()),
            ],
            work_heard: "Nothing yet".into(),
            ask_input: cx.new(|cx| ChatInput::state("Type / or @", window, cx)),
            ask: None,
            audio: Media::new(AUDIO_LENGTH),
            video: Media::new(VIDEO_LENGTH),
            peaks: made_up_voice().into(),
            files: vec![
                Node::folder(
                    "Projects",
                    vec![Node::folder("Alpha", vec![]), Node::folder("Beta", vec![])],
                ),
                Node::folder("Archive", vec![Node::file("Old.md")]),
                Node::file("Readme.md"),
            ],
            tasks: space::tasks(),
            board: vec![
                ("To do", vec!["Read script", "Choose voice"]),
                ("Doing", vec!["Record"]),
                ("Done", vec!["Edit"]),
            ],
        }
    }
}

/// Brings an earlier message of the conversation sample back, or a `later` one, and after the last what was `written`
/// before; `None` where there is none.
pub fn recalled(
    catalog: &WeakEntity<Catalog>,
    later: bool,
    written: &str,
    cx: &mut App,
) -> Option<SharedString> {
    let recall = |catalog: &mut Catalog, _: &mut Context<Catalog>| {
        let store = &mut catalog.store;
        let to = if later {
            store.chat_recalled.checked_sub(1)?
        } else {
            store.chat_recalled + 1
        };
        if store.chat_recalled == 0 {
            store.chat_draft = SharedString::from(written.to_owned());
        }
        let words = match to {
            0 => store.chat_draft.clone(),
            back => {
                let mut mine = store.chat.iter().rev().filter(|said| said.mine);
                mine.nth(back - 1)?.words.clone().into()
            }
        };
        store.chat_recalled = to;
        Some(words)
    };
    catalog.update(cx, recall).ok().flatten()
}

/// Sends `words` with the files waiting in the field, and writes the sample's answer piece by piece, as a model's
/// answer comes, until it is whole or stopped.
pub fn chat(catalog: &WeakEntity<Catalog>, words: SharedString, cx: &mut App) {
    let Some(turn) = catalog
        .update(cx, |catalog, cx| {
            let store = &mut catalog.store;
            let files = std::mem::take(&mut store.chat_files);
            store.chat_recalled = 0;
            store.chat.push(Said {
                mine: true,
                words: words.to_string(),
                files,
            });
            store.chat.push(Said {
                mine: false,
                words: String::new(),
                files: Vec::new(),
            });
            store.chat_busy = true;
            store.chat_turn += 1;
            cx.notify();
            store.chat_turn
        })
        .ok()
    else {
        return;
    };
    let catalog = catalog.clone();
    cx.spawn(async move |cx| {
        for piece in ANSWER.split_inclusive(' ') {
            cx.background_executor().timer(ANSWER_STEP).await;
            let going = catalog.update(cx, |catalog, cx| {
                let store = &mut catalog.store;
                if store.chat_turn != turn || !store.chat_busy {
                    return false;
                }
                if let Some(said) = store.chat.last_mut() {
                    said.words.push_str(piece);
                }
                cx.notify();
                true
            });
            if !matches!(going, Ok(true)) {
                return;
            }
        }
        catalog
            .update(cx, |catalog, cx| {
                catalog.store.chat_busy = false;
                // Said in words, not in Markdown; numbered, as a reader hears only what changed.
                catalog.store.chat_said =
                    format!("Answer {turn} from Aurora: {ANSWER_SAID}").into();
                cx.notify();
                let queue = &mut catalog.store.chat_queue;
                if queue.is_empty() {
                    return;
                }
                let (_, next) = queue.remove(0);
                let catalog = cx.weak_entity();
                cx.defer(move |cx| chat(&catalog, next, cx));
            })
            .ok();
    })
    .detach();
}

/// The waveform of a made-up voice: syllables that swell and fade, some louder, with pauses between phrases.
fn made_up_voice() -> Vec<f32> {
    let samples: Vec<f32> = (0..WAVE_SAMPLES)
        .map(|index| {
            let at = index as f32;
            let syllable = (at / SYLLABLE * std::f32::consts::PI).sin().abs();
            // A phrase swells from silence and back: its sine moved to 0 … 1, squared so the pauses are long.
            let phrase = ((at / (SYLLABLE * PHRASE)).sin() * 0.5 + 0.5).powi(2);
            let tone = (at * TONE).sin();
            syllable * phrase * tone
        })
        .collect();
    schimmer::audio::peaks(&samples, WAVE_COLUMNS)
}

/// Plays or pauses the sample `which`: while it plays, its clock moves it on at its speed until its end, a pause, or
/// a new run.
pub fn play(catalog: &WeakEntity<Catalog>, which: MediaOf, playing: bool, cx: &mut App) {
    let Some(run) = catalog
        .update(cx, |catalog, cx| {
            let media = which(&mut catalog.store);
            media.playing = playing;
            if playing && media.at >= media.length {
                media.at = 0.;
            }
            media.run += 1;
            cx.notify();
            media.run
        })
        .ok()
    else {
        return;
    };
    if !playing {
        return;
    }
    let catalog = catalog.clone();
    cx.spawn(async move |cx| {
        // The time that really passed, not the ticks counted: a busy machine fires them late.
        let mut last = Instant::now();
        loop {
            cx.background_executor().timer(MEDIA_TICK).await;
            let passed = last.elapsed().as_secs_f32();
            last = Instant::now();
            let going = catalog.update(cx, |catalog, cx| {
                let media = which(&mut catalog.store);
                if media.run != run || !media.playing {
                    return false;
                }
                media.at = (media.at + passed * media.speed).min(media.length);
                if media.at >= media.length {
                    media.playing = false;
                }
                cx.notify();
                media.playing
            });
            if !matches!(going, Ok(true)) {
                return;
            }
        }
    })
    .detach();
}

/// `lanes` with what moved where: the item leaves its lane and stands at its place in the other.
pub fn sorted(lanes: &mut [(&'static str, Vec<&'static str>)], to: &SortMove) {
    let Some(from) = lanes.iter().position(|(key, _)| *key == to.from.as_ref()) else {
        return;
    };
    let Some(at) = lanes[from]
        .1
        .iter()
        .position(|name| *name == to.key.as_ref())
    else {
        return;
    };
    let item = lanes[from].1.remove(at);
    if let Some((_, names)) = lanes.iter_mut().find(|(key, _)| *key == to.to.as_ref()) {
        names.insert(to.index.min(names.len()), item);
    }
}

/// What a sample reads and changes the catalog through.
pub struct Ctx<'a> {
    pub store: &'a Store,
    pub catalog: WeakEntity<Catalog>,
}

impl Ctx<'_> {
    /// What a part calls with a new value: `change` writes it into the store, and the catalog is drawn again.
    pub fn set<T: 'static>(
        &self,
        change: fn(&mut Store, T),
    ) -> impl Fn(T, &mut App) + Clone + 'static {
        let catalog = self.catalog.clone();
        move |value: T, cx: &mut App| {
            catalog
                .update(cx, |catalog, cx| {
                    change(&mut catalog.store, value);
                    cx.notify();
                })
                .ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::all;
    use crate::sample::code_of;

    #[test]
    fn every_state_shows_the_code_that_draws_it() {
        for group in all() {
            for entry in &group.entries {
                for state in &entry.states {
                    let code = code_of(group.source, state.name);
                    assert!(
                        !code.is_empty(),
                        "{} / {} / {}: no code",
                        group.title,
                        entry.title,
                        state.label
                    );
                    assert!(
                        !code.contains("-> AnyElement"),
                        "{}: the code is its body only",
                        state.name
                    );
                }
            }
        }
    }
}
