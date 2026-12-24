//! Structure and ways.

use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use schimmer::parts::{
    Badge, Breadcrumb, EmptyState, Key, LongList, MenuItem, Pagination, ScrollArea, SearchField,
    Shelf, ShelfMark, ShelfRow, ShelfWords, StepState, Stepper, Tree, TreeItem, TreeMove, grown,
    hits_in, words,
};
use schimmer::shell::Palette;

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
                title: "Shelf",
                about: "What stands beside a page and leads through it: the row shown lies on it as a card. \
                        Rows hold rows, a right click or ⇧F10 opens a row's menu, a closed row shows the sign in it \
                        that wants the reader most, and only those in sight are drawn. In a window it is a slab \
                        that folds, and a drawer where there is no room (Windows, Folding slab).",
                states: vec![
                    state!("Settings", shelf_settings),
                    state!("Conversations", shelf_talks),
                    state!("Side by side", shelf_beside),
                    state!("Searched", shelf_searched),
                    state!("Files", shelf_files),
                    state!("5,000 rows", shelf_many),
                    state!("Dragged off", shelf_dragged),
                    state!("Nothing yet", shelf_empty),
                ],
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

fn shelf_settings(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let set = ctx.set(|store, key| store.shelf_part = key);
    let shelf = Shelf::new("settings-shelf", "Settings")
        .rows([
            ShelfRow::new("general", "General")
                .icon(IconName::Settings2)
                .about("Language, start"),
            ShelfRow::new("looks", "Appearance")
                .icon(IconName::Palette)
                .about("Colours, typeface, size"),
            ShelfRow::new("hints", "Notifications")
                .icon(IconName::Bell)
                .about("Off until eight"),
        ])
        .group(
            "Assistant",
            [
                ShelfRow::new("models", "Models")
                    .icon(IconName::Cpu)
                    .about("Two of them loaded")
                    .live("answering"),
                ShelfRow::new("servers", "Servers")
                    .icon(IconName::Globe)
                    .about("None yet"),
            ],
        )
        .chosen(Some(ctx.store.shelf_part.clone()))
        .on_pick(move |key, _, cx| set(key.clone(), cx));
    beside_a_page(shelf, cx)
}

fn shelf_talks(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let set = ctx.set(|store, key| store.shelf_talk = key);
    let opens = ctx.set(|store, (key, open): (SharedString, bool)| {
        if open {
            store.shelf_closed.remove(&key);
        } else {
            store.shelf_closed.insert(key);
        }
    });
    let said = ctx.set(|store, said: String| store.shelf_said = said.into());
    let open = |key: &str| !ctx.store.shelf_closed.contains(key);
    let talk = |key: &'static str, name: &'static str, state: StepState| {
        let (keeps, does) = (said.clone(), said.clone());
        ShelfRow::new(key, name)
            .state(state)
            .key(IconName::Inbox, "Archive", move |_, cx| {
                keeps(format!("Archived: {name}"), cx);
            })
            .menu(
                [
                    MenuItem::new("Rename"),
                    MenuItem::new("Archive"),
                    MenuItem::new("Delete").grave(),
                ],
                move |item, _, cx| {
                    let did = ["Rename", "Archive", "Delete"][item];
                    does(format!("{did}: {name}"), cx);
                },
            )
    };
    let today = [
        talk("notes", "Release notes", StepState::Running)
            .about("writing the summary")
            .note("2 m"),
        talk("tests", "Slow tests", StepState::Failed)
            .about("three of them time out")
            .note("1 h"),
        talk("shelf", "A shelf for the page", StepState::Waiting)
            .about("asks for a name")
            .note("3 h"),
    ];
    let older = [
        talk("grid", "Grid by the slab's width", StepState::Done).note("Mon"),
        talk("glass", "Glass on Linux", StepState::Refused).note("Sun"),
    ];
    let shelf = Shelf::new("talks-shelf", "Projects")
        .note("2")
        .key(Key::icon_only("new-talk", IconName::Plus, "New conversation").quiet())
        .rows([
            ShelfRow::new("studio", "Studio")
                .note("5")
                .rows([
                    ShelfRow::group("today", "Today", today).open(open("today")),
                    ShelfRow::group("older", "This week", older).open(open("older")),
                ])
                .open(open("studio")),
            ShelfRow::new("radio", "Radio play")
                .note("1")
                .rows([talk("scene", "Scene four", StepState::Done).note("Fri")])
                .open(open("radio")),
        ])
        .chosen(Some(ctx.store.shelf_talk.clone()))
        // One goes on writing in the field of the conversation shown.
        .leaves_focus()
        .on_open(move |key, open, _, cx| opens((key.clone(), open), cx))
        .on_pick(move |key, _, cx| set(key.clone(), cx));
    h_flex()
        .items_start()
        .gap(grown(24.))
        .child(beside_a_page(shelf, cx))
        .child(words("talks-said", ctx.store.shelf_said.clone()))
        .into_any_element()
}

