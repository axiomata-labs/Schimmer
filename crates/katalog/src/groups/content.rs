//! Text, content and charts.

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use schimmer::parts::{
    BarChart, BoxNames, Carousel, ChatAsk, ChatAttachment, ChatFile, ChatHistory, ChatInput,
    ChatLog, ChatMessage, ChatQueued, ChatSuggestion, ChatWriting, Choice, CodePicture, CodeView,
    CopyKey, Dialog, DropdownKey, FontPicker, Gauge, Heatmap, ImageMarkup, Key, LightBox,
    LineChart, Mark, MarkColour, MarkShape, Markdown, Markup, MediaNames, MediaPlayer, MenuItem,
    Pictures, PieChart, Points, Reading, ScatterChart, ScrollArea, SearchField, Selectable, Series,
    Sought, Sparkline, StepState, WorkStep, WorkSteps, grown, into_sight, words as read,
};
use schimmer::shell::Palette;

use super::{Ctx, Entry, Group, Media, MediaOf, Said, Store};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Content",
        icon: IconName::BookOpen,
        lead: "Text, code, readings and charts.",
        source: include_str!("content.rs"),
        entries: vec![
            Entry {
                title: "Markdown",
                about: "GFM, drawn by Schimmer; links with the Tab key, ← → and Enter. Where the app wants it, its \
                        text is chosen with the pointer, over paragraphs, lists, tables and code, and ⌘C copies it. \
                        Code in a sentence is a link where the app knows where it leads, and a block of code is a \
                        picture where the app has drawn one: a click opens it, a key shows its code.",
                states: vec![
                    state!("Text", markdown),
                    state!("Text to choose", markdown_to_choose),
                    state!("Code that leads somewhere", markdown_with_leading_code),
                    state!("Code as a picture", markdown_with_pictures),
                    state!("Pictures under way", markdown_with_pictures_under_way),
                ],
            },
            Entry {
                title: "Plain words",
                about: "Words as they are, in the typeface, size and colour round them. Where the app wants it, they \
                        are chosen and copied like Markdown, and what is looked for in them is marked.",
                states: vec![state!("A command's output", plain_words)],
            },
            Entry {
                title: "Reading",
                about: "What is read in a typeface and a size of its own, whatever the interface has. A menu that \
                        opens out of it is the interface's.",
                states: vec![state!("Conversation", reading)],
            },
            Entry {
                title: "Chat",
                about: "Messages from both sides in Markdown, with code and attachments; a reply arrives piece by \
                        piece, and the log follows it while you read at the bottom. Enter sends, ⇧Enter breaks \
                        the line, the field grows with it; while a reply is being written, the key stops it, \
                        Enter speaks into the work and ⇥ queues a message for after it. / and @ offer commands \
                        and files, ↑ and ↓ bring earlier messages back, and files are pasted or dragged in. A long \
                        conversation draws only what is in sight and keeps the place you read, whatever comes \
                        above it; text is chosen over as many messages as you like.",
                states: vec![
                    state!("History", chat),
                    state!("At work", chat_at_work),
                    state!("Suggestions", chat_suggestions),
                    state!("With steps", chat_with_steps),
                    state!("Search", chat_search),
                    state!("Long", chat_long),
                ],
            },
            Entry {
                title: "Steps of work",
                about: "What was done, to what and how it stands; a step unfolds what came of it with a click, \
                        Enter or Space. One that is done says nothing more.",
                states: vec![state!("Steps", steps)],
            },
            Entry {
                title: "Media player",
                about: "Play and pause, the timeline — also as a waveform —, volume with a level meter, \
                        speed; for a video the surface above. ← → skip five seconds.",
                states: vec![state!("Recording", audio), state!("Video", video)],
            },
            Entry {
                title: "Pictures",
                about: "A picture opens large in a light box: ← → go through the set, + − and pinching zoom, 1 \
                        shows it at its original size, 0 whole, Esc closes. An app may open one itself, with \
                        keys of its own.",
                states: vec![state!("A set", pictures), state!("Light box", light_box)],
            },
            Entry {
                title: "Draw on a picture",
                about: "A pen, an arrow, a rectangle and words, to show what is meant: P A R T choose the tool, the \
                        same again lays it down. ⌘Z goes back, ⌘Enter is done, Esc lets go. By keys, the arrows move \
                        a crosshair and Space sets where a mark begins and ends. The app gets the marks as a value \
                        and paints them into the picture's pixels.",
                states: vec![state!("Draw", markup)],
            },
            Entry {
                title: "Code and copy",
                about: "Code with its words told apart, and a key that copies a text.",
                states: vec![state!("Code", code), state!("Copy", copy)],
            },
            Entry {
                title: "Gauge and carousel",
                about: "How full something is; a few slides, one shown.",
                states: vec![state!("Gauge", gauge), state!("Carousel", carousel)],
            },
            Entry {
                title: "Charts",
                about: "Lines and areas, bars, shares, points, a heatmap; ← → and the pointer read out a \
                        value, in the heatmap ↑ ↓ too.",
                states: vec![
                    state!("Lines", lines),
                    state!("Bars", bars),
                    state!("Shares", pie),
                    state!("Scatter", scatter),
                    state!("Heatmap", heatmap),
                    state!("Sparkline", sparkline),
                ],
            },
        ],
    }
}

