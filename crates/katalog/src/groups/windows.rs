//! An app's windows: a second window, the settings window, the app's menus and their keys, a sheet over the page,
//! the system's file dialogs.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::*;
use schimmer::files::{self, Pick};
use schimmer::menus;
use schimmer::parts::{Kbd, Key, SettingRow, Sheet, Switch, TextField, Toast, show_toast};
use schimmer::shell::{Shell, Side, Slab};
use schimmer::window::{self, Opening};

use super::{Ctx, Entry, Group};
use crate::state;

actions!(
    katalog,
    [Quit, OpenSettings, NewWindow, ToggleLight, ToggleGlass]
);

pub fn group() -> Group {
    Group {
        title: "Windows",
        icon: IconName::WindowRestore,
        lead: "More than one window, the settings, a sheet, the system's file dialogs.",
        source: include_str!("windows.rs"),
        entries: vec![
            Entry {
                title: "Window",
                about: "Another window in the same look; the settings open only once.",
                states: vec![
                    state!("Second window", second_window),
                    state!("Settings", settings),
                ],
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
                about: "Comes from above over the dimmed page; Tab stays inside, Esc closes.",
                states: vec![state!("Sheet", sheet)],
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
        .gap(px(12.))
        .child(key)
        .children(keys.map(Kbd::new))
        .into_any_element()
}

/// Opens another window of the catalog.
pub fn open_second(cx: &mut App) {
    let opening = Opening::main(720., 480.)
        .side(Side::Bottom)
        .title("Second window");
    if let Err(err) = window::open(&opening, cx, |_, cx| cx.new(|_| Second)) {
        show_toast(Toast::new(format!("No window: {err}"), "Close toast"), cx);
    }
}

/// Opens the settings window, or brings it to the front.
pub fn open_settings(cx: &mut App) {
    let opening = Opening::settings().title("Settings");
    let opened = window::open_once("settings", &opening, cx, |_, cx| {
        cx.new(|_| Settings { capture: true })
    });
    if let Err(err) = opened {
        show_toast(Toast::new(format!("No window: {err}"), "Close toast"), cx);
    }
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
                        .gap(px(12.))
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

fn file_dialogs(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let answered = Rc::new(ctx.set(|store, chosen| store.chosen_paths = chosen));
    let (opened, folder, saved) = (answered.clone(), answered.clone(), answered);
    v_flex()
        .gap(px(12.))
        .child(
            div()
                .flex()
                .gap(px(8.))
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

/// The second window: a slab of its own, in the same look.
struct Second;

impl Render for Second {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Shell::new("second").slab(Slab::new(
            "only",
            v_flex()
                .gap(px(8.))
                .child(div().text_lg().child("A second window"))
                .child("The same slabs, the same margin, the same glaze."),
        ))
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
                .gap(px(8.))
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
