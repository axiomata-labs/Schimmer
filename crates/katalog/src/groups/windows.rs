//! An app's windows: a second window, the settings window, the app's menus and their keys, a sheet over the page,
//! the system's file dialogs.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use schimmer::files::{self, Pick};
use schimmer::menus;
use schimmer::parts::terminal::{TerminalView, program_takes};
use schimmer::parts::{
    Head, Kbd, Key, SettingRow, Sheet, Shelf, ShelfRow, Switch, TextField, Toast, Tool, Toolbar,
    grown, show_toast,
};
use schimmer::shell::{Palette, Shell, Side, Slab};
use schimmer::window::{self, Opening, Place};

use super::tools::PROMPT_ROW;
use super::{Ctx, Entry, Group, screens};
use crate::state;

actions!(
    katalog,
    [Quit, OpenSettings, NewWindow, ToggleLight, ToggleGlass]
);

/// How wide the sheet holding a terminal is, and how high its terminal, px.
const TERMINAL_SHEET_WIDTH: f32 = 760.;
const TERMINAL_SHEET_HEIGHT: f32 = 300.;
/// The key that closes the sheet holding a terminal, with ⌘ on the Mac and Ctrl elsewhere: Escape is the program's.
const TERMINAL_SHEET_CLOSE: &str = ".";

pub fn group() -> Group {
    Group {
        title: "Windows",
        icon: IconName::WindowRestore,
        lead: "More than one window, the settings, a sheet, the system's file dialogs.",
        source: include_str!("windows.rs"),
        entries: vec![
            Entry {
                title: "Window",
                about: "Another window in the same look, without a rail: its slab's head holds its tools, its title \
                        and the window's buttons, and moves it. It opens again where it was \
                        left. The settings open only once.",
                states: vec![
                    state!("Second window", second_window),
                    state!("Settings", settings),
                ],
            },
            Entry {
                title: "Folding slab",
                about: "A shelf folded out of the row by hand and opened again by a tab on its neighbour's edge — \
                        gliding, a stop for the Tab key, named for a screen reader —, and a drawer behind a key \
                        where the window is too narrow for it. Beside it a board whose lanes have a set width and \
                        scroll their own cards.",
                states: vec![state!("Board window", folding_window)],
            },
            Entry {
                title: "Menus",
                about: "Described once: the system's menu bar on the Mac, this bar on Linux and Windows, the \
                        shortcuts in tooltip and key.",
                states: vec![
                    state!("Menu bar", app_menus),
                    state!("Shortcuts", shortcut_hints),
                ],
            },
            Entry {
                title: "Sheet",
                about: "Comes from above over the dimmed page; Tab stays inside, Esc closes. One holding a terminal \
                        leaves Esc to it and closes on a press beside it.",
                states: vec![state!("Sheet", sheet), state!("Terminal", terminal_sheet)],
            },
            Entry {
                title: "File dialogs",
                about: "The system's dialogs: open files, choose a folder, save as.",
                states: vec![state!("Open and save", file_dialogs)],
            },
        ],
    }
}

fn second_window(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("second-window", "New window")
        .on_click(|_, window, cx| window.dispatch_action(Box::new(NewWindow), cx))
        .into_any_element()
}

fn folding_window(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("folding-window", "Window with a folding slab")
        .on_click(|_, _, cx| open_folding(cx))
        .into_any_element()
}

/// Opens the window whose list of boards folds out of the row.
pub fn open_folding(cx: &mut App) {
    let opening = Opening::main(FOLDING_WINDOW.0, FOLDING_WINDOW.1)
        .side(Side::Bottom)
        .title("Boards");
    let opened = window::open(&opening, cx, |_, cx| {
        cx.new(|cx| Folding::new(None, false, None, cx))
    });
    toast_if_none(opened, cx);
}

/// Says in a toast when the window `opened` did not open.
fn toast_if_none<T: 'static>(opened: Task<Result<T>>, cx: &mut App) {
    cx.spawn(async move |cx| {
        if let Err(err) = opened.await {
            cx.update(|cx| show_toast(Toast::new(format!("No window: {err}"), "Close toast"), cx));
        }
    })
    .detach();
}

/// How large the window with a folding slab opens — room for a task's details beside the board —, and the least the
/// details take, px.
pub const FOLDING_WINDOW: (f32, f32) = (1440., 640.);
const DETAIL: f32 = 320.;

/// A window of two slabs: a list of boards that folds out of the row by hand, and a board.
pub struct Folding {
    /// The desktop painted behind it, dark or light, where it is drawn into a picture.
    desk: Option<bool>,
    folded: bool,
    /// The board shown.
    board: SharedString,
    tasks: Vec<(&'static str, Vec<&'static str>)>,
    /// The task whose details stand in the slab at the right.
    detail: Option<&'static str>,
    focus: FocusHandle,
}

