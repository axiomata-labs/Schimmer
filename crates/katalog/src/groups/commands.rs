//! Commands and tools: a command palette, a menu bar, dropdown and split keys, a toggle group, a toolbar, a hover
//! card, and the app's steps back and forward.

use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use schimmer::parts::{
    Command, CommandPalette, DropdownKey, HoverCard, Key, Link, MenuBar, MenuItem, SplitKey,
    ToggleGroup, ToggleItem, Toolbar,
};
use schimmer::undo::{self, Step};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Befehle",
        icon: IconName::SquareTerminal,
        lead: "Befehle finden, Menüs und Werkzeuge.",
        source: include_str!("commands.rs"),
        entries: vec![
            Entry {
                title: "Befehlspalette",
                about: "Alles, was eine App kann, gefunden durch Tippen; die App öffnet sie, meist mit ⌘K.",
                states: vec![state!("Palette", palette)],
            },
            Entry {
                title: "Rückgängig und Wiederholen",
                about: "Ein Verlauf für die ganze App: ⌘Z und ⇧⌘Z, oder die Tasten; schnelle Klicks werden ein \
                        Schritt. Ein Feld mit dem Fokus nimmt ⌘Z für sein Tippen.",
                states: vec![state!("Schritte", undo_steps)],
            },
            Entry {
                title: "Menüleiste",
                about: "Wörter mit Menüs wie oben in einem Fenster; ← → gehen von Menü zu Menü.",
                states: vec![state!("Menüleiste", menu_bar)],
            },
            Entry {
                title: "Dropdown- und Split-Taste",
                about: "Eine Taste mit einem Menü; die häufigste Aktion und daneben die anderen.",
                states: vec![state!("Dropdown", dropdown), state!("Split", split_key)],
            },
            Entry {
                title: "Werkzeugleiste",
                about: "Werkzeuge in einer Reihe, mit Linien zwischen dem, was zusammengehört.",
                states: vec![state!("Werkzeuge", toolbar), state!("Umschalter", toggles)],
            },
            Entry {
                title: "Hover-Karte",
                about: "Mehr über etwas Genanntes, wenn der Zeiger kurz darauf ruht.",
                states: vec![state!("Karte", hover_card)],
            },
        ],
    }
}

fn palette(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let (open, close) = (
        ctx.set(|store, ()| store.palette = true),
        ctx.set(|store, ()| store.palette = false),
    );
    div()
        .child(
            Key::new("palette-key", "Befehlspalette")
                .icon(IconName::Search)
                .on_click(move |_, _, cx| open((), cx)),
        )
        .child(
            CommandPalette::new(
                "palette",
                &ctx.store.command,
                "Befehle",
                [
                    Command::new("Neue Stimme").group("Stimmen").keys("cmd-n"),
                    Command::new("Stimme löschen")
                        .group("Stimmen")
                        .keys("cmd-backspace"),
                    Command::new("Als WAV exportieren")
                        .group("Datei")
                        .keys("cmd-e"),
                ],
                "Kein Befehl passt.",
            )
            .open(ctx.store.palette)
            .on_run(|_, _, _| {})
            .on_close(move |_, cx| close((), cx)),
        )
        .into_any_element()
}

fn menu_bar(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    MenuBar::new("menus", "Menüs")
        .menu("Datei", [MenuItem::new("Neu"), MenuItem::new("Öffnen …")])
        .menu(
            "Bearbeiten",
            [MenuItem::new("Kopieren"), MenuItem::new("Löschen").grave()],
        )
        .on_take(|_, _, _, _| {})
        .into_any_element()
}

fn dropdown(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    DropdownKey::new(
        "insert",
        "Einfügen",
        [MenuItem::new("Tabelle"), MenuItem::new("Trennlinie")],
    )
    .on_take(|_, _, _| {})
    .into_any_element()
}

fn split_key(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    SplitKey::new(
        "export",
        "Exportieren",
        "Weitere Formate",
        [MenuItem::new("Als MP3"), MenuItem::new("Als FLAC")],
    )
    .primary()
    .on_click(|_, _| {})
    .on_take(|_, _, _| {})
    .into_any_element()
}

fn toolbar(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Toolbar::new("tools", "Werkzeuge")
        .child(Key::icon_only("undo", IconName::Undo2, "Rückgängig").quiet())
        .child(Key::icon_only("redo", IconName::Redo2, "Wiederholen").quiet())
        .rule()
        .child(DropdownKey::new("insert-tool", "Einfügen", [MenuItem::new("Bild")]).quiet())
        .into_any_element()
}

fn toggles(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, (index, on): (usize, bool)| store.marks[index] = on);
    ToggleGroup::new(
        "marks",
        "Ansicht",
        [
            ToggleItem::word("Wellen"),
            ToggleItem::word("Text"),
            ToggleItem::word("Pausen"),
        ],
    )
    .on(ctx.store.marks.clone())
    .on_toggle(move |index, on, _, cx| set((index, on), cx))
    .into_any_element()
}

fn hover_card(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    HoverCard::new(
        "ada",
        "Über Ada Lovelace",
        Link::new("ada-link", "Ada Lovelace"),
        v_flex()
            .gap(px(6.))
            .child("Ada Lovelace")
            .child("Schrieb 1843 das erste Programm."),
    )
    .into_any_element()
}

fn undo_steps(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let change = |by: i32| {
        let catalog = ctx.catalog.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            let Some(before) = super::count(&catalog, cx) else {
                return;
            };
            let after = before + by;
            super::set_count(&catalog, after, cx);
            // Quick clicks one after the other are one step; it sets the figure it leads to.
            let (to_before, to_after) = (catalog.clone(), catalog.clone());
            let step = Step::new(
                "Zahl ändern",
                move |cx| super::set_count(&to_before, before, cx),
                move |cx| super::set_count(&to_after, after, cx),
            );
            undo::record(step.merges("count"), cx);
        }
    };
    let (back_name, again_name) = (undo::undo_name(cx), undo::redo_name(cx));
    h_flex()
        .gap(px(8.))
        .child(Key::new("less", "−").on_click(change(-1)))
        .child(div().w(px(32.)).child(ctx.store.count.to_string()))
        .child(Key::new("more", "+").on_click(change(1)))
        .child(
            Key::new(
                "undo",
                format!("Rückgängig: {}", back_name.clone().unwrap_or_default()),
            )
            .disabled(back_name.is_none())
            .on_click(|_, _, cx| {
                undo::undo(cx);
            }),
        )
        .child(
            Key::new(
                "redo",
                format!("Wiederholen: {}", again_name.clone().unwrap_or_default()),
            )
            .disabled(again_name.is_none())
            .on_click(|_, _, cx| {
                undo::redo(cx);
            }),
        )
        .into_any_element()
}
