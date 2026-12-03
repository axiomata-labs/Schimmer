//! Text, content and charts.

use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use schimmer::parts::{
    BarChart, Carousel, ChatAttachment, ChatInput, ChatLog, ChatMessage, CodeView, CopyKey, Gauge,
    Heatmap, LineChart, Markdown, MediaNames, MediaPlayer, PieChart, Points, ScatterChart,
    ScrollArea, Series, Sparkline,
};
use schimmer::shell::Palette;

use super::{Ctx, Entry, Group, Media, MediaOf, Store};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Inhalt",
        icon: IconName::BookOpen,
        lead: "Text, Code, Messwerte und Diagramme.",
        source: include_str!("content.rs"),
        entries: vec![
            Entry {
                title: "Markdown",
                about: "GFM, von Schimmer gezeichnet; Links mit der Tab-Taste, ← → und Enter.",
                states: vec![state!("Text", markdown)],
            },
            Entry {
                title: "Gespräch",
                about: "Nachrichten beider Seiten in Markdown, mit Code und Anhängen; eine Antwort kommt Stück \
                        für Stück, der Verlauf folgt ihr, solange man unten liest. Enter sendet, ⇧Enter bricht \
                        die Zeile, das Feld wächst mit; während geschrieben wird, hält die Taste an.",
                states: vec![state!("Verlauf", chat)],
            },
            Entry {
                title: "Medien-Player",
                about: "Abspielen und Pause, die Zeitleiste — auch als Wellenform —, Lautstärke mit Pegel, \
                        Geschwindigkeit; für ein Video die Fläche darüber. ← → springen fünf Sekunden.",
                states: vec![state!("Aufnahme", audio), state!("Video", video)],
            },
            Entry {
                title: "Code und Kopieren",
                about: "Code mit unterschiedenen Wörtern, und eine Taste, die einen Text kopiert.",
                states: vec![state!("Code", code), state!("Kopieren", copy)],
            },
            Entry {
                title: "Messanzeige und Karussell",
                about: "Wie voll etwas ist; ein paar Folien, eine gezeigt.",
                states: vec![state!("Messanzeige", gauge), state!("Karussell", carousel)],
            },
            Entry {
                title: "Diagramme",
                about: "Linien und Flächen, Balken, Anteile, Punkte, eine Heatmap; ← → und der Zeiger lesen einen \
                        Wert vor, in der Heatmap auch ↑ ↓.",
                states: vec![
                    state!("Linien", lines),
                    state!("Balken", bars),
                    state!("Anteile", pie),
                    state!("Streuung", scatter),
                    state!("Heatmap", heatmap),
                    state!("Sparkline", sparkline),
                ],
            },
        ],
    }
}

fn markdown(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(520.))
        .child(Markdown::new(
            "readme",
            concat!(
                "### Schimmer\n\nDie Teile der Familie, **selbst gezeichnet**, mit `Code` und ",
                "[einem Link](https://example.org).\n\n- schwebende Platten\n- Teile, die ganz sind",
            ),
        ))
        .into_any_element()
}

fn chat(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let store = ctx.store;
    let writing = store.chat_busy;
    let last = store.chat.len().saturating_sub(1);
    let messages = store.chat.iter().enumerate().map(|(index, said)| {
        let id = ("said", index);
        let message = if said.mine {
            ChatMessage::mine(id, "Du", said.words.clone())
        } else {
            ChatMessage::theirs(id, "Aurora", said.words.clone()).copy("Kopieren", "Kopiert")
        };
        let files = said.files.iter().enumerate().map(|(place, &name)| {
            ChatAttachment::new(SharedString::from(format!("file-{index}-{place}")), name)
                .detail("PNG, 240 KB")
                .on_open(|_, _| {})
        });
        files
            .fold(message, ChatMessage::attachment)
            .when(writing && index == last, |message| {
                message.writing("Schreibt")
            })
    });
    let log = ChatLog::new("log", "Verlauf")
        .messages(messages)
        .announce(store.chat_said.clone());
    let send = ctx.catalog.clone();
    let attach = ctx.set(|store, name| store.chat_files.push(name));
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
    let waiting = store.chat_files.iter().enumerate().map(|(index, &name)| {
        let remove = ctx.set(|store, index: usize| {
            store.chat_files.remove(index);
        });
        ChatAttachment::new(("waiting", index), name)
            .detail("PNG, 240 KB")
            .on_remove("Anhang entfernen", move |_, cx| remove(index, cx))
    });
    let input = ChatInput::new(
        "message",
        &store.chat_input,
        "Nachricht",
        "Senden",
        "Anhalten",
    )
    .busy(writing)
    .on_send(move |words, _, cx| super::chat(&send, words, cx))
    .on_stop(move |_, cx| stop((), cx))
    .on_attach("Datei anhängen", move |_, cx| attach("Skizze.png", cx));
    div()
        .w(px(560.))
        .h(px(440.))
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .child(ScrollArea::new("chat", "Gespräch", log).follow_end("Zum Neuesten")),
        )
        .child(waiting.fold(input, ChatInput::attachment))
        .into_any_element()
}

