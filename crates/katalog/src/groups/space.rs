//! Room and colour: a scroll area, a dock, things dragged into another order, a frame of a fixed shape, a colour
//! picker.

use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::*;
use schimmer::parts::{
    AspectRatio, ColorField, ColorNames, ColorPicker, Dock, DockArea, DockTab, ImageCrop, Plane,
    ScrollArea, SortBoard, SortItem, SortLane, SortMove,
};

use schimmer::grid::Columns;
use schimmer::parts::Card;
use schimmer::shell::Palette;

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Raum und Farbe",
        icon: IconName::PanelLeft,
        lead: "Bereiche, die man rollt und zieht, und Farben.",
        source: include_str!("space.rs"),
        entries: vec![
            Entry {
                title: "Scrollbereich",
                about: "Rollt mit Schimmers eigener Leiste; ein Halt für die Tab-Taste, ↑ ↓ rollen.",
                states: vec![state!("Bereich", scroll_area)],
            },
            Entry {
                title: "Zeichenfläche",
                about: "Zwei Finger verschieben, Kneifen oder ⌘ mit dem Rad zoomt, die mittlere Taste oder \
                        Leertaste mit Ziehen schiebt; ein Rahmen über dem freien Grund wählt, mit ⇧ dazu. \
                        + − 0 und die Pfeile, wenn sie den Fokus hat.",
                states: vec![state!("Fläche", plane)],
            },
            Entry {
                title: "Spalten, die nachrutschen",
                about: "Karten füllen jede Spalte von oben: neben einer kurzen Karte bleibt kein Loch. So viele \
                        Spalten, wie in die eigene Breite passen.",
                states: vec![state!("Spalten", columns)],
            },
            Entry {
                title: "Dock",
                about: "Bereiche mit Reitern nebeneinander; ein Reiter wandert durch Ziehen oder ⌥← ⌥→.",
                states: vec![state!("Dock", dock)],
            },
            Entry {
                title: "Ziehen und Ablegen",
                about: "Ziehen sortiert um, eine Linie zeigt wohin; Leertaste nimmt auf, ↑ ↓ ← → tragen, \
                        Leertaste legt ab, Esc legt zurück.",
                states: vec![state!("Liste", sort_list), state!("Brett", sort_board)],
            },
            Entry {
                title: "Bild zuschneiden",
                about: "Ecken und Kanten ziehen, den Rahmen verschieben; ← → ↑ ↓ verschieben, mit ⇧ weiter, \
                        mit ⌥ wächst und schrumpft er. Mit fester Form nur an den Ecken.",
                states: vec![state!("Frei", crop), state!("Quadrat", crop_square)],
            },
            Entry {
                title: "Seitenverhältnis",
                about: "Was es hält, behält seine Form, wie breit es auch steht.",
                states: vec![state!("16 : 9", aspect)],
            },
            Entry {
                title: "Farbwahl",
                about: "Fläche, Farbton, Deckkraft, Hex und Vorgaben; ein Farbfeld öffnet den Wähler.",
                states: vec![
                    state!("Wähler", color_picker),
                    state!("Farbfeld", color_field),
                ],
            },
        ],
    }
}

fn scroll_area(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let lines = v_flex()
        .gap(px(6.))
        .children((1..=30).map(|line| div().child(format!("Zeile {line}"))));
    div()
        .w(px(260.))
        .child(ScrollArea::new("lines", "Zeilen", lines).height(160.))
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
    let mut dock = Dock::new("dock", "Arbeitsbereich", "Breite")
        .on_pick(move |area, tab, _, cx| pick((area, tab), cx))
        .on_move(move |from, tab, to, _, cx| shift((from, tab, to), cx));
    for (place, (tabs, chosen)) in ctx.store.dock.iter().enumerate() {
        let name = ["Links", "Mitte", "Rechts"][place % 3];
        let area = DockArea::new(
            name,
            tabs.iter()
                .map(|title| DockTab::new(*title, *title, div().child(*title))),
        );
        dock = dock.area(area.chosen(*chosen));
    }
    div().w(px(560.)).h(px(180.)).child(dock).into_any_element()
}

/// How large a thing on the sample's plane is, and its corner, in the plane's units.
const THING: (f32, f32) = (100., 40.);
const THING_CORNER: f32 = 10.;
/// What lies on the sample's plane: a name and its place, in the plane's units.
const PLANE_THINGS: [(&str, f32, f32); 4] = [
    ("Quelle", 40., 40.),
    ("Filter", 220., 90.),
    ("Mischer", 120., 200.),
    ("Ausgang", 320., 230.),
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
    let plane = Plane::new("plane", "Zeichenfläche", move |view, _, _| {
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
        .w(px(560.))
        .h(px(320.))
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
        .w(px(420.))
        .child(
            ImageCrop::new(
                "crop",
                "Ausschnitt der Dünen",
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
        .w(px(420.))
        .child(
            ImageCrop::new(
                "crop-square",
                "Profilbild",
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
        .w(px(240.))
        .child(AspectRatio::new(
            16. / 9.,
            div().size_full().rounded(px(12.)).border_1(),
        ))
        .into_any_element()
}

/// The names a colour picker's parts have for a screen reader: the app's.
fn names() -> ColorNames {
    ColorNames::new(
        "Sättigung und Helligkeit",
        "Farbton",
        "Deckkraft",
        "Hex",
        "Vorgaben",
    )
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
    ColorField::new("accent", "Akzent", &names(), ctx.store.colour)
        .on_change(move |colour, _, cx| set(colour, cx))
        .into_any_element()
}

fn sort_list(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let moved = ctx.set(|store, to: SortMove| super::sorted(&mut store.lanes, &to));
    let palette = Palette::of(cx);
    let items = ctx.store.lanes[0].1.iter().map(|name| item(name, &palette));
    div()
        .w(px(280.))
        .child(
            SortLane::new("list", "todo", "Zu tun", items)
                .taken_name("aufgenommen")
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
            .taken_name("aufgenommen")
            .on_move(move |to, _, cx| moved(to.clone(), cx))
    });
    div()
        .w(px(620.))
        .child(SortBoard::new(lanes))
        .into_any_element()
}

/// An item of the samples: its name in a well.
fn item(name: &'static str, palette: &Palette) -> SortItem {
    let well = div()
        .px(px(12.))
        .py(px(8.))
        .rounded(px(10.))
        .bg(palette.well)
        .child(name);
    SortItem::new(name, name, well)
}

fn columns(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let card = |title: &'static str, lines: usize| {
        Card::new().title(title).child(
            v_flex()
                .gap(px(6.))
                .children((1..=lines).map(|line| format!("Zeile {line}"))),
        )
    };
    let columns = Columns::new("sample-columns")
        .min_column(220.)
        .item("mails", card("Mails", 12))
        .item("files", card("Dateien", 3))
        .item("calendar", card("Kalender", 5))
        .item("contacts", card("Kontakte", 2))
        .item("notes", card("Notizen", 7));
    // Its room gives it a width, as a slab does: the columns are counted from it.
    div().w(px(720.)).child(columns).into_any_element()
}
