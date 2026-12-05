//! What lies over the page, and what opens: popover, dialog, toast, context menu, disclosures, the tooltip, a split.

use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::*;
use schimmer::parts::{
    Accordion, ContextMenu, Dialog, Disclosure, Key, MenuItem, Popover, Split, Tip, Toast,
    show_toast,
};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Überlagerungen",
        icon: IconName::Copy,
        lead: "Was über der Seite liegt und was sich öffnet.",
        source: include_str!("layers.rs"),
        entries: vec![
            Entry {
                title: "Popover und Dialog",
                about: "Ein Blatt an einer Taste; ein Dialog in der Mitte über einer abgedunkelten Seite.",
                states: vec![state!("Popover", popover), state!("Dialog", dialog)],
            },
            Entry {
                title: "Meldung",
                about: "Ein kurzer Satz oben, der von selbst geht; auf Wunsch mit einer Taste.",
                states: vec![state!("Meldung", toast)],
            },
            Entry {
                title: "Kontextmenü",
                about: "Rechtsklick (oder ⇧F10) auf eine Fläche öffnet, was man damit tun kann.",
                states: vec![state!("Kontextmenü", context_menu)],
            },
            Entry {
                title: "Aufklapper",
                about: "Ein Titel, der mehr zeigt; mehrere übereinander, von denen einer offen ist.",
                states: vec![state!("Einer", disclosure), state!("Stapel", accordion)],
            },
            Entry {
                title: "Tooltip",
                about: "Ein kleines Blatt, das nennt, worauf der Zeiger ruht — auf Wunsch mit Tasten.",
                states: vec![state!("Tooltip", tooltip)],
            },
            Entry {
                title: "Teilung",
                about: "Zwei Bereiche mit einer Naht dazwischen, die man zieht oder mit den Pfeilen schiebt.",
                states: vec![state!("Teilung", split)],
            },
        ],
    }
}

fn popover(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let (open, close) = (
        ctx.set(|store, open| store.popover = open),
        ctx.set(|store, ()| store.popover = false),
    );
    let shown = ctx.store.popover;
    Popover::new(
        "popover",
        "Mehr zur Stimme",
        Key::new("popover-key", "Mehr").on_click(move |_, _, cx| open(!shown, cx)),
        v_flex()
            .gap(px(6.))
            .child("Aurora")
            .child("Deutsch, 3 Sätze"),
    )
    .open(shown)
    .on_close(move |_, cx| close((), cx))
    .into_any_element()
}

fn dialog(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let (open, close, keep) = (
        ctx.set(|store, ()| store.dialog = true),
        ctx.set(|store, ()| store.dialog = false),
        ctx.set(|store, ()| store.dialog = false),
    );
    div()
        .child(
            Key::new("dialog-key", "Stimme löschen …")
                .grave()
                .on_click(move |_, _, cx| open((), cx)),
        )
        .child(
            Dialog::new("dialog", "Stimme löschen?")
                .body("Aurora und ihre Sätze gehen für immer.")
                .key(Key::new("dialog-keep", "Behalten").on_click(move |_, _, cx| keep((), cx)))
                .key(
                    Key::new("dialog-delete", "Löschen")
                        .primary()
                        .grave()
                        .on_click(|_, _, _| {}),
                )
                .open(ctx.store.dialog)
                .on_close(move |_, cx| close((), cx)),
        )
        .into_any_element()
}

fn toast(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("toast-key", "Meldung zeigen")
        .on_click(|_, _, cx| show_toast(Toast::new("Gespeichert.", "Meldung schließen"), cx))
        .into_any_element()
}

fn context_menu(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    ContextMenu::new(
        "context",
        div()
            .p(px(18.))
            .rounded(px(14.))
            .border_1()
            .child("Hier rechts klicken"),
        [
            MenuItem::new("Umbenennen").icon(IconName::Copy),
            MenuItem::new("Duplizieren"),
            MenuItem::new("Löschen").grave(),
        ],
    )
    .on_take(|_, _, _| {})
    .into_any_element()
}

fn disclosure(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, open| store.disclosure = open);
    Disclosure::new(
        "disclosure",
        "Mehr Einstellungen",
        div().child("Tempo, Tonhöhe, Pausen."),
    )
    .open(ctx.store.disclosure)
    .on_toggle(move |open, _, cx| set(*open, cx))
    .into_any_element()
}

fn accordion(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, open| store.section = open);
    Accordion::new("accordion")
        .section("Stimme", div().child("Name und Sprache."))
        .section("Klang", div().child("Tempo und Tonhöhe."))
        .open(ctx.store.section)
        .on_open(move |open, _, cx| set(open, cx))
        .into_any_element()
}

fn tooltip(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .id("tooltip-anchor")
        .child(Key::new("tooltip-key", "Zeig auf mich").on_click(|_, _, _| {}))
        .tooltip(|window, cx| {
            Tip::new("Sucht in allen Stimmen")
                .keys("cmd-f")
                .build(window, cx)
        })
        .into_any_element()
}

fn split(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(480.))
        .h(px(140.))
        .child(Split::new(
            "split",
            "Breite der Liste",
            div().p(px(12.)).child("Liste"),
            div().p(px(12.)).child("Einzelheiten"),
        ))
        .into_any_element()
}