fn markdown(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(520.))
        .child(Markdown::new(
            "readme",
            concat!(
                "### Schimmer\n\nThe family's parts, **drawn by itself**, with `code` and ",
                "[a link](https://example.org).\n\n- floating slabs\n- parts that are whole",
            ),
        ))
        .into_any_element()
}

fn markdown_with_leading_code(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let follow = ctx.set(|store, code| store.followed = Some(code));
    // The app knows its files: here a path with a line in it is one.
    let words = Markdown::new(
        "leading",
        concat!(
            "The size is read in `src/upload.rs:42` and kept in `src/store.rs:7`, as [the plan]",
            "(https://example.org) says. `cargo test` passes.",
        ),
    )
    .on_code(
        |code| code.contains(".rs:"),
        move |code, _, cx| follow(code.to_owned(), cx),
    );
    let followed = ctx.store.followed.clone();
    div()
        .flex()
        .flex_col()
        .gap(grown(8.))
        .w(grown(520.))
        .child(words)
        .children(followed.map(|code| read("followed", format!("Opened: {code}"))))
        .into_any_element()
}

/// The picture of the diagram in the samples, with `ink` for its lines and words, and its size.
fn diagram(ink: Hsla) -> (Arc<Image>, Size<f32>) {
    let ink = Rgba::from(ink);
    let [red, green, blue] = [ink.r, ink.g, ink.b].map(|part| (part * 255.).round() as u8);
    let drawn = include_str!("../../pictures/diagram.svg")
        .replace("INK", &format!("#{red:02x}{green:02x}{blue:02x}"));
    let image = Image::from_bytes(ImageFormat::Svg, drawn.into_bytes());
    (Arc::new(image), size(440., 176.))
}

fn markdown_with_pictures(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let show = ctx.set(|store, open| store.diagram_open = open);
    let close = show.clone();
    let name = "From a block of code to its picture";
    // An app draws it in the background when it is asked for the first time; here it is there already.
    let (picture, size) = diagram(Palette::of(cx).ink);
    let large = LightBox::new("diagram-large")
        .picture(picture.clone(), name, None)
        .open(ctx.store.diagram_open)
        .on_close(move |_, cx| close(false, cx));
    let words = Markdown::new(
        "pictured",
        concat!(
            "Each block is asked for as it is drawn:\n\n```mermaid\ngraph LR\n  A[Write code] --> B{Known?}\n",
            "  B -->|yes| C[Show it]\n  B -->|no| D[Draw it]\n  D --> C\n```\n\nWhat the app draws once is kept.",
        ),
    )
    .copy("Copy", "Copied")
    .code_pictures(
        move |language, _, _| {
            (language == "mermaid")
                .then(|| CodePicture::drawn(picture.clone(), size.width, size.height, name))
        },
        move |_, _, _, cx| show(true, cx),
    );
    div()
        .w(grown(520.))
        .child(Selectable::new("choosing-pictured", words))
        .child(large)
        .into_any_element()
}

fn markdown_with_pictures_under_way(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let words = Markdown::new(
        "under-way",
        concat!(
            "Still being drawn:\n\n```mermaid\ngraph LR\n  A --> B\n  B --> C\n```\n\nNot to be drawn:\n\n",
            "```mermaid\ngraph LR\n  A -->\n```",
        ),
    )
    .copy("Copy", "Copied")
    .code_pictures(
        |_, code, _| {
            Some(if code.contains("B --> C") {
                CodePicture::Drawing
            } else {
                CodePicture::Failed("Line 2: an arrow leads nowhere.".into())
            })
        },
        |_, _, _, _| {},
    );
    div().w(grown(520.)).child(words).into_any_element()
}

fn markdown_to_choose(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let words = Markdown::new(
        "to-choose",
        concat!(
            "What is chosen here goes over **everything**, a list too:\n\n- floating slabs\n- parts that are whole\n\n",
            "| Part | Drawn | What it does |\n|---|---|---|\n| Key | itself | answers a press, Enter and Space |\n",
            "| Table | itself | gives a short column what it needs, a long one the rest |\n\n```rust\nlet palette = ",
            "Palette::of(cx);\n```\n\nA click on [a link](https://example.org) opens it, a drag chooses its words.",
        ),
    );
    div()
        .w(grown(520.))
        .child(Selectable::new("choosing", words))
        .into_any_element()
}

fn plain_words(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let output = "Compiling palette v0.4.7\nFinished in 2.31 s\nRunning 451 tests of the palette";
    let palette = Sought::new("palette").current(0);
    let said = div()
        .w(grown(420.))
        .font_family(schimmer::font::JETBRAINS_MONO)
        .text_sm()
        .child(read("output", output).selectable().found(palette));
    Selectable::new("choosing-output", said).into_any_element()
}