impl Folding {
    /// The window, its list of boards `folded` or not, the details of the task named `detail` open.
    pub fn new(desk: Option<bool>, folded: bool, detail: Option<&str>, cx: &mut App) -> Self {
        let tasks = super::space::tasks();
        let detail = detail.and_then(|wanted| {
            tasks
                .iter()
                .flat_map(|(_, names)| names.iter().copied())
                .find(|name| *name == wanted)
        });
        Self {
            desk,
            folded,
            board: "Studio".into(),
            tasks,
            detail,
            focus: cx.focus_handle(),
        }
    }
}

impl Render for Folding {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (folds, moves, lanes, opens, closes) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        let (window, pages) = (
            cx.entity().downgrade(),
            ["Garden", "Radio play", "Studio", "Travel"],
        );
        let boards = Shelf::new("boards", "Boards")
            .rows(pages.map(|name| ShelfRow::new(name, name).icon(IconName::LayoutDashboard)))
            .chosen(Some(self.board.clone()))
            .on_pick(move |name, _, cx| {
                window
                    .update(cx, |folding, cx| {
                        folding.board = name.clone();
                        cx.notify();
                    })
                    .ok();
            });
        let board = v_flex()
            .size_full()
            .gap(grown(16.))
            .child(div().text_lg().pl(grown(12.)).child(self.board.clone()))
            .child(div().flex_1().min_h_0().child(super::space::task_board(
                "folding-tasks",
                &self.tasks,
                Palette::of(cx).card,
                move |to, cx| {
                    moves
                        .update(cx, |folding, cx| {
                            super::sorted(&mut folding.tasks, &to);
                            cx.notify();
                        })
                        .ok();
                },
                move |to, cx| {
                    lanes
                        .update(cx, |folding, cx| {
                            super::space::lane_moved(&mut folding.tasks, &to);
                            cx.notify();
                        })
                        .ok();
                },
                Some(Rc::new(move |name, cx: &mut App| {
                    opens
                        .update(cx, |folding, cx| {
                            folding.detail = Some(name);
                            cx.notify();
                        })
                        .ok();
                })),
                cx,
            )));
        // The details close, and the focus goes back to the window: its Esc is heard again.
        let close = Rc::new(move |window: &mut Window, cx: &mut App| {
            closes
                .update(cx, |folding, cx| {
                    if folding.detail.take().is_some() {
                        window.focus(&folding.focus, cx);
                        cx.notify();
                    }
                })
                .ok();
        });
        // The details of the task opened: a slab at the right that glides in, the board beside it.
        let detail = self.detail.map(|name| {
            let close = Rc::clone(&close);
            let head = Head::new("detail-head").end(
                Toolbar::new("detail-tools", "Details")
                    .tool(
                        Tool::new("detail-close", "Close")
                            .icon(IconName::Close)
                            .keys("Esc")
                            .on_run(move |window, cx| close(window, cx)),
                    )
                    .at_end(),
            );
            Slab::new("detail", super::space::task_detail(name))
                .head(head)
                .min(DETAIL)
                .grow(0.)
        });
        div()
            .size_full()
            .track_focus(&self.focus)
            // Esc closes the details, where nothing in the window took it first.
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "escape" {
                    close(window, cx);
                }
            })
            .when_some(self.desk, |root, dark| {
                root.child(schimmer::look::desk(dark))
            })
            .child(
                Shell::new("folding")
                    .slab(boards.slab(cx).folds("Boards").folded(self.folded).on_fold(
                        move |folded, _, cx| {
                            folds
                                .update(cx, |folding, cx| {
                                    folding.folded = folded;
                                    cx.notify();
                                })
                                .ok();
                        },
                    ))
                    .slab(Slab::new("board", board))
                    .when_some(detail, |shell, detail| shell.slab(detail)),
            )
    }
}

fn settings(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("settings-window", "Settings …")
        .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx))
        .into_any_element()
}

fn app_menus(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    // On macOS the same menus stand at the top of the screen; `menus::bar` draws none there.
    menus::drawn("app-menus", "Menus", window, cx).into_any_element()
}

fn shortcut_hints(_: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let keys = menus::keys_of(&NewWindow, cx);
    let key = Key::new("hinted", "New window")
        .tooltip("Opens a window")
        .on_click(|_, window, cx| window.dispatch_action(Box::new(NewWindow), cx));
    let key = match keys.clone() {
        Some(keys) => key.tooltip_keys(keys),
        None => key,
    };
    div()
        .flex()
        .items_center()
        .gap(grown(12.))
        .child(key)
        .children(keys.map(Kbd::new))
        .into_any_element()
}

