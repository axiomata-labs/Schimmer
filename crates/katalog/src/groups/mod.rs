//! The catalog's pages: one per group of parts, each part an entry with its states, each state a sample — a function
//! here that draws it, and whose body is the code shown beside it ([`crate::sample::code_of`]).

pub mod commands;
pub mod content;
pub mod controls;
pub mod forms;
pub mod layers;
pub mod shows;
pub mod space;
pub mod time;
pub mod ways;
pub mod windows;

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::base::slider::SliderState;
use gpui_kit::base::{OtpState, TimeFieldState};
use gpui_kit::component::input::InputState;
use gpui_kit::*;
use schimmer::parts::{ColumnLayout, NaiveDate, Order, SortMove};

use crate::Catalog;

/// What draws a sample: the catalog's state, read and changed through `ctx`.
pub type Show = fn(&Ctx, &mut Window, &mut App) -> AnyElement;

/// A state of a part, and the sample that shows it.
pub struct State {
    pub label: &'static str,
    /// The name of the function that draws it, in the group's source: its code is shown.
    pub name: &'static str,
    pub show: Show,
}

/// A part: what it is called, what it is for, and its states.
pub struct Entry {
    pub title: &'static str,
    pub about: &'static str,
    pub states: Vec<State>,
}

/// A page of the catalog: a group of parts.
pub struct Group {
    pub title: &'static str,
    pub icon: IconName,
    pub lead: &'static str,
    /// The source of the group's samples, from which their code is read.
    pub source: &'static str,
    pub entries: Vec<Entry>,
}

/// A state, from the function `$name` that draws it.
#[macro_export]
macro_rules! state {
    ($label:expr, $name:ident) => {
        $crate::groups::State {
            label: $label,
            name: stringify!($name),
            show: $name,
        }
    };
}

/// Every page, in the rail's order.
pub fn all() -> Vec<Group> {
    vec![
        controls::group(),
        shows::group(),
        forms::group(),
        layers::group(),
        commands::group(),
        time::group(),
        ways::group(),
        space::group(),
        content::group(),
        windows::group(),
    ]
}

/// What the samples change as they are used: each part is controlled, so the catalog keeps what it was asked for.
pub struct Store {
    pub switch: bool,
    pub check: bool,
    pub radio: usize,
    pub choice: usize,
    pub tab: usize,
    pub picked: Option<usize>,
    pub marks: Vec<bool>,
    pub day: Option<NaiveDate>,
    pub span: (Option<NaiveDate>, Option<NaiveDate>),
    pub page: usize,
    pub step: usize,
    pub folder: Option<Vec<usize>>,
    pub row: Option<usize>,
    pub list_row: Option<usize>,
    pub colour: Hsla,
    /// The things chosen on the plane, by their place among `PLANE_THINGS`.
    pub plane_chosen: Vec<usize>,
    pub slide: usize,
    pub popover: bool,
    pub disclosure: bool,
    pub section: Option<usize>,
    pub dialog: bool,
    pub palette: bool,
    pub volume: Entity<SliderState>,
    pub name: Entity<InputState>,
    pub search: Entity<InputState>,
    pub mail: Entity<InputState>,
    pub form_name: Entity<InputState>,
    /// The name a new project gets in the sheet sample.
    pub project: Entity<InputState>,
    pub form_mail: Entity<InputState>,
    pub command: Entity<InputState>,
    pub city: Entity<InputState>,
    pub tag: Entity<InputState>,
    pub password: Entity<InputState>,
    pub code: Entity<OtpState>,
    pub time: Entity<TimeFieldState>,
    pub tags: Vec<SharedString>,
    pub shortcut: Option<SharedString>,
    pub dock: Vec<(Vec<&'static str>, usize)>,
    /// The data grid's rows: each a voice's number, in the order shown; how they are sorted, which are chosen, the
    /// names written in, and the columns as the owner left them.
    pub voices: Rc<Vec<u32>>,
    pub voices_sorted: Option<(SharedString, Order)>,
    pub voices_chosen: Rc<BTreeSet<usize>>,
    pub voice_names: HashMap<u32, SharedString>,
    pub voices_layout: Option<Vec<ColumnLayout>>,
    /// The lanes of the samples that are dragged into order: each its key and its items' names.
    pub lanes: Vec<(&'static str, Vec<&'static str>)>,
    pub board: Vec<(&'static str, Vec<&'static str>)>,
    /// The tree's files and folders.
    pub files: Vec<Node>,
    /// The figure the undo sample changes and takes back.
    pub count: i32,
    /// Whether the sheet sample stands open, and what the file dialogs answered last.
    pub sheet: bool,
    pub chosen_paths: Vec<SharedString>,
}

/// A file or a folder of the tree sample.
pub struct Node {
    pub name: &'static str,
    pub folder: bool,
    pub children: Vec<Node>,
}

impl Node {
    fn folder(name: &'static str, children: Vec<Node>) -> Self {
        Self {
            name,
            folder: true,
            children,
        }
    }