fn reading(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let store = ctx.store;
    let sizes = [("90 %", 0.9), ("100 %", 1.), ("125 %", 1.25)];
    let set_font = ctx.set(|store, family| store.reading_font = family);
    let set_size = ctx.set(|store, size| store.reading_size = size);
    let settings = h_flex()
        .gap(grown(12.))
        .child(
            FontPicker::new("reading-font", "Typeface")
                .own("As the interface")
                .chosen(store.reading_font.clone())
                .on_pick(move |family, _, cx| set_font(family, cx)),
        )
        .child(
            Choice::new("reading-size", sizes.map(|(name, _)| name))
                .name("Size")
                .chosen(store.reading_size)
                .on_pick(move |size, _, cx| set_size(size, cx)),
        );
    let said = "It reads the `Palette` once and takes its **roles** from there.";
    let conversation = div()
        .flex()
        .flex_col()
        .items_start()
        .gap(grown(12.))
        .child(ChatMessage::theirs("reads", "Aurora", said).copy("Copy", "Copied"))
        .child(
            DropdownKey::new(
                "answer",
                "Answer",
                ["Shorter", "In more detail"].map(MenuItem::new),
            )
            .on_take(|_, _, _| {}),
        );
    div()
        .w(grown(520.))
        .flex()
        .flex_col()
        .gap(grown(20.))
        .child(settings)
        .child(
            Reading::new(conversation)
                .family(store.reading_font.clone())
                .scale(sizes[store.reading_size].1),
        )
        .into_any_element()
}

/// What the chat sample calls a file it was given.
fn name_of(file: &ChatFile) -> SharedString {
    match file {
        ChatFile::Path(path) => path.file_name().map_or_else(
            || path.display().to_string().into(),
            |name| name.to_string_lossy().into_owned().into(),
        ),
        ChatFile::Picture(_) => "Pasted picture".into(),
    }
}

fn chat(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let store = ctx.store;
    let writing = store.chat_busy;
    let last = store.chat.len().saturating_sub(1);
    let messages = store.chat.iter().enumerate().map(|(index, said)| {
        let id = ("said", index);
        let message = if said.mine {
            ChatMessage::mine(id, "You", said.words.clone())
        } else {
            ChatMessage::theirs(id, "Aurora", said.words.clone()).copy("Copy", "Copied")
        };
        let files = said.files.iter().enumerate().map(|(place, name)| {
            let id = SharedString::from(format!("file-{index}-{place}"));
            ChatAttachment::new(id, name.clone())
                .detail("PNG, 240 KB")
                .on_open(|_, _| {})
        });
        files
            .fold(message, ChatMessage::attachment)
            .when(writing && index == last, |message| {
                message.writing("Writing")
            })
    });
    let log = ChatLog::new("log", "History")
        .messages(messages)
        .announce(store.chat_said.clone());
    let send = ctx.catalog.clone();
    let attach = ctx.set(|store, name| store.chat_files.push(name));
    let given = attach.clone();
    let (earlier, later) = (ctx.catalog.clone(), ctx.catalog.clone());
    let stop = ctx.set(|store, ()| {
        store.chat_busy = false;
        // Stopped before a word came, the answer was nothing: it goes.
        if store
            .chat
            .last()
            .is_some_and(|said| !said.mine && said.words.is_empty())
        {
            store.chat.pop();
        }
    });
    let waiting = store.chat_files.iter().enumerate().map(|(index, name)| {
        let remove = ctx.set(|store, index: usize| {
            store.chat_files.remove(index);
        });
        ChatAttachment::new(("waiting", index), name.clone())
            .detail("PNG, 240 KB")
            .on_remove("Remove attachment", move |_, cx| remove(index, cx))
    });
    // Said while the answer is being written, it stands before the answer.
    let interject = ctx.set(|store, words: SharedString| {
        store.chat_recalled = 0;
        let before_answer = store.chat.len().saturating_sub(1);
        store.chat.insert(
            before_answer,
            Said {
                mine: true,
                words: words.to_string(),
                files: Vec::new(),
            },
        );
    });
    let queue = ctx.set(|store, words| {
        store.chat_recalled = 0;
        store.chat_queue.push((store.chat_queued, words));
        store.chat_queued += 1;
    });
    let queued = store.chat_queue.iter().map(|(number, words)| {
        let number = *number;
        let leave = ctx.set(|store, number| store.chat_queue.retain(|(own, _)| *own != number));
        let drop = leave.clone();
        ChatQueued::new(("queued", number), words.clone())
            .on_take_back("Take back", move |_, cx| leave(number, cx))
            .on_remove("Remove", move |_, cx| drop(number, cx))
    });
    let input = ChatInput::new("message", &store.chat_input, "Message", "Send", "Stop")
        .busy(writing)
        .on_send(move |words, _, cx| super::chat(&send, words, cx))
        .on_stop(move |_, cx| stop((), cx))
        .on_interject("Say it now", move |words, _, cx| interject(words, cx))
        .on_queue("Send after this", move |words, _, cx| queue(words, cx))
        .queued("Waiting", queued)
        .on_attach("Attach file", move |_, cx| attach("Sketch.png".into(), cx))
        .on_files(move |files, _, cx| files.iter().for_each(|file| given(name_of(file), cx)))
        .on_earlier(move |written, _, cx| super::recalled(&earlier, false, written, cx))
        .on_later(move |written, _, cx| super::recalled(&later, true, written, cx));
    div()
        .w(grown(560.))
        .h(grown(440.))
        .flex()
        .flex_col()
        .gap(grown(12.))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .child(ScrollArea::new("chat", "Chat", log).follow_end("To the latest")),
        )
        .child(waiting.fold(input, ChatInput::attachment))
        .into_any_element()
}

