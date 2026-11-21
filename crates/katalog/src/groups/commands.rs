//! Commands and tools: a command palette, a menu bar, dropdown and split keys, a toggle group, a toolbar, a hover
//! card.

use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::*;
use schimmer::parts::{
    Command, CommandPalette, DropdownKey, HoverCard, Key, Link, MenuBar, MenuItem, SplitKey,
    ToggleGroup, ToggleItem, Toolbar,
};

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
