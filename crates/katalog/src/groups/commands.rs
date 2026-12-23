//! Commands and tools: a command palette, a finder, a menu bar, dropdown and split keys, a toggle group, a toolbar, a hover
//! card, and the app's steps back and forward.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use schimmer::parts::{
    Command, CommandPalette, DropdownKey, Finder, Found, HoverCard, Key, Link, MenuBar, MenuItem,
    SplitKey, ToggleGroup, ToggleItem, Tool, ToolLabels, Toolbar, grown,
};
use schimmer::undo::{self, Step};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Commands",
        icon: IconName::SquareTerminal,
        lead: "Finding commands, menus and tools.",
        source: include_str!("commands.rs"),
        entries: vec![
            Entry {
                title: "Command palette",
                about: "All an app can do, found by typing; the app opens it, mostly with ⌘K.",
                states: vec![state!("Palette", palette)],
            },
            Entry {
                title: "Finder",
                about: "A file found by typing, mostly with ⌘P: worked as the palette, but the app finds — what is \
                        typed goes to it, and it gives the rows, the letters that matched lit, where each is quietly \
                        beside it. It says when it still reads and when it cut the list short.",
                states: vec![state!("Files", finder)],
            },
            Entry {
                title: "Undo and redo",
                about: "One history for the whole app: ⌘Z and ⇧⌘Z, or the keys; quick clicks become one \
                        step. A field with focus takes ⌘Z for its typing.",
                states: vec![state!("Steps", undo_steps)],
            },
            Entry {
                title: "Menu bar",
                about: "Words with menus like at the top of a window; ← → go from menu to menu.",
                states: vec![state!("Menu bar", menu_bar)],
            },
            Entry {
                title: "Dropdown and split key",
                about: "A key with a menu; the most common action and the others beside it.",
                states: vec![
                    state!("Dropdown", dropdown),
                    state!("Only its sign", dropdown_sign),
                    state!("Small", dropdown_small),
                    state!("Split", split_key),
                ],
            },
            Entry {
                title: "Toolbar",
                about: "Tools in a row, with lines between what belongs together: one stop for the Tab key, \
                        ← → go from tool to tool, Home and End to the ends. What does not fit goes into a menu \
                        behind the key for more. The tools show their signs, their names or both; standing one \
                        under the other, they are a palette whose one chosen tool is a mode.",
                states: vec![
                    state!("Tools", toolbar),
                    state!("Narrow", narrow_toolbar),
                    state!("Labels", labelled_toolbars),
                    state!("Palette", tool_palette),
                    state!("Toggles", toggles),
                ],
            },
            Entry {
                title: "Hover card",
                about: "More about something named, when the pointer rests on it for a moment.",
                states: vec![state!("Card", hover_card)],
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
            Key::new("palette-key", "Command palette")
                .icon(IconName::Search)
                .on_click(move |_, _, cx| open((), cx)),
        )
        .child(
            CommandPalette::new(
                "palette",
                &ctx.store.command,
                "Commands",
                [
                    Command::new("New voice").group("Voices").keys("cmd-n"),
                    Command::new("Delete voice")
                        .group("Voices")
                        .keys("cmd-backspace"),
                    Command::new("Export as WAV").group("File").keys("cmd-e"),
                ],
                "No command matches.",
            )
            .open(ctx.store.palette)
            .on_run(|_, _, _| {})
            .on_close(move |_, cx| close((), cx)),
        )
        .into_any_element()
}

/// The files the finder sample finds among, and their folders.
const FILES: [(&str, &str); 6] = [
    ("main.rs", "crates/katalog/src"),
    ("mod.rs", "crates/schimmer/src/parts"),
    ("finder.rs", "crates/schimmer/src/parts"),
    ("Cargo.toml", ""),
    ("README.md", ""),
    ("paint.rs", "crates/schimmer/src/shell"),
];