fn chat_at_work(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let store = ctx.store;
    let hear = ctx.set(|store, words| store.work_heard = words);
    let queue = ctx.set(|store, words| {
        let number = store.work_queue.last().map_or(0, |(number, _)| number + 1);
        store.work_queue.push((number, words));
    });
    let queued = store.work_queue.iter().map(|(number, words)| {
        let number = *number;
        let leave = ctx.set(|store, number| store.work_queue.retain(|(own, _)| *own != number));
        let drop = leave.clone();
        ChatQueued::new(("waiting", number), words.clone())
            .on_take_back("Take back", move |_, cx| leave(number, cx))
            .on_remove("Remove", move |_, cx| drop(number, cx))
    });
    div()
        .w(grown(560.))
        .flex()
        .flex_col()
        .gap(grown(12.))
        .child(read(
            "heard",
            format!("Said into the work: {}", store.work_heard),
        ))
        .child(
            ChatInput::new("at-work", &store.work_input, "Message", "Send", "Stop")
                .busy(true)
                .on_interject("Say it now", move |words, _, cx| hear(words, cx))
                .on_queue("Send after this", move |words, _, cx| queue(words, cx))
                .queued("Waiting", queued)
                .on_stop(|_, _| {}),
        )
        .into_any_element()
}

/// What the steps sample read, and what came of the command it ran.
const READ: &str = "//! A key: a word or a sign that does something.";
const RAN: &str = "running 3 tests\ntest reads_the_palette ... ok\ntest draws_on_a_card ... ok\ntest \
                   keeps_its_click ... FAILED\n\ntest result: FAILED. 2 passed; 1 failed";

fn steps(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let toggle = ctx.set(|store, step| {
        if !store.steps_open.remove(&step) {
            store.steps_open.insert(step);
        }
    });
    let open = |step: usize| ctx.store.steps_open.contains(&step);
    let (read, ran) = (toggle.clone(), toggle);
    let result = |id: &'static str, code: &'static str| {
        ScrollArea::new(id, "Result", CodeView::new("result", code).flat(true)).max_height(96.)
    };
    let steps = [
        WorkStep::new("read", "Read")
            .icon(IconName::File)
            .about("crates/schimmer/src/parts/key.rs")
            .fact("180 lines")
            .on_toggle(move |_, _, cx| read(0, cx))
            .when(open(0), |step| step.unfolded(result("read", READ))),
        WorkStep::new("run", "Ran")
            .icon(IconName::SquareTerminal)
            .about("cargo test --package schimmer --lib parts::key")
            .fact("4.1 s")
            .state(StepState::Failed)
            .on_toggle(move |_, _, cx| ran(1, cx))
            .when(open(1), |step| step.unfolded(result("ran", RAN))),
        WorkStep::new("push", "Push")
            .icon(IconName::ArrowUp)
            .about("origin main")
            .state(StepState::Refused)
            .note("Not before the tests pass."),
        WorkStep::new("ask", "Edit")
            .icon(IconName::Pencil)
            .about("crates/schimmer/src/parts/key.rs")
            .state(StepState::Waiting),
        WorkStep::new("search", "Search")
            .icon(IconName::Search)
            .about("stop_propagation")
            .state(StepState::Running),
    ];
    div()
        .w(grown(560.))
        .child(WorkSteps::new("steps", "Steps of work", steps))
        .into_any_element()
}

fn chat_with_steps(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let toggle = ctx.set(|store, step| {
        if !store.steps_open.remove(&step) {
            store.steps_open.insert(step);
        }
    });
    let places = "key.rs:210\nchip.rs:88\ncard.rs:104";
    let found = WorkStep::new("found", "Found")
        .icon(IconName::Search)
        .about("fn render")
        .fact("12 places")
        .on_toggle(move |_, _, cx| toggle(2, cx))
        .when(ctx.store.steps_open.contains(&2), |step| {
            step.unfolded(CodeView::new("places", places).flat(true))
        });
    let read = WorkStep::new("read", "Read")
        .icon(IconName::File)
        .about("key.rs");
    let log = ChatLog::new("log", "History")
        .reading_width(480.)
        .messages([
            ChatMessage::mine("asked", "You", "Where is a key *drawn*?").plain(),
            ChatMessage::theirs("first", "Aurora", "I look for it."),
        ])
        .entry(WorkSteps::new("work", "Steps of work", [found, read]))
        .entry(ChatMessage::theirs("then", "Aurora", "In `key.rs`, in `Key::render`.").unnamed())
        .entry(ChatWriting::new("writing", "Writing"));
    div().w(grown(640.)).child(log).into_any_element()
}