/// The speeds the players offer, with their words.
const SPEEDS: [(f32, &str); 6] = [
    (0.5, "0,5×"),
    (0.75, "0,75×"),
    (1., "1×"),
    (1.25, "1,25×"),
    (1.5, "1,5×"),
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
    let names = MediaNames::new(
        "Abspielen",
        "Pause",
        "Position",
        "Lautstärke",
        "Stumm",
        "Ton an",
        "Geschwindigkeit",
    );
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
        "Aufnahme vom 3. Dezember",
        &ctx.store.audio,
        |store| &mut store.audio,
    )
    .waveform(ctx.store.peaks.clone())
    .levels(levels(ctx.store).into());
    div().w(px(560.)).child(player).into_any_element()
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
        .child("Sonnenaufgang");
    let player = player(ctx, "video", "Sonnenaufgang", media, |store| {
        &mut store.video
    })
    .surface(WIDESCREEN, frame);
    div().w(px(560.)).child(player).into_any_element()
}

fn code(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(420.))
        .child(
            CodeView::new(
                "code",
                "fn main() {\n    // Ein Gruß\n    println!(\"Hallo, {}!\", 42);\n}",
            )
            .language("rust")
            .copy("Kopieren", "Kopiert"),
        )
        .into_any_element()
}

fn copy(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    CopyKey::new("copy", "ada@beispiel.de", "Adresse kopieren", "Kopiert").into_any_element()
}

fn gauge(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Gauge::new("memory", "Speicher", 0.72, "72 %").into_any_element()
}

fn carousel(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, slide| store.slide = slide);
    let slides = ["Erste", "Zweite", "Dritte"].map(|name| {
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
        .w(px(360.))
        .child(
            Carousel::new("slides", "Folien", slides, "Vorige Folie", "Nächste Folie")
                .shown(ctx.store.slide)
                .height(140.)
                .on_pick(move |slide, _, cx| set(slide, cx)),
        )
        .into_any_element()
}

fn lines(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(520.))
        .child(
            LineChart::new(
                "mentions",
                "Erwähnungen je Tag",
                ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
                [
                    Series::new("Erwähnungen", [120., 180., 150., 240., 310., 280., 350.]),
                    Series::new("Quellen", [40., 60., 90., 80., 120., 150., 140.]),
                ],
            )
            .area()
            .height(160.),
        )
        .into_any_element()
}

fn bars(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(420.))
        .child(
            BarChart::new(
                "takes",
                "Aufnahmen je Monat",
                ["Jan", "Feb", "Mär", "Apr"],
                [12., 18., 9., 22.],
            )
            .height(140.),
        )
        .into_any_element()
}

fn scatter(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(520.))
        .child(
            ScatterChart::new(
                "takes-scatter",
                "Länge und Wörter je Aufnahme",
                [
                    Points::new(
                        "Aurora",
                        [(12., 30.), (25., 64.), (40., 95.), (55., 150.), (70., 172.)],
                    ),
                    Points::new("Ben", [(18., 70.), (30., 82.), (48., 120.), (62., 210.)]),
                ],
            )
            .axes("Länge", "Wörter")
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
        .w(px(420.))
        .child(
            Heatmap::new(
                "busy",
                "Aufnahmen je Wochentag und Stunde",
                ["Mo", "Di", "Mi", "Do", "Fr"],
                hours.map(|hour| format!("{hour} Uhr")),
                values,
            )
            .format(|count| format!("{count}").into()),
        )
        .into_any_element()
}

fn pie(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    PieChart::new(
        "storage",
        "Speicher nach Art",
        [("Stimmen", 42.), ("Sätze", 23.), ("Bilder", 18.)],
    )
    .format(|value| format!("{value:.0} GB").into())
    .into_any_element()
}

fn sparkline(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .gap(px(10.))
        .child("Sichtbarkeit 48 %")
        .child(Sparkline::new([30., 34., 31., 40., 44., 42., 48.]))
        .into_any_element()
}
