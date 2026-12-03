//! Text, content and charts.

use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use schimmer::parts::{
    BarChart, Carousel, ChatAttachment, ChatInput, ChatLog, ChatMessage, CodeView, CopyKey, Gauge,
    LineChart, Markdown, PieChart, ScrollArea, Series, Sparkline,
};

use super::{Ctx, Entry, Group};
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
                about: "Linien und Flächen, Balken, Anteile; ← → und der Zeiger lesen einen Wert vor.",
                states: vec![
                    state!("Linien", lines),
                    state!("Balken", bars),
                    state!("Anteile", pie),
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