/// How many messages the long conversation has, how many are not loaded at first, and how many a key loads.
const LONG_ALL: usize = 5000;
pub const LONG_LOADED: usize = 4000;
const LONG_STEP: usize = 500;

/// What message `number` of the long conversation says.
fn long_said(number: usize) -> String {
    match number % 6 {
        0 => format!("{number}: how does a part find its colours?"),
        1 => "It reads the **palette**:\n\n```rust\nlet palette = Palette::of(cx);\n```".into(),
        2 => format!("{number}: and on a card?"),
        3 => "There the palette takes the card's roles:\n\n- `on_card` for its ink\n- `well` for what lies in it".into(),
        4 => format!("{number}: how long may an answer be?"),
        _ => "As long as it takes. What is out of sight is not drawn, so a conversation of thousands of messages \
              scrolls as lightly as a short one, and the place you read stays where it is."
            .into(),
    }
}

fn chat_long(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let store = ctx.store;
    let first = store.long_first;
    // Each entry has a key of its own that stays: by it the place is found again when earlier ones are loaded.
    let keys: Vec<ElementId> = (first..LONG_ALL)
        .map(|number| ("long", number).into())
        .collect();
    let history = ChatHistory::new(
        "long",
        "History",
        "To the latest",
        keys,
        move |index, _, _| {
            let number = first + index;
            if number.is_multiple_of(2) {
                ChatMessage::mine("said", "You", long_said(number))
            } else {
                ChatMessage::theirs("said", "Aurora", long_said(number)).copy("Copy", "Copied")
            }
        },
    );
    let load = ctx.set(|store, ()| store.long_first = store.long_first.saturating_sub(LONG_STEP));
    let go = ctx.set(|store, ()| store.long_place.go_to(0));
    let keys = h_flex()
        .gap(grown(12.))
        .child(
            Key::new("load", "Load 500 earlier")
                .disabled(first == 0)
                .on_click(move |_, _, cx| load((), cx)),
        )
        .child(Key::new("first", "To the first").on_click(move |_, _, cx| go((), cx)))
        .child(read("loaded", format!("{} messages", LONG_ALL - first)));
    div()
        .w(grown(560.))
        .h(grown(440.))
        .flex()
        .flex_col()
        .gap(grown(12.))
        .child(keys)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .child(history.track(&store.long_place)),
        )
        .into_any_element()
}

fn chat_search(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let store = ctx.store;
    let words = store.sought.read(cx).value();
    let talk = [
        (true, "How does a part find its colours?"),
        (
            false,
            "A part reads the **palette**:\n\n```rust\nlet palette = Palette::of(cx);\n```",
        ),
        (true, "And on a card?"),
        (
            false,
            "There the palette takes the card's roles: `palette.on_card()`.",
        ),
    ];
    // How many places each message has, and how many came before it.
    let counts = talk.map(|(_, said)| Markdown::hits_in(said, &words));
    let all: usize = counts.iter().sum();
    let at = store.sought_at.checked_rem(all).unwrap_or_default();
    let (goes, area) = (&store.sought_goes, &store.sought_in);
    let mut before = 0;
    let messages =
        talk.into_iter()
            .zip(counts)
            .enumerate()
            .map(|(index, ((mine, said), count))| {
                let mut sought = Sought::new(words.clone());
                if (before..before + count).contains(&at) {
                    let (goes, area) = (goes.clone(), area.clone());
                    sought = sought
                        .current(at - before)
                        .on_place(move |place, window, cx| {
                            if goes.replace(false) {
                                into_sight(&area, place, window, cx);
                            }
                        });
                }
                before += count;
                let message = if mine {
                    ChatMessage::mine(("said", index), "You", said)
                } else {
                    ChatMessage::theirs(("said", index), "Aurora", said)
                };
                message.found(sought)
            });
    let log = ChatLog::new("log", "History").messages(messages);
    let next = ctx.set(|store, all: usize| {
        store.sought_at = (store.sought_at + 1).checked_rem(all).unwrap_or_default();
        store.sought_goes.set(true);
    });
    let place = if all == 0 { 0 } else { at + 1 };
    let search = h_flex()
        .gap(grown(12.))
        .child(
            div()
                .flex_1()
                .child(SearchField::new(&store.sought, "Search")),
        )
        .child(read("place", format!("{place} of {all}")))
        .child(
            Key::icon_only("next", IconName::ArrowDown, "Next")
                .on_click(move |_, _, cx| next(all, cx)),
        );
    div()
        .w(grown(560.))
        .flex()
        .flex_col()
        .gap(grown(12.))
        .child(search)
        .child(
            ScrollArea::new("chat", "Chat", log)
                .track(area)
                .max_height(220.),
        )
        .into_any_element()
}

