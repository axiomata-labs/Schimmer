//! What lies over the page, and what opens: popover, dialog, toast, context menu, disclosures, the tooltip, a split.

use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use schimmer::parts::{
    Accordion, ContextMenu, Dialog, Disclosure, Key, MenuItem, Popover, Split, TextField, Tip,
    Toast, grown, show_toast, tip,
};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Overlays",
        icon: IconName::Copy,
        lead: "What lies over the page and what opens.",
        source: include_str!("layers.rs"),
        entries: vec![
            Entry {
                title: "Popover and dialog",
                about: "A sheet at a key; a dialog in the middle over a dimmed page.",
                states: vec![
                    state!("Popover", popover),
                    state!("Dialog", dialog),
                    state!("Dialog with a field", naming),
                ],
            },
            Entry {
                title: "Toast",
                about: "A short sentence at the top that goes by itself; with a key if wanted. One with a name takes \
                        the place of the last of that name and stays its full time again.",
                states: vec![
                    state!("Toast", toast),
                    state!("In place of the last", toast_named),
                ],
            },
            Entry {
                title: "Context menu",
                about: "A right click (or ⇧F10) on a surface opens what can be done with it.",
                states: vec![state!("Context menu", context_menu)],
            },
            Entry {
                title: "Disclosure",
                about: "A title that shows more; several in a stack, of which one is open.",
                states: vec![state!("Single", disclosure), state!("Stack", accordion)],
            },
            Entry {
                title: "Tooltip",
                about: "A small sheet that names what the pointer rests on, with keys if wanted.",
                states: vec![
                    state!("Tooltip", tooltip),
                    state!("Long words", tooltip_long),
                ],
            },
            Entry {
                title: "Split",
                about: "Two areas with a seam between them, dragged or moved with the arrow keys.",
                states: vec![state!("Split", split)],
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
        "More about the voice",
        Key::new("popover-key", "More").on_click(move |_, _, cx| open(!shown, cx)),
        v_flex()
            .gap(grown(6.))
            .child("Aurora")
            .child("German, 3 sentences"),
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
            Key::new("dialog-key", "Delete voice …")
                .grave()
                .on_click(move |_, _, cx| open((), cx)),
        )
        .child(
            Dialog::new("dialog", "Delete voice?")
                .body("Aurora and her sentences are gone for good.")
                .key(Key::new("dialog-keep", "Keep").on_click(move |_, _, cx| keep((), cx)))
                .key(
                    Key::new("dialog-delete", "Delete")
                        .primary()
                        .grave()
                        .on_click(|_, _, _| {}),
                )
                .open(ctx.store.dialog)
                .on_close(move |_, cx| close((), cx)),
        )
        .into_any_element()
}

fn naming(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let ask = ctx.set(|store, open| store.naming = open);
    let (open, keep, close) = (ask.clone(), ask.clone(), ask);
    let name = &ctx.store.project;
    div()
        .child(Key::new("naming-key", "Rename …").on_click(move |_, _, cx| open(true, cx)))
        .child(
            Dialog::new("naming", "Rename project")
                .body(TextField::new(name).name("Name"))
                .focus_into(name.focus_handle(cx))
                .key(
                    Key::new("naming-done", "Rename")
                        .primary()
                        .on_click(move |_, _, cx| keep(false, cx)),
                )
                .open(ctx.store.naming)
                .on_close(move |_, cx| close(false, cx)),
        )
        .into_any_element()
}

fn toast(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("toast-key", "Show toast")
        .on_click(|_, _, cx| show_toast(Toast::new("Saved.", "Close toast"), cx))
        .into_any_element()
}

fn toast_named(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .gap(grown(8.))
        .children(["Compact", "Roomy"].map(|density| {
            Key::new(density, density).on_click(move |_, _, cx| {
                let said = format!("The list is {} now.", density.to_lowercase());
                show_toast(Toast::new(said, "Close toast").named("density"), cx);
            })
        }))
        .into_any_element()
}

fn context_menu(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    ContextMenu::new(
        "context",
        div()
            .p(grown(18.))
            .rounded(grown(14.))
            .border_1()
            .child("Right-click here"),
        [
            MenuItem::new("Rename").icon(IconName::Copy),
            MenuItem::new("Duplicate"),
            MenuItem::new("Delete").grave(),
        ],
    )
    .on_take(|_, _, _| {})
    .into_any_element()
}

fn disclosure(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, open| store.disclosure = open);
    Disclosure::new(
        "disclosure",
        "More settings",
        div().child("Tempo, pitch, pauses."),
    )
    .open(ctx.store.disclosure)
    .on_toggle(move |open, _, cx| set(*open, cx))
    .into_any_element()
}

fn accordion(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, open| store.section = open);
    Accordion::new("accordion")
        .section("Voice", div().child("Name and language."))
        .section("Sound", div().child("Tempo and pitch."))
        .open(ctx.store.section)
        .on_open(move |open, _, cx| set(open, cx))
        .into_any_element()
}

fn tooltip(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .id("tooltip-anchor")
        .child(Key::new("tooltip-key", "Point at me").on_click(|_, _, _| {}))
        .tooltip(|window, cx| {
            Tip::new("Searches all voices")
                .keys("cmd-f")
                .build(window, cx)
        })
        .into_any_element()
}

fn tooltip_long(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .id("tooltip-long-anchor")
        .child(Key::new("tooltip-long-key", "Point at me").on_click(|_, _, _| {}))
        // Its lines are kept, and one too wide for it wraps.
        .tooltip(tip(
            "First question\nYesterday at 15:00, answered in four seconds, with two files read on the way",
        ))
        .into_any_element()
}

fn split(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(480.))
        .h(grown(140.))
        .child(Split::new(
            "split",
            "Width of the list",
            div().p(grown(12.)).child("List"),
            div().p(grown(12.)).child("Details"),
        ))
        .into_any_element()
}
