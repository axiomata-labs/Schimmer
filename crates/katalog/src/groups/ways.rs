//! Structure and ways.

use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::*;
use schimmer::parts::{Breadcrumb, LongList, Pagination, Stepper, Tree, TreeItem};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Wege",
        icon: IconName::Map,
        lead: "Wo man ist, und wie es weitergeht.",
        source: include_str!("ways.rs"),
        entries: vec![
            Entry {
                title: "Brotkrumen",
                about: "Der Weg von oben bis zur Seite; jeder Schritt ein Link zurück.",
                states: vec![state!("Pfad", breadcrumb)],
            },
            Entry {
                title: "Seiten",
                about: "Die gezeigte Seite einer langen Liste, ihre Nachbarn, die erste und die letzte.",
                states: vec![state!("Seiten", pagination)],
            },
            Entry {
                title: "Schritte",
                about: "Die Schritte einer Aufgabe; erledigte sind ein Weg zurück.",
                states: vec![state!("Schritte", stepper)],
            },
            Entry {
                title: "Baum",
                about: "Zeilen, die Zeilen halten; → öffnet, ← schließt, Enter wählt.",
                states: vec![state!("Baum", tree)],
            },
            Entry {
                title: "Lange Liste",
                about: "Tausende Zeilen gleicher Höhe; gezeichnet wird nur, was zu sehen ist.",
                states: vec![state!("10 000 Zeilen", long_list)],
            },
        ],
    }
}

fn breadcrumb(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Breadcrumb::new("crumbs", "Pfad", ["Projekte", "Alpha", "Notizen"])
        .on_pick(|_, _, _| {})
        .into_any_element()
}

fn pagination(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, page| store.page = page);
    Pagination::new("pages", "Seiten", 20, "Vorige Seite", "Nächste Seite")
        .shown(ctx.store.page)
        .page_name(|page| format!("Seite {page}").into())
        .on_pick(move |page, _, cx| set(page, cx))
        .into_any_element()
}

fn stepper(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, step| store.step = step);
    Stepper::new(
        "steps",
        "Schritte",
        ["Stimme", "Sätze", "Aufnahme", "Fertig"],
    )
    .at(ctx.store.step)
    .on_pick(move |step, _, cx| set(step, cx))
    .into_any_element()
}

fn tree(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, path: Vec<usize>| store.folder = Some(path));
    div()
        .w(px(300.))
        .child(
            Tree::new(
                "folders",
                "Ordner",
                [
                    TreeItem::new("Projekte").icon(IconName::Folder).children([
                        TreeItem::new("Alpha").icon(IconName::Folder),
                        TreeItem::new("Beta").icon(IconName::Folder),
                    ]),
                    TreeItem::new("Liesmich.md").icon(IconName::File),
                ],
            )
            .chosen(ctx.store.folder.clone())
            .on_pick(move |path, _, cx| set(path.to_vec(), cx)),
        )
        .into_any_element()
}

fn long_list(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, row| store.list_row = Some(row));
    div()
        .w(px(320.))
        .child(
            LongList::new("rows", "Stimmen", 10_000, |index, _, _| {
                h_flex()
                    .w_full()
                    .justify_between()
                    .child(format!("Stimme {}", index + 1))
                    .child(format!("{} s", index % 60))
                    .into_any_element()
            })
            .height(200.)
            .chosen(ctx.store.list_row)
            .on_pick(move |row, _, cx| set(row, cx)),
        )
        .into_any_element()
}