/// The commands the chat sample knows: its name, what it does, and what it still expects.
const COMMANDS: [(&str, &str, Option<&str>); 5] = [
    ("/clear", "Begin a new conversation", None),
    ("/compact", "Sum up what was said so far", None),
    ("/help", "What can be done here", None),
    ("/model", "Choose who answers", Some("<name>")),
    (
        "/rename",
        "Give the conversation a name",
        Some("<new name>"),
    ),
];
/// The files the chat sample knows.
const PATHS: [&str; 5] = [
    "docs/pitfalls.md",
    "src/parts/chat/input.rs",
    "src/parts/chat/suggest.rs",
    "src/shell/paint.rs",
    "README.md",
];

/// What the chat sample finds for `ask`: a command only at the very beginning, a file anywhere.
fn offers(ask: &ChatAsk) -> Vec<ChatSuggestion> {
    let word = ask.word.to_lowercase();
    match ask.sign {
        '/' if ask.at == 0 => COMMANDS
            .iter()
            .filter(|(name, ..)| name[1..].starts_with(&word))
            .map(|&(name, does, expects)| {
                let command = ChatSuggestion::new(name)
                    .detail(does)
                    .icon(IconName::SquareTerminal)
                    .group("Commands");
                match expects {
                    Some(_) => command,
                    None => command.runs(),
                }
            })
            .collect(),
        '@' => PATHS
            .iter()
            .filter(|path| path.to_lowercase().contains(&word))
            .map(|path| {
                ChatSuggestion::new(*path)
                    .insert(format!("@{path} "))
                    .icon(IconName::File)
                    .group("Files")
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn chat_suggestions(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let store = ctx.store;
    let ask = ctx.set(|store, ask| store.ask = ask);
    let hear = ctx.set(|store, words| store.work_heard = words);
    // What a command still expects, while nothing follows it.
    let written = store.ask_input.read(cx).value();
    let expects = COMMANDS
        .iter()
        .find(|(name, ..)| written.strip_prefix(name) == Some(" "))
        .and_then(|(_, _, expects)| *expects);
    let hello = ChatMessage::theirs(
        "hello",
        "Aurora",
        "Type `/` for a command or `@` for a file.",
    );
    div()
        .w(grown(560.))
        .h(grown(320.))
        .flex()
        .flex_col()
        .justify_between()
        .child(hello)
        .child(
            ChatInput::new("asking", &store.ask_input, "Message", "Send", "Stop")
                .suggest_for(['/', '@'], move |now, _, cx| ask(now, cx))
                .suggestions(
                    "Suggestions",
                    store.ask.clone(),
                    store.ask.iter().flat_map(offers),
                )
                .hint(expects.unwrap_or_default())
                .on_send(move |words, _, cx| hear(words, cx)),
        )
        .into_any_element()
}

/// The speeds the players offer, with their words.
const SPEEDS: [(f32, &str); 6] = [
    (0.5, "0.5×"),
    (0.75, "0.75×"),
    (1., "1×"),
    (1.25, "1.25×"),
    (1.5, "1.5×"),
    (2., "2×"),
];
/// How many of the recording's recent columns the level meter shows, and the level of silence, dBFS.
const METER_COLUMNS: usize = 12;
const SILENCE: f32 = -60.;
/// Decibels to each tenfold of an amplitude.
const DB_PER_DECADE: f32 = 20.;
/// The video's shape, and its sky: the hue it starts at and how far it turns, how deep its colour, and how light it
/// starts and how much lighter it grows.
const WIDESCREEN: f32 = 16. / 9.;
const DAWN_HUE: f32 = 0.01;
const HUE_TURN: f32 = 0.11;
const SKY_SATURATION: f32 = 0.7;
const DAWN_LIGHT: f32 = 0.3;
const LIGHT_GAIN: f32 = 0.25;

/// A player of the sample `media`, which `which` finds in the store, telling the store what the hand asks for.
fn player(
    ctx: &Ctx,
    id: &'static str,
    name: &'static str,
    media: &Media,
    which: MediaOf,
) -> MediaPlayer {
    // The library's own names, in the app's language.
    let names = MediaNames::default();
    let catalog = ctx.catalog.clone();
    let seek = ctx.set(|store, (which, at): (MediaOf, f32)| which(store).at = at);
    let turn = ctx.set(|store, (which, volume): (MediaOf, f32)| {
        let media = which(store);
        media.volume = volume;
        // Turned up, a muted player sounds again.
        media.muted = media.muted && volume == 0.;
    });
    let mute = ctx.set(|store, (which, muted): (MediaOf, bool)| which(store).muted = muted);
    let speed = ctx.set(|store, (which, speed): (MediaOf, f32)| which(store).speed = speed);
    MediaPlayer::new(id, name, &names)
        .playing(media.playing)
        .time(media.at, media.length)
        .volume(media.volume, media.muted)
        .speed(media.speed, SPEEDS)
        .on_play(move |playing, _, cx| super::play(&catalog, which, playing, cx))
        .on_seek(move |at, _, cx| seek((which, at), cx))
        .on_volume(move |volume, _, cx| turn((which, volume), cx))
        .on_mute(move |muted, _, cx| mute((which, muted), cx))
        .on_speed(move |chosen, _, cx| speed((which, chosen), cx))
}

/// The levels the recording's meter shows: its recent columns as loud as it plays — silence while it does not.
fn levels(store: &Store) -> Vec<f32> {
    let media = &store.audio;
    let heard = media.playing && !media.muted;
    let columns = store.peaks.len();
    let now = (media.at / media.length.max(1.) * columns as f32) as usize;
    (now.saturating_sub(METER_COLUMNS)..now)
        .map(|column| match store.peaks.get(column) {
            Some(peak) if heard => (DB_PER_DECADE * (peak * media.volume).log10()).max(SILENCE),
            _ => SILENCE,
        })
        .collect()
}

fn audio(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let player = player(
        ctx,
        "audio",
        "Recording of 3 December",
        &ctx.store.audio,
        |store| &mut store.audio,
    )
    .waveform(ctx.store.peaks.clone())
    .levels(levels(ctx.store).into());
    div().w(grown(560.)).child(player).into_any_element()
}

fn video(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let media = &ctx.store.video;
    // The app draws the frames; here a sky that turns from red to yellow as the video runs.
    let passed = media.at / media.length.max(1.);
    let palette = Palette::of(cx);
    let frame = div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(hsla(
            DAWN_HUE + passed * HUE_TURN,
            SKY_SATURATION,
            DAWN_LIGHT + passed * LIGHT_GAIN,
            1.,
        ))
        .text_color(palette.accent_ink)
        .text_xl()
        .child("Sunrise");
    let player =
        player(ctx, "video", "Sunrise", media, |store| &mut store.video).surface(WIDESCREEN, frame);
    div().w(grown(560.)).child(player).into_any_element()
}

/// The pictures of the samples: their files, their names and what stands under them.
const PICTURES: [(&str, &str, &str); 4] = [
    ("dunes", "Dunes in the evening", "The last hour of light"),
    ("sea", "The sea", "Wind from the west"),
    ("forest", "A forest", "Early in the morning"),
    ("night", "Night", "Far from any town"),
];

/// The file of the picture `name`.
fn picture_file(name: &str) -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../schimmer/examples/pictures"
    ))
    .join(name)
    .with_extension("png")
}

fn pictures(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = PICTURES.into_iter().fold(
        Pictures::new("pictures", 3. / 2., BoxNames::default()).across(2),
        |set, (file, name, caption)| set.picture(picture_file(file), name, Some(caption.into())),
    );
    div().w(grown(520.)).child(set).into_any_element()
}

fn light_box(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let show = ctx.set(|store, shown| store.light_box = shown);
    let (moves, close) = (show.clone(), show.clone());
    // The app's own list of them, here keys: the light box knows every picture, whatever the list draws.
    let keys = PICTURES.into_iter().enumerate().map(|(at, (_, name, _))| {
        let show = show.clone();
        Key::new(("show", at), name).on_click(move |_, _, cx| show(Some(at), cx))
    });
    let shown = ctx.store.light_box;
    let light_box = PICTURES
        .into_iter()
        .fold(
            LightBox::new("light-box"),
            |light_box, (file, name, caption)| {
                light_box.picture(picture_file(file), name, Some(caption.into()))
            },
        )
        .open(shown.is_some())
        .at(shown.unwrap_or_default())
        .tool(IconName::Copy, "Copy the name", |at, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(PICTURES[at].1.into()));
        })
        .on_move(move |to, _, cx| moves(Some(to), cx))
        .on_close(move |_, cx| close(None, cx));
    h_flex()
        .gap(grown(8.))
        .children(keys)
        .child(light_box)
        .into_any_element()
}