fn finder(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let (open, close) = (
        ctx.set(|store, ()| store.finding = true),
        ctx.set(|store, ()| store.finding = false),
    );
    let asked = ctx.set(|store, typed: String| store.found_for = typed);
    // The app finds: here the files whose names hold the letters typed, in their order.
    let found = FILES.iter().filter_map(|(name, place)| {
        let matched = letters_in(name, &ctx.store.found_for)?;
        Some(
            Found::new(*name)
                .matched(matched)
                .place(*place)
                .icon(IconName::File),
        )
    });
    div()
        .child(
            Key::new("finder-key", "Open file …")
                .icon(IconName::Search)
                .on_click(move |_, _, cx| open((), cx)),
        )
        .child(
            Finder::new(
                "finder",
                &ctx.store.finder,
                "Open file",
                found,
                "No file matches.",
            )
            .foot("Files of this project only")
            .open(ctx.store.finding)
            .on_query(move |typed, _, cx| asked(typed.to_string(), cx))
            .on_run(|_, _, _| {})
            .on_close(move |_, cx| close((), cx)),
        )
        .into_any_element()
}

/// The places of the letters of `typed` in `name`, in their order and ignoring case: where a fuzzy match lights.
fn letters_in(name: &str, typed: &str) -> Option<Vec<usize>> {
    let mut wanted = typed
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .map(|letter| letter.to_ascii_lowercase())
        .peekable();
    let mut places = Vec::new();
    for (place, letter) in name.chars().enumerate() {
        if wanted.peek() == Some(&letter.to_ascii_lowercase()) {
            places.push(place);
            wanted.next();
        }
    }
    wanted.peek().is_none().then_some(places)
}

fn menu_bar(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    MenuBar::new("menus", "Menus")
        .menu("File", [MenuItem::new("New"), MenuItem::new("Open …")])
        .menu(
            "Edit",
            [MenuItem::new("Copy"), MenuItem::new("Delete").grave()],
        )
        .on_take(|_, _, _, _| {})
        .into_any_element()
}

fn dropdown(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    DropdownKey::new(
        "insert",
        "Insert",
        [MenuItem::new("Table"), MenuItem::new("Divider")],
    )
    .on_take(|_, _, _| {})
    .into_any_element()
}

fn dropdown_sign(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    DropdownKey::new(
        "column",
        "",
        // What takes something away for good stands apart, under a line.
        [
            MenuItem::new("Rename"),
            MenuItem::new("Delete").grave().divided(),
        ],
    )
    .icon(IconName::Ellipsis)
    .wordless("Column")
    .bare()
    .quiet()
    .on_take(|_, _, _| {})
    .into_any_element()
}

fn dropdown_small(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .gap_2()
        .child(Key::new("allow", "Allow").small())
        .child(
            DropdownKey::new(
                "always",
                "Always …",
                [MenuItem::new("In this folder"), MenuItem::new("Everywhere")],
            )
            .small()
            .on_take(|_, _, _| {}),
        )
        .child(Key::new("deny", "Deny").small())
        .into_any_element()
}

fn split_key(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    SplitKey::new(
        "export",
        "Export",
        "More formats",
        [MenuItem::new("As MP3"), MenuItem::new("As FLAC")],
    )
    .primary()
    .on_click(|_, _| {})
    .on_take(|_, _, _| {})
    .into_any_element()
}

fn toolbar(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = Rc::new(ctx.set(|store, (index, on): (usize, bool)| store.styles[index] = on));
    // A style is on or off: pressed, it turns.
    let style = |index: usize, id: &'static str, name: &'static str, icon: IconName| {
        let (on, set) = (ctx.store.styles[index], Rc::clone(&set));
        let turn = move |_: &mut Window, cx: &mut App| set((index, !on), cx);
        Tool::new(id, name).icon(icon).pressed(on).on_run(turn)
    };
    Toolbar::new("tools", "Text tools")
        .tool(Tool::new("undo", "Undo").icon(IconName::Undo2).keys("⌘Z"))
        .tool(Tool::new("redo", "Redo").icon(IconName::Redo2).keys("⇧⌘Z"))
        .rule()
        .tool(style(0, "bold", "Bold", IconName::Bold))
        .tool(style(1, "italic", "Italic", IconName::Italic))
        .tool(style(2, "underline", "Underline", IconName::Underline))
        .rule()
        .tool(Tool::new("insert", "Insert").icon(IconName::Plus).menu(
            [
                MenuItem::new("Image"),
                MenuItem::new("Table"),
                MenuItem::new("Link"),
            ],
            |_, _, _| {},
        ))
        .into_any_element()
}