    fn file(name: &'static str) -> Self {
        Self {
            name,
            folder: false,
            children: Vec::new(),
        }
    }
}

/// The undo sample's figure as it stands now: read when clicked, not when drawn, so quick clicks each count.
pub fn count(catalog: &WeakEntity<Catalog>, cx: &App) -> Option<i32> {
    catalog
        .upgrade()
        .map(|catalog| catalog.read(cx).store.count)
}

/// Sets the undo sample's figure, and draws the catalog again: what a step and its taking back both do.
pub fn set_count(catalog: &WeakEntity<Catalog>, count: i32, cx: &mut App) {
    catalog
        .update(cx, |catalog, cx| {
            catalog.store.count = count;
            cx.notify();
        })
        .ok();
}

/// The node at `path` among `nodes`, taken out.
pub fn take(nodes: &mut Vec<Node>, path: &[usize]) -> Node {
    match path {
        [index] => nodes.remove(*index),
        [index, rest @ ..] => take(&mut nodes[*index].children, rest),
        [] => unreachable!("a tree's way is never empty"),
    }
}

/// `node` put in at `path` among `nodes`.
pub fn put(nodes: &mut Vec<Node>, path: &[usize], node: Node) {
    match path {
        [index] => nodes.insert((*index).min(nodes.len()), node),
        [index, rest @ ..] => put(&mut nodes[*index].children, rest, node),
        [] => unreachable!("a tree's way is never empty"),
    }
}

impl Store {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            switch: true,
            check: true,
            radio: 1,
            choice: 1,
            tab: 0,
            picked: Some(0),
            marks: vec![true, false, false],
            day: NaiveDate::from_ymd_opt(2026, 11, 24),
            span: (
                NaiveDate::from_ymd_opt(2026, 12, 3),
                NaiveDate::from_ymd_opt(2026, 12, 9),
            ),
            page: 4,
            step: 2,
            folder: Some(vec![0, 1]),
            row: Some(2),
            list_row: Some(3),
            colour: hsla(0.56, 0.62, 0.5, 1.),
            plane_chosen: Vec::new(),
            slide: 0,
            popover: false,
            disclosure: false,
            section: Some(0),
            dialog: false,
            palette: false,
            volume: cx.new(|_| {
                SliderState::new()
                    .min(0.)
                    .max(100.)
                    .step(1.)
                    .default_value(64.)
            }),
            name: cx.new(|cx| InputState::new(window, cx).default_value("Aurora")),
            search: cx.new(|cx| InputState::new(window, cx).placeholder("Stimmen suchen")),
            mail: cx.new(|cx| InputState::new(window, cx).default_value("ada@beispiel")),
            form_name: cx.new(|cx| InputState::new(window, cx).default_value("Ada Lovelace")),
            project: cx.new(|cx| InputState::new(window, cx).default_value("Die Schneekönigin")),
            form_mail: cx.new(|cx| InputState::new(window, cx).default_value("ada@beispiel")),
            command: cx.new(|cx| InputState::new(window, cx).placeholder("Befehl suchen")),
            city: cx.new(|cx| InputState::new(window, cx).placeholder("Stadt")),
            tag: cx.new(|cx| InputState::new(window, cx).placeholder("Schlagwort und Enter")),
            password: cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(true)
                    .default_value("geheim123")
            }),
            code: cx.new(|cx| OtpState::new(6, window, cx).default_value("482")),
            time: cx.new(|cx| TimeFieldState::new(window, cx)),
            tags: vec!["Jazz".into(), "Soul".into()],
            shortcut: Some("cmd-shift-k".into()),
            dock: vec![
                (vec!["Stimmen", "Sätze"], 0),
                (vec!["Inspektor"], 0),
                (vec!["Verlauf"], 0),
            ],
            voices: Rc::new((0..crate::groups::shows::VOICES).collect()),
            voices_sorted: None,
            voices_chosen: Rc::default(),
            voice_names: HashMap::new(),
            voices_layout: None,
            lanes: vec![(
                "todo",
                vec!["Skript lesen", "Stimme wählen", "Aufnehmen", "Schneiden"],
            )],
            count: 3,
            sheet: false,
            chosen_paths: Vec::new(),
            files: vec![
                Node::folder(
                    "Projekte",
                    vec![Node::folder("Alpha", vec![]), Node::folder("Beta", vec![])],
                ),
                Node::folder("Archiv", vec![Node::file("Alt.md")]),
                Node::file("Liesmich.md"),
            ],
            board: vec![
                ("Zu tun", vec!["Skript lesen", "Stimme wählen"]),
                ("Dabei", vec!["Aufnehmen"]),
                ("Fertig", vec!["Schneiden"]),
            ],
        }
    }
}

/// `lanes` with what moved where: the item leaves its lane and stands at its place in the other.
pub fn sorted(lanes: &mut [(&'static str, Vec<&'static str>)], to: &SortMove) {
    let Some(from) = lanes.iter().position(|(key, _)| *key == to.from.as_ref()) else {
        return;
    };
    let Some(at) = lanes[from]
        .1
        .iter()
        .position(|name| *name == to.key.as_ref())
    else {
        return;
    };
    let item = lanes[from].1.remove(at);
    if let Some((_, names)) = lanes.iter_mut().find(|(key, _)| *key == to.to.as_ref()) {
        names.insert(to.index.min(names.len()), item);
    }
}

/// What a sample reads and changes the catalog through.
pub struct Ctx<'a> {
    pub store: &'a Store,
    pub catalog: WeakEntity<Catalog>,
}

impl Ctx<'_> {
    /// What a part calls with a new value: `change` writes it into the store, and the catalog is drawn again.
    pub fn set<T: 'static>(&self, change: fn(&mut Store, T)) -> impl Fn(T, &mut App) + 'static {
        let catalog = self.catalog.clone();
        move |value: T, cx: &mut App| {
            catalog
                .update(cx, |catalog, cx| {
                    change(&mut catalog.store, value);
                    cx.notify();
                })
                .ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::all;
    use crate::sample::code_of;

    #[test]
    fn every_state_shows_the_code_that_draws_it() {
        for group in all() {
            for entry in &group.entries {
                for state in &entry.states {
                    let code = code_of(group.source, state.name);
                    assert!(
                        !code.is_empty(),
                        "{} / {} / {}: no code",
                        group.title,
                        entry.title,
                        state.label
                    );
                    assert!(
                        !code.contains("-> AnyElement"),
                        "{}: the code is its body only",
                        state.name
                    );
                }
            }
        }
    }
}