/// What is drawn on the picture before anybody opened it: an app gives back what it kept.
pub(super) fn drawn_already() -> Markup {
    let words = MarkShape::Words {
        at: point(92., 62.),
        words: "Follow the crest".into(),
    };
    let arrow = MarkShape::Arrow {
        from: point(214., 84.),
        to: point(352., 148.),
    };
    let rectangle = MarkShape::Rectangle {
        from: point(24., 236.),
        to: point(132., 296.),
    };
    [
        Mark::new(words, MarkColour::Red),
        Mark::new(arrow, MarkColour::Red),
        Mark::new(rectangle, MarkColour::Yellow),
    ]
    .into_iter()
    .collect()
}

fn markup(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let open = ctx.set(|store, open| store.markup_open = open);
    let asks = ctx.set(|store, asks| store.markup_asks = asks);
    let keep = ctx.set(|store, drawn| store.markup = drawn);
    let (close, ask, stay, goes_on) = (open.clone(), asks.clone(), asks.clone(), asks.clone());
    let (done, drop, discard) = (open.clone(), open.clone(), asks);
    let (file, name, _) = PICTURES[0];
    h_flex()
        .gap(grown(8.))
        .child(Key::new("draw", "Draw").on_click(move |_, _, cx| open(true, cx)))
        .child(format!("{} marks", ctx.store.markup.marks().len()))
        .child(
            ImageMarkup::new("markup", picture_file(file), name)
                .open(ctx.store.markup_open)
                .markup(ctx.store.markup.clone())
                .on_done(move |markup, _, cx| {
                    keep(markup, cx);
                    done(false, cx);
                })
                // What was drawn is not lost without a word.
                .on_cancel(move |drawn, _, cx| {
                    if drawn {
                        ask(true, cx);
                    } else {
                        close(false, cx);
                    }
                }),
        )
        .child(
            Dialog::new("discard", "Discard what you drew?")
                .open(ctx.store.markup_asks)
                .on_close(move |_, cx| stay(false, cx))
                .key(
                    Key::new("discard-no", "Go on drawing")
                        .on_click(move |_, _, cx| goes_on(false, cx)),
                )
                .key(
                    Key::new("discard-yes", "Discard")
                        .primary()
                        .grave()
                        .on_click(move |_, _, cx| {
                            discard(false, cx);
                            drop(false, cx);
                        }),
                ),
        )
        .into_any_element()
}