fn narrow_toolbar(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    // In a narrow room the tools from the end go into the menu behind the key for more.
    let tool =
        |id: &'static str, name: &'static str, icon: IconName| Tool::new(id, name).icon(icon);
    div()
        .w(grown(230.))
        .child(
            Toolbar::new("view-tools", "View")
                .tool(tool("back", "Back", IconName::ChevronLeft))
                .tool(tool("forward", "Forward", IconName::ChevronRight))
                .rule()
                .tool(tool("find", "Find", IconName::Search).keys("⌘F"))
                .tool(tool("copy", "Copy", IconName::Copy).keys("⌘C"))
                .tool(tool("share", "Share", IconName::ExternalLink))
                .tool(tool("settings", "Settings", IconName::Settings)),
        )
        .into_any_element()
}

fn labelled_toolbars(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    // The same tools with their names beside their signs, under them, and alone.
    let tools = |id: &'static str, labels: ToolLabels| {
        Toolbar::new(id, "Mail")
            .labels(labels)
            .tool(Tool::new("reply", "Reply").icon(IconName::Undo2))
            .tool(Tool::new("copy", "Copy").icon(IconName::Copy).keys("⌘C"))
            .rule()
            .tool(Tool::new("find", "Find").icon(IconName::Search).keys("⌘F"))
    };
    v_flex()
        .gap(grown(12.))
        .child(tools("beside", ToolLabels::Beside))
        .child(tools("under", ToolLabels::Under))
        .child(tools("words", ToolLabels::Words))
        .into_any_element()
}

fn tool_palette(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    // One tool is chosen — a mode —; choosing another moves it there.
    let choose = Rc::new(ctx.set(|store, pen: usize| store.pen = pen));
    let signs = [
        IconName::MousePointer2,
        IconName::Pencil,
        IconName::Eraser,
        IconName::Square,
    ];
    let palette = |id: &'static str, labels: ToolLabels, high: f32| {
        let mut tools = Toolbar::new(id, "Drawing").vertical().labels(labels);
        for (index, name) in ["Select", "Pen", "Eraser", "Shape"].into_iter().enumerate() {
            let (choose, chosen) = (Rc::clone(&choose), ctx.store.pen == index);
            let tool = Tool::new(name, name).icon(signs[index]).chosen(chosen);
            tools = tools.tool(tool.on_run(move |_, cx| choose(index, cx)));
        }
        div().h(grown(high)).child(tools)
    };
    // The last too low for all: its last tools go into the menu for more.
    h_flex()
        .items_start()
        .gap(grown(24.))
        .child(palette("signs", ToolLabels::Icons, 170.))
        .child(palette("named", ToolLabels::Beside, 170.))
        .child(palette("low", ToolLabels::Icons, 120.))
        .into_any_element()
}

fn toggles(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, (index, on): (usize, bool)| store.marks[index] = on);
    ToggleGroup::new(
        "marks",
        "View",
        [
            ToggleItem::word("Waves"),
            ToggleItem::word("Text"),
            ToggleItem::word("Pauses"),
        ],
    )
    .on(ctx.store.marks.clone())
    .on_toggle(move |index, on, _, cx| set((index, on), cx))
    .into_any_element()
}

fn hover_card(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    HoverCard::new(
        "ada",
        "About Ada Lovelace",
        Link::new("ada-link", "Ada Lovelace"),
        v_flex()
            .gap(grown(6.))
            .child("Ada Lovelace")
            .child("Wrote the first program in 1843."),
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
                "Change number",
                move |cx| super::set_count(&to_before, before, cx),
                move |cx| super::set_count(&to_after, after, cx),
            );
            undo::record(step.merges("count"), cx);
        }
    };
    let (back_name, again_name) = (undo::undo_name(cx), undo::redo_name(cx));
    h_flex()
        .gap(grown(8.))
        .child(Key::new("less", "−").on_click(change(-1)))
        .child(div().w(grown(32.)).child(ctx.store.count.to_string()))
        .child(Key::new("more", "+").on_click(change(1)))
        .child(
            Key::new(
                "undo",
                format!("Undo: {}", back_name.clone().unwrap_or_default()),
            )
            .disabled(back_name.is_none())
            .on_click(|_, _, cx| {
                undo::undo(cx);
            }),
        )
        .child(
            Key::new(
                "redo",
                format!("Redo: {}", again_name.clone().unwrap_or_default()),
            )
            .disabled(again_name.is_none())
            .on_click(|_, _, cx| {
                undo::redo(cx);
            }),
        )
        .into_any_element()
}
