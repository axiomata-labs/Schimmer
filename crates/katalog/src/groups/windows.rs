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
        title: "Fenster",
        icon: IconName::WindowRestore,
        lead: "Mehr als ein Fenster, die Einstellungen, ein Blatt, die Datei-Dialoge des Systems.",
        source: include_str!("windows.rs"),
        entries: vec![
            Entry {
                title: "Fenster",
                about: "Ein weiteres Fenster im selben Look; die Einstellungen öffnen sich nur einmal.",
                states: vec![
                    state!("Zweites Fenster", second_window),
                    state!("Einstellungen", settings),
                ],
            },
            Entry {
                title: "Menüs",
                about: "Einmal beschrieben: die Menüleiste des Systems auf dem Mac, diese Leiste auf Linux und \
                        Windows, die Kürzel in Tooltip und Taste.",
                states: vec![
                    state!("Menüleiste", app_menus),
                    state!("Kürzel", shortcut_hints),
                ],
            },
            Entry {
                title: "Blatt",
                about: "Kommt von oben über die abgedunkelte Seite; Tab bleibt darin, Esc schließt.",
                states: vec![state!("Blatt", sheet)],
            },
            Entry {
                title: "Datei-Dialoge",
                about: "Die Dialoge des Systems: Dateien öffnen, einen Ordner wählen, sichern unter.",
                states: vec![state!("Öffnen und Sichern", file_dialogs)],
            },
        ],
    }
}

fn second_window(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("second-window", "Neues Fenster")
        .on_click(|_, window, cx| window.dispatch_action(Box::new(NewWindow), cx))
        .into_any_element()
}

fn settings(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("settings-window", "Einstellungen …")
        .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx))
        .into_any_element()
}

fn app_menus(_: &Ctx, window: &mut Window, cx: &mut App) -> AnyElement {
    // On macOS the same menus stand at the top of the screen; `menus::bar` draws none there.
    menus::drawn("app-menus", "Menüs", window, cx).into_any_element()
}

fn shortcut_hints(_: &Ctx, _: &mut Window, cx: &mut App) -> AnyElement {
    let keys = menus::keys_of(&NewWindow, cx);
    let key = Key::new("hinted", "Neues Fenster")
        .tooltip("Öffnet ein Fenster")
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
        .title("Zweites Fenster");
    if let Err(err) = window::open(&opening, cx, |_, cx| cx.new(|_| Second)) {
        show_toast(
            Toast::new(format!("Kein Fenster: {err}"), "Meldung schließen"),
            cx,
        );
    }
}

/// Opens the settings window, or brings it to the front.
pub fn open_settings(cx: &mut App) {
    let opening = Opening::settings().title("Einstellungen");
    let opened = window::open_once("settings", &opening, cx, |_, cx| {
        cx.new(|_| Settings { capture: true })
    });
    if let Err(err) = opened {
        show_toast(
            Toast::new(format!("Kein Fenster: {err}"), "Meldung schließen"),
            cx,
        );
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
        .child(Key::new("sheet-key", "Neues Projekt …").on_click(move |_, _, cx| open((), cx)))
        .child(
            Sheet::new("sheet", "Neues Projekt")
                .content(
                    v_flex()
                        .gap(px(12.))
                        .child("Ein Projekt hält die Stimmen und Sätze eines Hörspiels.")
                        .child(TextField::new(&ctx.store.project).name("Name des Projekts")),
                )
                .key(Key::new("sheet-cancel", "Abbrechen").on_click(move |_, _, cx| keep((), cx)))
                .key(
                    Key::new("sheet-make", "Anlegen")
                        .primary()
                        .on_click(move |_, _, cx| {
                            let name = project.read(cx).value();
                            show_toast(
                                Toast::new(format!("„{name}“ angelegt."), "Meldung schließen"),
                                cx,
                            );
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
                .child(
                    Key::new("open-files", "Öffnen …").on_click(move |_, _, cx| {
                        let opened = opened.clone();
                        files::open(&Pick::file().many(), cx, move |answer, cx| {
                            opened(said(answer), cx)
                        });
                    }),
                )
                .child(
                    Key::new("open-folder", "Ordner wählen …").on_click(move |_, _, cx| {
                        let folder = folder.clone();
                        files::open(&Pick::folder().prompt("Wählen"), cx, move |answer, cx| {
                            folder(said(answer), cx)
                        });
                    }),
                )
                .child(
                    Key::new("save-as", "Sichern unter …").on_click(move |_, _, cx| {
                        let saved = saved.clone();
                        let home = std::env::home_dir()
                            .or_else(|| std::env::current_dir().ok())
                            .unwrap_or_default();
                        files::save(&home, Some("Hörspiel.txt"), cx, move |answer, cx| {
                            saved(said(answer.map(|path| path.map(|path| vec![path]))), cx)
                        });
                    }),
                ),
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
        Ok(None) => vec!["Abgebrochen.".into()],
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
                .child(div().text_lg().child("Ein zweites Fenster"))
                .child("Dieselben Platten, derselbe Rand, dieselbe Glasur."),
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
                .child(div().text_lg().child("Allgemein"))
                .child(
                    SettingRow::new("Mitschnitt")
                        .detail("Hält fest, was gesprochen wird.")
                        .control(
                            Switch::new("capture", "Mitschnitt")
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
