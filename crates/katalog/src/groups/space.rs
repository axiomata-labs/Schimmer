//! Room and colour: a scroll area, a dock, things dragged into another order, a frame of a fixed shape, a colour
//! picker.

use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;
use schimmer::parts::{
    Alive, AspectRatio, Badge, BadgeTone, ColorField, ColorNames, ColorPicker, Dock, DockArea,
    DockTab, ImageCrop, LaneMove, MenuItem, PaneDrop, PaneGroup, PaneNode, PaneSide, PaneSplit,
    PaneTab, PaneTarget, Panes, Plane, ScrollArea, SortBoard, SortItem, SortLane, SortMove,
    SplitWay, grown,
};

use schimmer::grid::Columns;
use schimmer::parts::Card;
use schimmer::shell::Palette;

use super::tree::Pane;
use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Space and colour",
        icon: IconName::PanelLeft,
        lead: "Areas that scroll and drag, and colours.",
        source: include_str!("space.rs"),
        entries: vec![
            Entry {
                title: "Scroll area",
                about: "Scrolls with Schimmer's own bar; one stop for the Tab key, ↑ ↓ scroll.",
                states: vec![state!("Area", scroll_area)],
            },
            Entry {
                title: "Plane",
                about: "Two fingers move, pinching or ⌘ with the wheel zooms, the middle button or \
                        Space with dragging pans; a frame over the free ground chooses, with ⇧ adds. \
                        + − 0 and the arrows when it has the focus.",
                states: vec![state!("Plane", plane)],
            },
            Entry {
                title: "Columns that fill up",
                about: "Cards fill each column from the top: no hole is left beside a short card. As many \
                        columns as fit its own width.",
                states: vec![state!("Columns", columns)],
            },
            Entry {
                title: "Dock",
                about: "Areas with tabs side by side; a tab moves by dragging or with ⌥← ⌥→.",
                states: vec![state!("Dock", dock)],
            },
            Entry {
                title: "Panes",
                about: "A studio's views as a tree: splits across and down with seams that move, groups of \
                        tabs in them. Drag a tab onto a group's edge to split it, into its middle or its row to \
                        join it; a double click on a row's free end opens a new tab, a right click the tab's \
                        menu. ← → choose a tab, a seam moves with the arrows.",
                states: vec![
                    state!("Studio", panes),
                    state!("One group", panes_one),
                    state!("Side by side", panes_two),
                    state!("Dragged to an edge", panes_dragged),
                    state!("A full row", panes_full),
                    state!("At work", panes_alive),
                ],
            },
            Entry {
                title: "Drag and drop",
                about: "Dragging reorders, a line shows where to; Space picks up, ↑ ↓ ← → carry, \
                        Space drops, Esc puts back. On the wide board a card follows the pointer whole; Done takes \
                        only what was in review, an idea goes only to Open — the lanes that refuse it fade; a \
                        lane moves by its head, or with ⌥← ⌥→.",
                states: vec![
                    state!("List", sort_list),
                    state!("Board", sort_board),
                    state!("Wide board", wide_board),
                ],
            },
            Entry {
                title: "Crop a picture",
                about: "Drag corners and edges, move the frame; ← → ↑ ↓ move it, with ⇧ further, \
                        with ⌥ it grows and shrinks. With a fixed shape, at the corners only.",
                states: vec![state!("Free", crop), state!("Square", crop_square)],
            },
            Entry {
                title: "Aspect ratio",
                about: "What it holds keeps its shape, however wide it stands.",
                states: vec![state!("16 : 9", aspect)],
            },
            Entry {
                title: "Colour picker",
                about: "Area, hue, opacity, hex and presets; a colour field opens the picker.",
                states: vec![
                    state!("Picker", color_picker),
                    state!("Colour field", color_field),
                ],
            },
        ],
    }
}

fn scroll_area(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let lines = v_flex()
        .gap(grown(6.))
        .children((1..=30).map(|line| div().child(format!("Line {line}"))));
    div()
        .w(grown(260.))
        .child(ScrollArea::new("lines", "Lines", lines).height(160.))
        .into_any_element()
}