/// Where the second window was left; an app keeps it in its settings file.
struct SecondLeft(Place);

impl Global for SecondLeft {}

/// Opens another window of the catalog, where the last one was left.
pub fn open_second(cx: &mut App) {
    let opening = Opening::main(720., 480.)
        .side(Side::Bottom)
        .title("Second window")
        .at(cx.try_global::<SecondLeft>().map(|left| left.0));
    let opened = window::open(&opening, cx, |window, cx| {
        window::keep_place(window, cx, |place, cx| cx.set_global(SecondLeft(place)));
        cx.new(|_| Second::default())
    });
    toast_if_none(opened, cx);
}

/// Opens the settings window, or brings it to the front.
pub fn open_settings(cx: &mut App) {
    let opening = Opening::settings().title("Settings");
    let opened = window::open_once("settings", &opening, cx, |_, cx| {
        cx.new(|_| Settings { capture: true })
    });
    toast_if_none(opened, cx);
}

fn sheet(ctx: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let (open, close, keep, made) = (
        ctx.set(|store, ()| store.sheet = true),
        ctx.set(|store, ()| store.sheet = false),
        ctx.set(|store, ()| store.sheet = false),
        ctx.set(|store, ()| store.sheet = false),
    );
    let project = ctx.store.project.clone();
    div()
        .child(Key::new("sheet-key", "New project …").on_click(move |_, _, cx| open((), cx)))
        .child(
            Sheet::new("sheet", "New project")
                .content(
                    v_flex()
                        .gap(grown(12.))
                        .child("A project holds the voices and sentences of a radio play.")
                        .child(TextField::new(&ctx.store.project).name("Project name")),
                )
                .key(Key::new("sheet-cancel", "Cancel").on_click(move |_, _, cx| keep((), cx)))
                .key(
                    Key::new("sheet-make", "Create")
                        .primary()
                        .on_click(move |_, _, cx| {
                            let name = project.read(cx).value();
                            show_toast(Toast::new(format!("“{name}” created."), "Close toast"), cx);
                            made((), cx);
                        }),
                )
                .open(ctx.store.sheet)
                .focus_into(ctx.store.project.focus_handle(cx))
                .on_close(move |_, cx| close((), cx)),
        )
        .into_any_element()
}

/// Whether `keystroke` is the chord that closes the sheet holding a terminal.
fn closes_terminal_sheet(keystroke: &Keystroke) -> bool {
    let held = keystroke.modifiers;
    let chord = if cfg!(target_os = "macos") {
        held.platform && !held.control
    } else {
        held.control && !held.platform
    };
    keystroke.key == TERMINAL_SHEET_CLOSE && chord && !held.alt && !held.shift
}

/// A terminal in a sheet: Escape is the program's (vi, a prompt that asks), and so is Tab, so the way out is a press
/// beside it, the key at its foot, or ⌘. (Ctrl+. elsewhere), which the terminal lets go. The program here is a
/// stand-in that echoes what is typed.
fn terminal_sheet(ctx: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    let (open, close, done, chord) = (
        ctx.set(|store, ()| store.terminal_sheet = true),
        ctx.set(|store, ()| store.terminal_sheet = false),
        ctx.set(|store, ()| store.terminal_sheet = false),
        ctx.set(|store, ()| store.terminal_sheet = false),
    );
    let screen = window.use_keyed_state("terminal-sheet", cx, |_, cx| {
        screens::screen(screens::shell(), cx)
    });
    let typed = window.use_keyed_state("terminal-sheet-typed", cx, |_, _| String::new());
    let echoed = screen.clone();
    div()
        .child(
            Key::new("terminal-sheet-key", "Open terminal …")
                .on_click(move |_, _, cx| open((), cx)),
        )
        .child(
            Sheet::new("terminal-sheet", "Terminal")
                .width(TERMINAL_SHEET_WIDTH)
                .content(
                    div()
                        .h(grown(TERMINAL_SHEET_HEIGHT))
                        .on_key_down(move |event, _, cx| {
                            if closes_terminal_sheet(&event.keystroke) {
                                cx.stop_propagation();
                                chord((), cx);
                            }
                        })
                        .child(
                            TerminalView::new("terminal-in-sheet", screens::name("Shell"), &screen)
                                .takes_key(|keystroke| {
                                    !closes_terminal_sheet(keystroke) && program_takes(keystroke)
                                })
                                .on_input(move |input, _, cx| {
                                    let update = typed.update(cx, |typed, _| {
                                        screens::echo(typed, input, PROMPT_ROW)
                                    });
                                    if let Some(update) = update {
                                        echoed.update(cx, |screen, cx| screen.apply(update, cx));
                                    }
                                }),
                        ),
                )
                .key(Key::new("terminal-sheet-done", "Done").on_click(move |_, _, cx| done((), cx)))
                .open(ctx.store.terminal_sheet)
                .focus_into(screen.focus_handle(cx))
                .escape_closes(false)
                .close_on_press_beside(true)
                .on_close(move |_, cx| close((), cx)),
        )
        .into_any_element()
}