fn shelf_beside(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let set = ctx.set(|store, key| store.shelf_talk = key);
    let opens = ctx.set(|store, (key, open): (SharedString, bool)| {
        if open {
            store.shelf_closed.remove(&key);
        } else {
            store.shelf_closed.insert(key);
        }
    });
    let said = ctx.set(|store, said: String| store.shelf_said = said.into());
    let open = |key: &str| !ctx.store.shelf_closed.contains(key);
    // The name has all the room, and ends before the key only while the pointer or the ring is on the row.
    let talk = |key: &'static str, name: &'static str| {
        let said = said.clone();
        let archives = move |cx: &mut App| said(format!("Archived: {name}"), cx);
        let takes = archives.clone();
        ShelfRow::new(key, name)
            .key(IconName::Inbox, "Archive", move |_, cx| archives(cx))
            .menu([MenuItem::new("Archive")], move |_, _, cx| takes(cx))
    };
    let today = [
        talk("tests", "Find out why the tests are slow")
            .mark(ShelfMark::Working, "working")
            .line([ShelfWords::new("now")]),
        talk("notes", "Release notes")
            .mark(ShelfMark::Serving, "a command is running")
            .line([
                ShelfWords::new("12 min"),
                ShelfWords::new("release/0.5").icon(IconName::GitBranch),
            ])
            .line([ShelfWords::new("open in the terminal")]),
        talk("grid", "Grid by the slab's width")
            .mark(ShelfMark::Failed, "failed")
            .line([ShelfWords::new("1 h")]),
        talk("names", "Better names").line([ShelfWords::new("3 h")]),
    ];
    let week = [
        talk("nightly", "Nightly builds")
            .mark(ShelfMark::Resting, "rests until the next round")
            .line([ShelfWords::new("Mon")]),
        talk("glass", "Glass on Linux")
            .mark(ShelfMark::Waiting, "waits for you")
            .line([ShelfWords::new("Sun")]),
    ];
    let before = [talk("rows", "Rows that say more")
        .mark(ShelfMark::Done, "done")
        .line([ShelfWords::new("Nov 30")])];
    let shelf = Shelf::new("beside-shelf", "Sessions")
        .rows([
            ShelfRow::group("today", "Today", today)
                .note("4")
                .open(open("today")),
            // Closed, it shows that one in it waits.
            ShelfRow::group("week", "This week", week)
                .note("2")
                .open(open("week")),
            ShelfRow::group("before", "Before", before)
                .note("1")
                .open(open("before")),
        ])
        .chosen(Some(ctx.store.shelf_talk.clone()))
        // Two more stand beside the one shown.
        .beside(["notes", "names"])
        .on_open(move |key, open, _, cx| opens((key.clone(), open), cx))
        .on_pick(move |key, _, cx| set(key.clone(), cx));
    h_flex()
        .items_start()
        .gap(grown(24.))
        .child(beside_a_page(shelf, cx))
        .child(words("beside-said", ctx.store.shelf_said.clone()))
        .into_any_element()
}