fn dock(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let pick = ctx.set(|store, (area, tab): (usize, usize)| store.dock[area].1 = tab);
    let shift = ctx.set(|store, (from, tab, to): (usize, usize, usize)| {
        if from >= store.dock.len() || to >= store.dock.len() || tab >= store.dock[from].0.len() {
            return;
        }
        let title = store.dock[from].0.remove(tab);
        let (tabs, chosen) = &mut store.dock[from];
        if tab < *chosen {
            *chosen -= 1;
        }
        *chosen = (*chosen).min(tabs.len().saturating_sub(1));
        store.dock[to].0.push(title);
        store.dock[to].1 = store.dock[to].0.len() - 1;
    });
    let mut dock = Dock::new("dock", "Workspace", "Width")
        .on_pick(move |area, tab, _, cx| pick((area, tab), cx))
        .on_move(move |from, tab, to, _, cx| shift((from, tab, to), cx));
    for (place, (tabs, chosen)) in ctx.store.dock.iter().enumerate() {
        let name = ["Left", "Middle", "Right"][place % 3];
        let area = DockArea::new(
            name,
            tabs.iter()
                .map(|title| DockTab::new(*title, *title, div().child(*title))),
        );
        dock = dock.area(area.chosen(*chosen));
    }
    div()
        .w(grown(560.))
        .h(grown(180.))
        .child(dock)
        .into_any_element()
}

/// How large the panes sample stands, px.
const PANES: (f32, f32) = (560., 300.);
/// How wide the sample of a full row stands, px: too narrow for its tabs.
const FULL_ROW: f32 = 360.;

/// The studio the panes sample opens with: code at the left, a terminal above a diff and a flow at the right.
pub fn studio() -> Pane {
    Pane::split(
        "studio",
        SplitWay::Across,
        vec![
            Pane::group("code", &["main.rs", "lib.rs"]),
            Pane::split(
                "side",
                SplitWay::Down,
                vec![
                    Pane::group("run", &["Terminal"]),
                    Pane::group("review", &["Diff", "Flow"]),
                ],
            ),
        ],
    )
}

/// A tab of the sample: its sign by its kind; `lib.rs` is not saved, the terminal is at work.
fn pane_tab(title: &SharedString) -> PaneTab {
    let icon = match title.as_ref() {
        "Terminal" => IconName::SquareTerminal,
        "Diff" => IconName::FileText,
        "Flow" => IconName::Network,
        "Agent" => IconName::Bot,
        _ => IconName::File,
    };
    PaneTab::new(title.clone(), title.clone())
        .icon(icon)
        .unsaved(title == "lib.rs")
        .alive(title == "Terminal" || title == "Agent")
}

/// The part's tree from the sample's: each pane shows its chosen tab's name, an empty one what to do.
fn pane_node(pane: &Pane, palette: &Palette) -> PaneNode {
    match pane {
        Pane::Split {
            id,
            way,
            children,
            shares,
        } => PaneSplit::new(
            id.clone(),
            *way,
            children.iter().map(|child| pane_node(child, palette)),
        )
        .fractions(shares.iter().copied())
        .into(),
        Pane::Group { id, tabs, active } => {
            let shown = tabs
                .get(*active)
                .cloned()
                .unwrap_or_else(|| "Nothing open — double-click the row of tabs".into());
            PaneGroup::new(id.clone(), tabs.iter().map(pane_tab))
                .active(shown.clone())
                .body(
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .text_color(palette.quiet)
                        .child(shown),
                )
                .into()
        }
    }
}