fn file_dialogs(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let answered = Rc::new(ctx.set(|store, chosen| store.chosen_paths = chosen));
    let (opened, folder, saved) = (answered.clone(), answered.clone(), answered);
    v_flex()
        .gap(grown(12.))
        .child(
            div()
                .flex()
                .gap(grown(8.))
                .child(Key::new("open-files", "Open …").on_click(move |_, _, cx| {
                    let opened = opened.clone();
                    files::open(&Pick::file().many(), cx, move |answer, cx| {
                        opened(said(answer), cx)
                    });
                }))
                .child(
                    Key::new("open-folder", "Choose folder …").on_click(move |_, _, cx| {
                        let folder = folder.clone();
                        files::open(&Pick::folder().prompt("Choose"), cx, move |answer, cx| {
                            folder(said(answer), cx)
                        });
                    }),
                )
                .child(Key::new("save-as", "Save as …").on_click(move |_, _, cx| {
                    let saved = saved.clone();
                    let home = std::env::home_dir()
                        .or_else(|| std::env::current_dir().ok())
                        .unwrap_or_default();
                    files::save(&home, Some("Radio play.txt"), cx, move |answer, cx| {
                        saved(said(answer.map(|path| path.map(|path| vec![path]))), cx)
                    });
                })),
        )
        .children(
            ctx.store
                .chosen_paths
                .iter()
                .map(|line| div().text_sm().child(line.clone())),
        )
        .into_any_element()
}

/// What a dialog answered, as lines to show.
fn said(answer: files::Answer<Vec<PathBuf>>) -> Vec<SharedString> {
    match answer {
        Ok(Some(paths)) => paths.iter().map(|path| shown(path)).collect(),
        Ok(None) => vec!["Cancelled.".into()],
        Err(err) => vec![err.to_string().into()],
    }
}

fn shown(path: &Path) -> SharedString {
    path.display().to_string().into()
}

/// The second window: a slab of its own, in the same look, without a rail — its head holds its tools.
#[derive(Default)]
pub struct Second {
    /// The desktop painted behind it, dark or light, where it is drawn into a picture.
    pub desk: Option<bool>,
}

impl Render for Second {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let going = Toolbar::new("second-going", "Going")
            .tool(
                Tool::new("back", "Back")
                    .icon(IconName::ChevronLeft)
                    .keys("⌘["),
            )
            .tool(
                Tool::new("forward", "Forward")
                    .icon(IconName::ChevronRight)
                    .keys("⌘]"),
            );
        let doing = Toolbar::new("second-doing", "Actions")
            .tool(Tool::new("share", "Share").icon(IconName::ExternalLink))
            .tool(Tool::new("find", "Find").icon(IconName::Search).keys("⌘F"))
            .at_end();
        let head = Head::new("second-head")
            .start(going)
            .title("Second window")
            .subtitle("Without a rail")
            .end(doing);
        div()
            .size_full()
            .when_some(self.desk, |root, dark| {
                root.child(schimmer::look::desk(dark))
            })
            .child(
                Shell::new("second").slab(
                    Slab::new(
                        "only",
                        v_flex()
                            .gap(grown(8.))
                            .child(div().text_lg().child("A second window"))
                            .child("The same slabs, the same margin, the same glaze."),
                    )
                    .head(head),
                ),
            )
    }
}

/// The settings window: opened once, brought to the front when asked again.
struct Settings {
    capture: bool,
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity().downgrade();
        Shell::new("settings").slab(Slab::new(
            "general",
            v_flex()
                .gap(grown(8.))
                .child(div().text_lg().child("General"))
                .child(
                    SettingRow::new("Recording")
                        .detail("Keeps what is said.")
                        .control(
                            Switch::new("capture", "Recording")
                                .on(self.capture)
                                .on_click(move |on, _, cx| {
                                    entity
                                        .update(cx, |settings, cx| {
                                            settings.capture = *on;
                                            cx.notify();
                                        })
                                        .ok();
                                }),
                        ),
                ),
        ))
    }
}