fn shelf_searched(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    const TALKS: [(&str, &str, &str); 4] = [
        (
            "retry",
            "Downloads that stop",
            "… so the retry waits twice as long each time, and gives up after the fifth …",
        ),
        (
            "queue",
            "A queue for the uploads",
            "… one that failed goes to the end of the queue; a retry by hand comes first …",
        ),
        (
            "words",
            "Words for what went wrong",
            "… \"Retry\" on the key, and under it what happened, in one sentence …",
        ),
        (
            "tests",
            "Slow tests",
            "… three of them wait for a clock on the wall …",
        ),
    ];
    let set = ctx.set(|store, key| store.shelf_talk = key);
    let lead = ctx.set(|store, key: SharedString| store.shelf_led = Some(key));
    let sought = ctx.store.shelf_sought.read(cx).value();
    let found: Vec<_> = TALKS
        .iter()
        .map(|talk| (talk, hits_in(talk.2, &sought)))
        .filter(|(_, hits)| sought.is_empty() || !hits.is_empty())
        .collect();
    let keys: Vec<SharedString> = found.iter().map(|((key, ..), _)| (*key).into()).collect();
    // The ring stays on its row as long as that is found, and begins on the first.
    let searches = !sought.is_empty();
    let led = ctx.store.shelf_led.clone();
    let led = led
        .filter(|led| keys.contains(led))
        .or_else(|| keys.first().cloned())
        .filter(|_| searches);
    let rows = found.into_iter().map(|((key, name, text), hits)| {
        ShelfRow::new(*key, *name).when(searches, |row| {
            row.passage(ShelfWords::new(*text).lit(hits), 2)
        })
    });
    let (taken, at) = (set.clone(), led.clone());
    let shelf = Shelf::new("searched-shelf", "Sessions")
        .fixed(
            // The field is written in all the while: ↑, ↓ and the Page keys move the ring, Enter shows its row.
            div()
                .on_key_down(move |event, _, cx| {
                    // Where nothing is sought there is no ring.
                    let Some(at) = &at else {
                        return;
                    };
                    if let Some(to) = Shelf::ring_after(&keys, Some(at), &event.keystroke) {
                        lead(to, cx);
                    } else if event.keystroke.key == "enter" {
                        taken(at.clone(), cx);
                    } else {
                        return;
                    }
                    cx.stop_propagation();
                })
                .child(SearchField::new(&ctx.store.shelf_sought, "Search sessions")),
        )
        .rows(rows)
        .chosen(Some(ctx.store.shelf_talk.clone()))
        .ringed(led)
        .on_pick(move |key, _, cx| set(key.clone(), cx));
    beside_a_page(shelf, cx)
}

fn shelf_files(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let set = ctx.set(|store, path: Vec<usize>| store.folder = Some(path));
    let tree = Tree::new("shelf-tree", "Files", tree_items(&ctx.store.files))
        .chosen(ctx.store.folder.clone())
        .on_pick(move |path, _, cx| set(path.to_vec(), cx));
    let shelf = Shelf::new("files-shelf", "Files")
        .fixed(SearchField::new(&ctx.store.search, "Search files"))
        // The app's own in place of the rows: the chosen row of a tree lies on a card here, too.
        .content(ScrollArea::new("files-area", "Files", tree));
    beside_a_page(shelf, cx)
}

fn shelf_many(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let set = ctx.set(|store, key| store.shelf_row = key);
    let rows = (0..5_000).map(|index| {
        let row = ShelfRow::new(index.to_string(), format!("Take {index}"));
        match index % 4 {
            0 => row.about("with the second voice"),
            1 => row.end(Badge::new("new")),
            _ => row,
        }
    });
    let shelf = Shelf::new("many-shelf", "Takes")
        .note("5,000")
        .rows(rows)
        .chosen(Some(ctx.store.shelf_row.clone()))
        .on_pick(move |key, _, cx| set(key.clone(), cx));
    beside_a_page(shelf, cx)
}

fn shelf_dragged(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    /// What a row carries: what takes it knows it by its type, and it draws itself on its way.
    #[derive(Clone)]
    struct Take(SharedString);

    impl Render for Take {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            Badge::new(self.0.clone())
        }
    }

    let dropped = ctx.set(|store, name| store.shelf_dropped = Some(name));
    let rows = ["Opening", "Second voice", "Applause"].map(|name| {
        ShelfRow::new(name, name)
            .icon(IconName::Mic)
            .carries(Take(name.into()))
    });
    let palette = Palette::of(cx);
    let into = match &ctx.store.shelf_dropped {
        Some(name) => format!("Put in: {name}"),
        None => "Drag a take here".into(),
    };
    h_flex()
        .items_start()
        .gap(grown(24.))
        .child(beside_a_page(
            Shelf::new("drag-shelf", "Takes").rows(rows),
            cx,
        ))
        .child(
            div()
                .id("takes-well")
                .p(grown(24.))
                .rounded(grown(18.))
                .bg(palette.well)
                .text_color(palette.quiet)
                .drag_over::<Take>(move |well, _, _, _| well.text_color(palette.ink))
                .on_drop::<Take>(move |take, _, cx| dropped(take.0.clone(), cx))
                .child(into),
        )
        .into_any_element()
}

fn shelf_empty(_: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let shelf = Shelf::new("empty-shelf", "Projects")
        .key(Key::icon_only("first-project", IconName::Plus, "New project").quiet())
        .empty(
            EmptyState::new(IconName::Folder, "No projects yet.").lead("A folder makes the first."),
        );
    beside_a_page(shelf, cx)
}

/// `shelf` on the ground it has in a window, where its slab is `shelf.slab(cx)`.
fn beside_a_page(shelf: Shelf, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .w(grown(268.))
        .h(grown(420.))
        .p(grown(24.))
        .rounded(grown(18.))
        .bg(Palette::of(cx).deep_slab())
        .child(shelf)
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