fn panes(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let pick = ctx.set(|store, (group, tab): (SharedString, SharedString)| {
        store.panes.pick(&group, &tab);
    });
    let close = ctx.set(|store, (group, tab): (SharedString, SharedString)| {
        store.panes.close(&group, &tab);
    });
    let moved = ctx.set(|store, change: schimmer::parts::PaneMove| {
        if let Some(landed) = store.panes.moved(&change, &mut store.panes_made) {
            store.panes_focus = landed;
        }
    });
    let resized = ctx.set(|store, (split, shares): (SharedString, Vec<f32>)| {
        store.panes.resize(&split, &shares);
    });
    let focus = ctx.set(|store, group: SharedString| store.panes_focus = group.to_string());
    let opened = ctx.set(|store, group: SharedString| {
        store.panes_made += 1;
        let to = PaneDrop {
            target: PaneTarget::Group(group),
            side: PaneSide::Center,
            index: None,
        };
        store
            .panes
            .open(format!("Untitled {}", store.panes_made).into(), &to);
    });
    let menu = ctx.set(
        |store, (group, tab, item): (SharedString, SharedString, usize)| {
            let side = match item {
                0 => return store.panes.close(&group, &tab),
                1 => return store.panes.close_others(&group, &tab),
                2 => PaneSide::Right,
                _ => PaneSide::Bottom,
            };
            let change = schimmer::parts::PaneMove {
                tab,
                from: group.clone(),
                to: PaneDrop {
                    target: PaneTarget::Group(group),
                    side,
                    index: None,
                },
            };
            if let Some(landed) = store.panes.moved(&change, &mut store.panes_made) {
                store.panes_focus = landed;
            }
        },
    );
    let panes = Panes::new("panes", pane_node(&ctx.store.panes, &Palette::of(cx)))
        .focused(ctx.store.panes_focus.clone())
        .on_pick(move |group, tab, _, cx| pick((group.clone(), tab.clone()), cx))
        .on_close(move |group, tab, _, cx| close((group.clone(), tab.clone()), cx))
        .on_move(move |change, _, cx| moved(change.clone(), cx))
        .on_resize(move |split, shares, _, cx| resized((split.clone(), shares.to_vec()), cx))
        .on_focus(move |group, _, cx| focus(group.clone(), cx))
        .on_new(move |group, _, cx| opened(group.clone(), cx))
        .tab_menu(
            |_, _| {
                vec![
                    MenuItem::new("Close"),
                    MenuItem::new("Close others"),
                    MenuItem::new("Split right"),
                    MenuItem::new("Split down"),
                ]
            },
            move |group, tab, item, _, cx| menu((group.clone(), tab.clone(), item), cx),
        );
    div()
        .w(grown(PANES.0))
        .h(grown(PANES.1))
        .child(panes)
        .into_any_element()
}

fn panes_one(_: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let one = Pane::group("code", &["main.rs", "lib.rs", "Diff"]);
    div()
        .w(grown(PANES.0))
        .h(grown(PANES.1 / 2.))
        .child(
            Panes::new("panes-one", pane_node(&one, &Palette::of(cx)))
                .focused("code")
                .on_close(|_, _, _, _| {}),
        )
        .into_any_element()
}

fn panes_two(_: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let two = Pane::split(
        "two",
        SplitWay::Across,
        vec![
            Pane::group("code", &["main.rs", "lib.rs"]),
            Pane::group("review", &["Diff", "Flow"]),
        ],
    );
    div()
        .w(grown(PANES.0))
        .h(grown(PANES.1 / 2.))
        .child(
            Panes::new("panes-two", pane_node(&two, &Palette::of(cx)))
                .focused("review")
                .on_close(|_, _, _, _| {}),
        )
        .into_any_element()
}

fn panes_dragged(_: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    // Where a dragged tab lands is drawn as the pointer would leave it: the Flow tab over the code's right edge.
    let edge = PaneDrop {
        target: PaneTarget::Group("code".into()),
        side: PaneSide::Right,
        index: None,
    };
    div()
        .w(grown(PANES.0))
        .h(grown(PANES.1))
        .child(
            Panes::new("panes-dragged", pane_node(&studio(), &Palette::of(cx)))
                .focused("code")
                .on_close(|_, _, _, _| {})
                .posed_drop("Flow", edge),
        )
        .into_any_element()
}

fn panes_full(_: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let full = Pane::group(
        "code",
        &[
            "main.rs", "lib.rs", "panes.rs", "split.rs", "tabs.rs", "sort.rs", "menu.rs",
        ],
    );
    div()
        .w(grown(FULL_ROW))
        .h(grown(PANES.1 / 2.))
        .child(
            Panes::new("panes-full", pane_node(&full, &Palette::of(cx)))
                .focused("code")
                .on_close(|_, _, _, _| {}),
        )
        .into_any_element()
}

fn panes_alive(_: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let at_work = Pane::group("run", &["Terminal", "Agent", "main.rs"]);
    div()
        .w(grown(PANES.0))
        .h(grown(PANES.1 / 2.))
        .child(
            Panes::new("panes-alive", pane_node(&at_work, &Palette::of(cx)))
                .focused("run")
                .on_close(|_, _, _, _| {}),
        )
        .into_any_element()
}

/// How large a thing on the sample's plane is, and its corner, in the plane's units.
const THING: (f32, f32) = (100., 40.);
const THING_CORNER: f32 = 10.;
/// What lies on the sample's plane: a name and its place, in the plane's units.
const PLANE_THINGS: [(&str, f32, f32); 4] = [
    ("Source", 40., 40.),
    ("Filter", 220., 90.),
    ("Mixer", 120., 200.),
    ("Output", 320., 230.),
];

