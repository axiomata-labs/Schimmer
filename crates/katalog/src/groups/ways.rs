//! Structure and ways.

use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::*;
use schimmer::parts::{
    Breadcrumb, LongList, Pagination, Stepper, Tree, TreeItem, TreeMove, grown, words,
};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Navigation",
        icon: IconName::Map,
        lead: "Where one is, and how it goes on.",
        source: include_str!("ways.rs"),
        entries: vec![
            Entry {
                title: "Breadcrumbs",
                about: "The way from the top down to the page; each step a link back.",
                states: vec![state!("Path", breadcrumb)],
            },
            Entry {
                title: "Pagination",
                about: "The shown page of a long list, its neighbours, the first and the last.",
                states: vec![state!("Pages", pagination)],
            },
            Entry {
                title: "Steps",
                about: "The steps of a task; done ones are a way back.",
                states: vec![state!("Steps", stepper)],
            },
            Entry {
                title: "Tree",
                about: "Rows that hold rows; → opens, ← closes, Enter chooses. Dragging moves a row \
                        before, into or after another; ⌥ and the arrow keys do too.",
                states: vec![state!("Tree", tree), state!("Read as it opens", tree_read)],
            },
            Entry {
                title: "Long list",
                about: "Thousands of rows of equal height; only what can be seen is drawn.",
                states: vec![state!("10,000 rows", long_list)],
            },
        ],
    }
}

fn breadcrumb(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Breadcrumb::new("crumbs", "Path", ["Projects", "Alpha", "Notes"])
        .on_pick(|_, _, _| {})
        .into_any_element()
}

fn pagination(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, page| store.page = page);
    Pagination::new("pages", "Pages", 20, "Previous page", "Next page")
        .shown(ctx.store.page)
        .page_name(|page| format!("Page {page}").into())
        .on_pick(move |page, _, cx| set(page, cx))
        .into_any_element()
}

fn stepper(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, step| store.step = step);
    Stepper::new(
        "steps",
        "Steps",
        ["Voice", "Sentences", "Recording", "Done"],
    )
    .at(ctx.store.step)
    .on_pick(move |step, _, cx| set(step, cx))
    .into_any_element()
}

fn tree(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, path: Vec<usize>| store.folder = Some(path));
    let moved = ctx.set(|store, to: TreeMove| {
        let node = super::take(&mut store.files, &to.from);
        super::put(&mut store.files, &to.to, node);
        store.folder = Some(to.to);
    });
    div()
        .w(grown(300.))
        .child(
            Tree::new("folders", "Folders", tree_items(&ctx.store.files))
                .chosen(ctx.store.folder.clone())
                .on_pick(move |path, _, cx| set(path.to_vec(), cx))
                .on_move(move |to, _, cx| moved(to.clone(), cx)),
        )
        .into_any_element()
}

fn tree_read(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    // Entries are read once a folder opens (`on_open`):
    // `src` is still reading, a .gitignore sets `target` aside.
    let folder = |name: &'static str| {
        TreeItem::new(name)
            .key(name)
            .icon(IconName::Folder)
            .branch()
    };
    div()
        .w(grown(300.))
        .child(
            Tree::new(
                "read-folders",
                "Folders",
                [
                    folder("src"),
                    folder("docs"),
                    folder("target").faint(),
                    TreeItem::new("Cargo.toml")
                        .key("Cargo.toml")
                        .icon(IconName::File)
                        .leaf(),
                ],
            )
            .open_at_start([vec![0]])
            .on_open(|_, _, _, _| {}),
        )
        .into_any_element()
}

/// The tree's rows from the sample's files: a folder's sign, or a file's — a leaf, which nothing goes into.
fn tree_items(nodes: &[super::Node]) -> Vec<TreeItem> {
    nodes
        .iter()
        .map(|node| {
            let item = TreeItem::new(node.name)
                .key(node.name)
                .children(tree_items(&node.children));
            if node.folder {
                item.icon(IconName::Folder)
            } else {
                item.icon(IconName::File).leaf()
            }
        })
        .collect()
}

fn long_list(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, row| store.list_row = Some(row));
    div()
        .w(grown(320.))
        .child(
            LongList::new("rows", "Voices", 10_000, |index, _, _| {
                h_flex()
                    .w_full()
                    .justify_between()
                    .child(words("name", format!("Voice {}", index + 1)))
                    .child(words("length", format!("{} s", index % 60)))
                    .into_any_element()
            })
            .height(200.)
            .chosen(ctx.store.list_row)
            .on_pick(move |row, _, cx| set(row, cx)),
        )
        .into_any_element()
}