fn code(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(420.))
        .child(
            CodeView::new(
                "code",
                "fn main() {\n    // A greeting\n    println!(\"Hello, {}!\", 42);\n}",
            )
            .language("rust")
            .copy("Copy", "Copied"),
        )
        .into_any_element()
}

fn copy(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    CopyKey::new("copy", "ada@example.org", "Copy address", "Copied").into_any_element()
}

fn gauge(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Gauge::new("memory", "Memory", 0.72, "72 %").into_any_element()
}

fn carousel(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, slide| store.slide = slide);
    let slides = ["First", "Second", "Third"].map(|name| {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .border_1()
            .child(name)
            .into_any_element()
    });
    div()
        .w(grown(360.))
        .child(
            Carousel::new("slides", "Slides", slides, "Previous slide", "Next slide")
                .shown(ctx.store.slide)
                .height(140.)
                .on_pick(move |slide, _, cx| set(slide, cx)),
        )
        .into_any_element()
}

fn lines(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(520.))
        .child(
            LineChart::new(
                "mentions",
                "Mentions per day",
                ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
                [
                    Series::new("Mentions", [120., 180., 150., 240., 310., 280., 350.]),
                    Series::new("Sources", [40., 60., 90., 80., 120., 150., 140.]),
                ],
            )
            .area()
            .height(160.),
        )
        .into_any_element()
}

fn bars(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(420.))
        .child(
            BarChart::new(
                "takes",
                "Takes per month",
                ["Jan", "Feb", "Mar", "Apr"],
                [12., 18., 9., 22.],
            )
            .height(140.),
        )
        .into_any_element()
}

fn scatter(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(520.))
        .child(
            ScatterChart::new(
                "takes-scatter",
                "Length and words per take",
                [
                    Points::new(
                        "Aurora",
                        [(12., 30.), (25., 64.), (40., 95.), (55., 150.), (70., 172.)],
                    ),
                    Points::new("Ben", [(18., 70.), (30., 82.), (48., 120.), (62., 210.)]),
                ],
            )
            .axes("Length", "Words")
            .format(
                |seconds| format!("{seconds} s").into(),
                |words| format!("{words}").into(),
            )
            .height(160.),
        )
        .into_any_element()
}

fn heatmap(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let hours = ["8", "10", "12", "14", "16", "18"];
    let values = [
        [2., 5., 3., 6., 4., 1.],
        [3., 7., 4., 8., 6., 2.],
        [1., 4., 6., 9., 7., 3.],
        [2., 6., 5., 7., 9., 4.],
        [0., 2., 3., 4., 3., 1.],
    ];
    div()
        .w(grown(420.))
        .child(
            Heatmap::new(
                "busy",
                "Takes per weekday and hour",
                ["Mon", "Tue", "Wed", "Thu", "Fri"],
                hours.map(|hour| format!("{hour}:00")),
                values,
            )
            .format(|count| format!("{count}").into()),
        )
        .into_any_element()
}

fn pie(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    PieChart::new(
        "storage",
        "Storage by kind",
        [("Voices", 42.), ("Sentences", 23.), ("Images", 18.)],
    )
    .format(|value| format!("{value:.0} GB").into())
    .into_any_element()
}

fn sparkline(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .gap(grown(10.))
        .child("Visibility 48 %")
        .child(Sparkline::new([30., 34., 31., 40., 44., 42., 48.]))
        .into_any_element()
}