fn plane(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let choose = ctx.set(|store, (frame, more): (Bounds<f32>, bool)| {
        let size = size(THING.0, THING.1);
        let hit: Vec<usize> = (0..PLANE_THINGS.len())
            .filter(|&index| {
                let (_, x, y) = PLANE_THINGS[index];
                Bounds {
                    origin: point(x, y),
                    size,
                }
                .intersects(&frame)
            })
            .collect();
        if !more {
            store.plane_chosen.clear();
        }
        for index in hit {
            if !store.plane_chosen.contains(&index) {
                store.plane_chosen.push(index);
            }
        }
    });
    let chosen = ctx.store.plane_chosen.clone();
    let palette = Palette::of(cx);
    let plane = Plane::new("plane", "Plane", move |view, _, _| {
        div()
            .size_full()
            .children(
                PLANE_THINGS
                    .iter()
                    .enumerate()
                    .map(|(index, &(name, x, y))| {
                        let at = view.place(Bounds {
                            origin: point(x, y),
                            size: size(THING.0, THING.1),
                        });
                        div()
                            .absolute()
                            .left(at.origin.x)
                            .top(at.origin.y)
                            .w(at.size.width)
                            .h(at.size.height)
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(view.scale(THING_CORNER))
                            .bg(palette.well)
                            .border_1()
                            .border_color(if chosen.contains(&index) {
                                palette.ink
                            } else {
                                palette.slab_edge
                            })
                            .text_color(palette.ink)
                            .child(name)
                    }),
            )
            .into_any_element()
    })
    .grid(20.)
    .rulers()
    .on_select(move |frame, keys, _, cx| choose((frame, keys.shift), cx));
    div()
        .w(grown(560.))
        .h(grown(320.))
        .child(plane)
        .into_any_element()
}

/// The picture to crop, and how much wider it is than high.
const CROPPED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../schimmer/examples/pictures/dunes.png"
);
const CROPPED_RATIO: f32 = 480. / 320.;

fn crop(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, frame| store.crop = frame);
    let picture = std::path::PathBuf::from(CROPPED);
    div()
        .w(grown(420.))
        .child(
            ImageCrop::new(
                "crop",
                "Crop of the dunes",
                picture,
                CROPPED_RATIO,
                ctx.store.crop,
            )
            .on_change(move |frame, _, cx| set(frame, cx)),
        )
        .into_any_element()
}

fn crop_square(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, frame| store.crop_square = frame);
    let picture = std::path::PathBuf::from(CROPPED);
    div()
        .w(grown(420.))
        .child(
            ImageCrop::new(
                "crop-square",
                "Profile picture",
                picture,
                CROPPED_RATIO,
                ctx.store.crop_square,
            )
            .shape(1.)
            .on_change(move |frame, _, cx| set(frame, cx)),
        )
        .into_any_element()
}

fn aspect(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(240.))
        .child(AspectRatio::new(
            16. / 9.,
            div().size_full().rounded(grown(12.)).border_1(),
        ))
        .into_any_element()
}

/// The names a colour picker's parts have for a screen reader: the library's own, in the app's language.
fn names() -> ColorNames {
    ColorNames::default()
}

fn color_picker(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, colour| store.colour = colour);
    ColorPicker::new("picker", &names(), ctx.store.colour)
        .alpha(true)
        .swatches([
            hsla(0.05, 0.8, 0.54, 1.),
            hsla(0.36, 0.55, 0.45, 1.),
            hsla(0.72, 0.5, 0.55, 1.),
        ])
        .on_change(move |colour, _, cx| set(colour, cx))
        .into_any_element()
}

fn color_field(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, colour| store.colour = colour);
    ColorField::new("accent", "Accent", &names(), ctx.store.colour)
        .on_change(move |colour, _, cx| set(colour, cx))
        .into_any_element()
}

fn sort_list(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let moved = ctx.set(|store, to: SortMove| super::sorted(&mut store.lanes, &to));
    let palette = Palette::of(cx);
    let items = ctx.store.lanes[0].1.iter().map(|name| item(name, &palette));
    div()
        .w(grown(280.))
        .child(
            SortLane::new("list", "todo", "To do", items)
                .taken_name("picked up")
                .on_move(move |to, _, cx| moved(to.clone(), cx)),
        )
        .into_any_element()
}

fn sort_board(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let palette = Palette::of(cx);
    let lanes = ctx.store.board.iter().map(|(key, names)| {
        let moved = ctx.set(|store, to: SortMove| super::sorted(&mut store.board, &to));
        let items = names.iter().map(|name| item(name, &palette));
        SortLane::new("board", *key, *key, items)
            .taken_name("picked up")
            .on_move(move |to, _, cx| moved(to.clone(), cx))
    });
    div()
        .w(grown(620.))
        .child(SortBoard::new(lanes))
        .into_any_element()
}

fn wide_board(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let moved = Rc::new(ctx.set(|store, to: SortMove| super::sorted(&mut store.tasks, &to)));
    let lane_moved = ctx.set(|store, to: LaneMove| lane_moved(&mut store.tasks, &to));
    div()
        .w(grown(WIDE_BOARD.0))
        .h(grown(WIDE_BOARD.1))
        // On the catalog's card the cards stand in wells; on a slab they are cards.
        .child(task_board(
            "tasks",
            &ctx.store.tasks,
            Palette::of(cx).well,
            move |to, cx| moved(to, cx),
            lane_moved,
            None,
            cx,
        ))
        .into_any_element()
}

/// What a sample is told when a task moved.
type Moved = dyn Fn(SortMove, &mut App);
/// What a sample is told with a task's name when it is opened.
pub type Opened = dyn Fn(&'static str, &mut App);

/// `lanes` with a lane put at another place.
pub fn lane_moved(lanes: &mut Vec<(&'static str, Vec<&'static str>)>, to: &LaneMove) {
    if let Some(from) = lanes.iter().position(|(key, _)| *key == to.key.as_ref()) {
        let lane = lanes.remove(from);
        lanes.insert(to.index.min(lanes.len()), lane);
    }
}

/// Where a task may go: Done takes only what was in review, an idea goes only to Open.
fn task_may(to: &SortMove) -> bool {
    match (to.from.as_ref(), to.to.as_ref()) {
        (from, "Done") => from == "Review" || from == "Done",
        ("Ideas", lane) => lane == "Ideas" || lane == "Open",
        _ => true,
    }
}

/// The room the wide board is shown in, and each of its lanes' width, px.
const WIDE_BOARD: (f32, f32) = (900., 420.);
const TASK_LANE: f32 = 250.;

/// A board of tasks: lanes of a set width, as tall as the room, each scrolling its cards; a head with the lane's name
/// and count; labels in hues taken from their names, and what is due in the colour of care. The cards are of
/// `ground`.
pub fn task_board(
    group: &'static str,
    lanes: &[(&'static str, Vec<&'static str>)],
    ground: Hsla,
    moved: impl Fn(SortMove, &mut App) + 'static,
    lane_moved: impl Fn(LaneMove, &mut App) + 'static,
    opened: Option<Rc<Opened>>,
    cx: &App,
) -> SortBoard {
    let palette = Palette::of(cx).on_card();
    let moved: Rc<Moved> = Rc::new(moved);
    let lanes = lanes.iter().map(|(key, names)| {
        let moved = moved.clone();
        let head = h_flex()
            .gap(grown(6.))
            .text_xs()
            .font_weight(FontWeight::MEDIUM)
            .text_color(palette.quiet)
            .child(*key)
            .child(Badge::new(names.len().to_string()));
        let lane = SortLane::new(
            group,
            *key,
            *key,
            names.iter().map(|name| task(name, ground)),
        )
        .head(head)
        .taken_name("picked up")
        .accepts(task_may)
        .on_move(move |to, _, cx| moved(to.clone(), cx));
        let Some(opened) = opened.clone() else {
            return lane;
        };
        // The keys are the tasks' names, which live as long as the app.
        let names = names.clone();
        lane.on_open(move |key, _, cx| {
            if let Some(name) = names.iter().find(|name| **name == key.as_ref()) {
                opened(name, cx);
            }
        })
    });
    SortBoard::new(lanes)
        .lane_width(TASK_LANE)
        .fill_height()
        .on_lane_move(move |to, _, cx| lane_moved(to.clone(), cx))
}

/// The tasks of the wide board, by lane.
pub fn tasks() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        (
            "Ideas",
            vec!["Sparks when a card is done", "Notes beside the plan"],
        ),
        (
            "Open",
            vec![
                "Tests after every round",
                "Lanes of a set width",
                "Card details in a sidebar",
                "Export as CSV",
                "A sheet of the keys",
            ],
        ),
        (
            "Doing",
            vec![
                "The board in the app",
                "What runs now, in one line",
                "Escalate step by step",
                "A port per worktree",
            ],
        ),
        ("Review", vec!["A review slider per plan"]),
        (
            "Done",
            vec![
                "The review sheet",
                "Take over from the overview",
                "Release notes",
            ],
        ),
    ]
}

/// A task's labels and when it is due.
fn task_labels(name: &str) -> (&'static [&'static str], Option<(&'static str, BadgeTone)>) {
    match name {
        "Sparks when a card is done" => (&["kanban", "motion"], None),
        "Tests after every round" => (&["studio"], Some(("2 days late", BadgeTone::Grave))),
        "Lanes of a set width" => (
            &["schimmer", "ui"],
            Some(("due in 3 days", BadgeTone::Quiet)),
        ),
        "Card details in a sidebar" => (&["kanban"], None),
        "Export as CSV" => (&["data"], None),
        "The board in the app" => (&["kanban"], Some(("due tomorrow", BadgeTone::Warn))),
        "What runs now, in one line" => (&["overview"], None),
        "Escalate step by step" | "A port per worktree" => (&["studio"], None),
        "A review slider per plan" | "The review sheet" => (&["review"], None),
        "Take over from the overview" => (&["overview"], None),
        "Release notes" => (&["docs"], None),
        _ => (&[], None),
    }
}

/// A label's hue from its name, 0–1: the same name, the same hue.
pub fn hue_of(name: &str) -> f32 {
    // FNV-1a: small, and spreads short names round the wheel.
    let hash = name.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    });
    (hash % 360) as f32 / 360.
}

/// A task's details: its labels, when it is due, and what is to be done.
pub fn task_detail(name: &'static str) -> AnyElement {
    let (labels, due) = task_labels(name);
    v_flex()
        .gap(grown(12.))
        .child(div().text_lg().child(name))
        .child(
            h_flex()
                .flex_wrap()
                .gap(grown(4.))
                .children(labels.iter().map(|label| Badge::new(*label).hue(hue_of(label))))
                .children(due.map(|(due, tone)| Badge::new(due).tone(tone))),
        )
        .child(
            "A card opens here, beside the board: a click on another card shows that one instead, Esc or the \
             key above closes it.",
        )
        .into_any_element()
}

/// The task at work now: its card glows.
const AT_WORK: &str = "The board in the app";
/// The corner of a task's card, px at the words' own size.
const TASK_CORNER: f32 = 12.;

/// A task drawn whole: it follows the pointer as it stands in its lane, and glows while it is at work.
fn task(name: &'static str, ground: Hsla) -> SortItem {
    SortItem::drawn(name, name, move |_, _| {
        Alive::new(SharedString::from(name), task_card(name, ground))
            .on(name == AT_WORK)
            .rounded(TASK_CORNER)
            .into_any_element()
    })
}

/// A task on a card: its name, its labels and when it is due.
fn task_card(name: &'static str, ground: Hsla) -> Div {
    let (labels, due) = task_labels(name);
    div()
        .flex()
        .flex_col()
        .gap(grown(8.))
        .p(grown(12.))
        .rounded(grown(TASK_CORNER))
        .bg(ground)
        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(name))
        .child(
            h_flex()
                .flex_wrap()
                .gap(grown(4.))
                .children(
                    labels
                        .iter()
                        .map(|label| Badge::new(*label).hue(hue_of(label))),
                )
                .children(due.map(|(due, tone)| Badge::new(due).tone(tone))),
        )
}

/// An item of the samples: its name in a well.
fn item(name: &'static str, palette: &Palette) -> SortItem {
    let well = div()
        .px(grown(12.))
        .py(grown(8.))
        .rounded(grown(10.))
        .bg(palette.well)
        .child(name);
    SortItem::new(name, name, well)
}

fn columns(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let card = |title: &'static str, lines: usize| {
        Card::new().title(title).child(
            v_flex()
                .gap(grown(6.))
                .children((1..=lines).map(|line| format!("Line {line}"))),
        )
    };
    let columns = Columns::new("sample-columns")
        .min_column(220.)
        .item("mails", card("Mails", 12))
        .item("files", card("Files", 3))
        .item("calendar", card("Calendar", 5))
        .item("contacts", card("Contacts", 2))
        .item("notes", card("Notes", 7));
    // Its room gives it a width, as a slab does: the columns are counted from it.
    div().w(grown(720.)).child(columns).into_any_element()
}
