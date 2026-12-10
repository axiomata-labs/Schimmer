//! The app's menus, described once: menus of entries, each an action with its keys, ticked or not, usable or not.
//! From the one description come the key bindings, the system's menu bar on macOS, and — on Windows and Linux, which
//! have no bar of the app's own at the top of the screen — the [`MenuBar`] drawn in the window ([`bar`]). The keys a
//! hint shows — in a tooltip, a [`crate::parts::Kbd`], the command palette — are read back from the same bindings
//! ([`keys_of`]), so the hints never tell other keys than the menus. Keys are bound once, at the first [`set`] that
//! names them: give each entry its keys from the start — keys changed later are bound beside the old ones, which
//! still work.
//!
//! Keys are written as GPUI writes a binding ("secondary-s", "secondary-shift-z", "alt-up"); `secondary` is ⌘ on
//! macOS and Ctrl elsewhere. They are bound in the shell's context, as the undo keys are: a focused text field's own
//! keys (⌘C, ⌘Z) come first, and the app's only where the focus is inside the shell.

use std::any::TypeId;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::*;

use crate::parts::{MenuBar, MenuItem};

/// Whether the system shows the app's menus at the top of the screen: there, [`bar`] draws none in the window.
pub const NATIVE: bool = cfg!(target_os = "macos");

/// A menu: its name in the bar ("Datei") and its entries. On macOS the first menu is the app's own, named by the
/// system after the app whatever it is called here.
pub struct Menu {
    name: SharedString,
    entries: Vec<Entry>,
}

impl Menu {
    /// An empty menu named `name`.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            entries: Vec::new(),
        }
    }

    /// An entry at its end.
    pub fn entry(mut self, entry: Entry) -> Self {
        self.entries.push(entry);
        self
    }
}

/// An entry of a menu.
pub struct Entry(Kind);

enum Kind {
    Action {
        name: SharedString,
        action: Box<dyn Action>,
        keys: Option<SharedString>,
        checked: Option<bool>,
        disabled: bool,
        os: Option<OsAction>,
    },
    Separator,
    Submenu(Menu),
    Services(SharedString),
}

impl Entry {
    /// An entry named `name` ("Sichern") that dispatches `action` to where the focus is. Where nothing on the way
    /// from the focus answers the action, the entry cannot be taken.
    pub fn action(name: impl Into<SharedString>, action: impl Action) -> Self {
        Self(Kind::Action {
            name: name.into(),
            action: Box::new(action),
            keys: None,
            checked: None,
            disabled: false,
            os: None,
        })
    }

    /// The keys that take it too ("secondary-s"). An action bound elsewhere already — the undo keys — needs none:
    /// the menu shows the keys it has.
    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        if let Kind::Action { keys: own, .. } = &mut self.0 {
            *own = Some(keys.into());
        }
        self
    }

    /// Whether it wears a tick: a mode that is on or off. Only an entry given this is announced as one that can be
    /// ticked.
    pub fn checked(mut self, checked: bool) -> Self {
        if let Kind::Action { checked: own, .. } = &mut self.0 {
            *own = Some(checked);
        }
        self
    }

    /// Whether it cannot be taken, whatever the focus answers.
    pub fn disabled(mut self, disabled: bool) -> Self {
        if let Kind::Action { disabled: own, .. } = &mut self.0 {
            *own = disabled;
        }
        self
    }

    /// The system's own edit it stands for (cut, copy, paste, select all, undo, redo): on macOS a text field of the
    /// system — a sheet's, a dialog's — answers it too.
    pub fn os(mut self, os: OsAction) -> Self {
        if let Kind::Action { os: own, .. } = &mut self.0 {
            *own = Some(os);
        }
        self
    }

    /// A line between entries.
    pub fn separator() -> Self {
        Self(Kind::Separator)
    }

    /// A menu inside the menu. Drawn in the window, its entries stand in the menu after a line.
    pub fn submenu(menu: Menu) -> Self {
        Self(Kind::Submenu(menu))
    }

    /// The system's services, named `name` ("Dienste"): macOS only; drawn in the window it is left out.
    pub fn services(name: impl Into<SharedString>) -> Self {
        Self(Kind::Services(name.into()))
    }
}

/// Keys that could not be read.
#[derive(Debug)]
pub struct BadKeys {
    /// The keys as they were written.
    pub keys: SharedString,
    /// The name of the entry they belong to.
    pub entry: SharedString,
}

impl std::fmt::Display for BadKeys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the keys \"{}\" of \"{}\" cannot be read",
            self.keys, self.entry
        )
    }
}

impl std::error::Error for BadKeys {}

/// The menus as last set, for the bar drawn in the window, and the bindings made already: setting the menus again
/// — a tick changed — binds no key twice.
#[derive(Default)]
struct Installed {
    menus: Rc<Vec<Menu>>,
    /// Each binding made: the action — its data too — and its keys.
    bound: Vec<(Box<dyn Action>, SharedString)>,
}

impl Global for Installed {}

/// Sets the app's menus: binds the keys of entries not bound before, gives macOS its menu bar, and keeps them for the
/// bar drawn in the window. Call it at the start and again whenever a tick or a usable entry changes.
///
/// # Errors
/// When an entry's keys cannot be read: no key of any entry is bound then, and the menus stay as they were.
pub fn set(menus: Vec<Menu>, cx: &mut App) -> Result<(), BadKeys> {
    // The shell's context is one plain name: it always parses. Bound without it, the keys would win over a focused
    // field's own (`undo.rs`).
    let context = Some(Rc::new(
        KeyBindingContextPredicate::parse(crate::shell::CONTEXT)
            .expect("the shell's context is one plain name"),
    ));
    let mut bindings = Vec::new();
    let mut made: Vec<(Box<dyn Action>, SharedString)> = Vec::new();
    for (name, action, keys) in actions(&menus) {
        let Some(keys) = keys else { continue };
        let before = |(done, done_keys): &(Box<dyn Action>, SharedString)| {
            done_keys == keys && done.partial_eq(action)
        };
        let bound = cx
            .try_global::<Installed>()
            .is_some_and(|installed| installed.bound.iter().any(before));
        if bound || made.iter().any(before) {
            continue;
        }
        let binding =
            KeyBinding::load(keys, action.boxed_clone(), context.clone(), false, None, cx)
                .map_err(|_| BadKeys {
                    keys: keys.clone(),
                    entry: name.clone(),
                })?;
        bindings.push(binding);
        made.push((action.boxed_clone(), keys.clone()));
    }
    cx.bind_keys(bindings);
    cx.set_menus(menus.iter().map(native));
    let installed = cx.default_global::<Installed>();
    installed.bound.extend(made);
    installed.menus = Rc::new(menus);
    cx.refresh_windows();
    Ok(())
}

/// Every action entry of `menus`, those of submenus too: its name, its action and its keys.
fn actions(menus: &[Menu]) -> Vec<(&SharedString, &dyn Action, Option<&SharedString>)> {
    fn walk<'a>(
        entries: &'a [Entry],
        into: &mut Vec<(&'a SharedString, &'a dyn Action, Option<&'a SharedString>)>,
    ) {
        for entry in entries {
            match &entry.0 {
                Kind::Action {
                    name, action, keys, ..
                } => into.push((name, action.as_ref(), keys.as_ref())),
                Kind::Submenu(menu) => walk(&menu.entries, into),
                Kind::Separator | Kind::Services(_) => {}
            }
        }
    }
    let mut all = Vec::new();
    for menu in menus {
        walk(&menu.entries, &mut all);
    }
    all
}

/// `menu` as GPUI hands it to the system.
fn native(menu: &Menu) -> gpui_kit::Menu {
    gpui_kit::Menu::new(menu.name.clone()).items(menu.entries.iter().map(|entry| match &entry.0 {
        Kind::Action {
            name,
            action,
            checked,
            disabled,
            os,
            ..
        } => {
            // Built as the variant itself: GPUI's constructors take an action by type, these are boxed.
            let item = gpui_kit::MenuItem::Action {
                name: name.clone(),
                action: action.boxed_clone(),
                os_action: *os,
                checked: false,
                disabled: false,
            };
            item.checked(checked.unwrap_or(false)).disabled(*disabled)
        }
        Kind::Separator => gpui_kit::MenuItem::separator(),
        Kind::Submenu(menu) => gpui_kit::MenuItem::submenu(native(menu)),
        Kind::Services(name) => {
            gpui_kit::MenuItem::os_submenu(name.clone(), SystemMenuType::Services)
        }
    }))
}

/// The system this runs on, as GPUI writes its keys.
const SYSTEM: OperatingSystem = if cfg!(target_os = "macos") {
    OperatingSystem::Mac
} else if cfg!(target_os = "windows") {
    OperatingSystem::Windows
} else {
    OperatingSystem::Linux
};

/// The keys bound to `action`, written as GPUI writes a binding ("cmd-shift-z" on macOS, "ctrl-y" elsewhere) — for
/// a [`crate::parts::Kbd`], a tooltip's keys, a command in the palette. The binding that wins is shown: the last one
/// made. Keys pressed one after another are not shown; `None` where none is bound.
pub fn keys_of(action: &dyn Action, cx: &App) -> Option<SharedString> {
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    keymap
        .bindings_for_action(action)
        .rfind(|binding| binding.keystrokes().len() == 1)
        .map(|binding| binding.keystrokes()[0].unparse(SYSTEM).into())
}

/// The app's menus drawn in the window, on systems without a menu bar of the app's own; `None` on macOS. `name` is
/// what a screen reader calls it ("Menüs"). An entry the focus does not answer cannot be taken, as in the system's.
///
/// The bar asks, and dispatches to, where the focus is when it is used — a title or an item of its own: an app
/// answers its menus' actions at the shell's root or above it (`on_action`, or `cx.on_action` for the whole app),
/// where both the bar and the work lie, not on a panel beside the bar.
pub fn bar(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> Option<MenuBar> {
    if NATIVE {
        return None;
    }
    Some(drawn(id, name, window, cx))
}

/// The windows that have shown a frame: only a frame shown can be asked what the focus answers.
#[derive(Default)]
struct Shown(HashSet<WindowId>);

impl Global for Shown {}

/// Whether `window` can be asked what the focus answers. GPUI asks the frame shown last, and before the first one
/// there is none — asking then fails. Until then every entry counts as usable, and the window is drawn again once
/// its first frame stands.
fn askable(window: &mut Window, cx: &mut App) -> bool {
    let id = window.window_handle().window_id();
    if cx
        .try_global::<Shown>()
        .is_some_and(|shown| shown.0.contains(&id))
    {
        return true;
    }
    window.on_next_frame(move |window, cx| {
        cx.default_global::<Shown>().0.insert(id);
        window.refresh();
    });
    false
}

/// Whether the focus answers an action.
type Answers<'a> = dyn Fn(&dyn Action) -> bool + 'a;

/// The bar drawn in the window, whatever the system — [`bar`] without the question: for a catalog that shows it, or
/// an app that wants its menus in the window on macOS too.
pub fn drawn(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> MenuBar {
    let askable = askable(window, cx);
    let window: &Window = window;
    // The app's own listeners count too; GPUI lists them among what is available, built without data.
    let listed: Vec<TypeId> = if askable {
        window
            .available_actions(cx)
            .iter()
            .map(|action| action.as_any().type_id())
            .collect()
    } else {
        Vec::new()
    };
    // An action with data is asked as itself: the list holds only what can be built without.
    let answers = |action: &dyn Action| {
        window.is_action_available(action, cx) || listed.contains(&action.as_any().type_id())
    };
    let answered: Option<&Answers> = askable.then_some(&answers);
    let menus = cx
        .try_global::<Installed>()
        .map(|installed| Rc::clone(&installed.menus))
        .unwrap_or_default();
    let mut bar = MenuBar::new(id, name);
    for menu in menus.iter() {
        let mut items = Vec::new();
        flattened(&menu.entries, false, answered, cx, &mut items);
        bar = bar.menu(menu.name.clone(), items.into_iter().map(|(item, _)| item));
    }
    let taken = Rc::clone(&menus);
    bar.on_take(move |menu, item, window, cx| {
        let Some(menu) = taken.get(menu) else { return };
        let mut items = Vec::new();
        flattened(&menu.entries, false, None, cx, &mut items);
        if let Some((_, Some(action))) = items.into_iter().nth(item) {
            window.dispatch_action(action, cx);
        }
    })
}

/// The entries of a menu as the drawn bar's items, each with its action: a line or a submenu marks the item after
/// it, the system's services are left out. An entry the focus has not `answered` cannot be taken.
fn flattened(
    entries: &[Entry],
    mut divided: bool,
    answered: Option<&Answers>,
    cx: &App,
    into: &mut Vec<(MenuItem, Option<Box<dyn Action>>)>,
) {
    for entry in entries {
        match &entry.0 {
            Kind::Action {
                name,
                action,
                checked,
                disabled,
                ..
            } => {
                let usable =
                    !*disabled && answered.is_none_or(|answered| answered(action.as_ref()));
                let mut item = MenuItem::new(name.clone()).disabled(!usable);
                if let Some(checked) = checked {
                    item = item.checked(*checked);
                }
                if let Some(keys) = keys_of(action.as_ref(), cx) {
                    item = item.keys(keys);
                }
                if divided && !into.is_empty() {
                    item = item.divided();
                }
                divided = false;
                into.push((item, Some(action.boxed_clone())));
            }
            Kind::Separator => divided = true,
            Kind::Submenu(menu) => {
                flattened(&menu.entries, true, answered, cx, into);
                divided = true;
            }
            Kind::Services(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui_kit::{
        AppContext as _, Context, FocusHandle, InteractiveElement as _, IntoElement, KeyDownEvent,
        KeyUpEvent, Keystroke, ParentElement as _, Render, TestAppContext, VisualTestContext,
        Window, WindowOptions, actions, div,
    };

    use super::{Entry, Menu, drawn, flattened, keys_of, set};
    use crate::testing::Opened as _;

    actions!(menus_test, [Save, Grid, Quit]);

    /// Presses `keys` one after another, each down and up: a key clicks as it comes up.
    fn press(visual: &mut VisualTestContext, keys: &[&'static str]) {
        for key in keys {
            let keystroke = Keystroke::parse(key).expect("a key the test names");
            visual.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            visual.simulate_event(KeyUpEvent { keystroke });
            visual.run_until_parked();
        }
    }

    /// The keys of "secondary-s" on the system the test runs on.
    const SAVE_KEYS: &str = if cfg!(target_os = "macos") {
        "cmd-s"
    } else {
        "ctrl-s"
    };

    fn menus(grid: bool) -> Vec<Menu> {
        vec![
            Menu::new("Katalog")
                .entry(Entry::services("Dienste"))
                .entry(Entry::separator())
                .entry(Entry::action("Beenden", Quit).keys("secondary-q")),
            Menu::new("Datei")
                .entry(Entry::action("Sichern", Save).keys("secondary-s"))
                .entry(Entry::separator())
                .entry(Entry::submenu(
                    Menu::new("Ansicht").entry(Entry::action("Raster", Grid).checked(grid)),
                )),
        ]
    }

    /// A shell's context answering Save and Grid, not Quit.
    struct Answers {
        focus: FocusHandle,
        saved: Rc<Cell<usize>>,
        grids: Rc<Cell<usize>>,
    }

    impl Render for Answers {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (saved, grids) = (Rc::clone(&self.saved), Rc::clone(&self.grids));
            let bar = drawn("bar", "Menüs", window, cx);
            div()
                .key_context(crate::shell::CONTEXT)
                .track_focus(&self.focus)
                .on_action(move |_: &Save, _, _| saved.set(saved.get() + 1))
                .on_action(move |_: &Grid, _, _| grids.set(grids.get() + 1))
                .child(bar)
        }
    }

    #[gpui_kit::test]
    fn the_keys_of_an_entry_are_bound_once_and_read_back_for_hints(cx: &mut TestAppContext) {
        cx.update(|cx| {
            set(menus(false), cx).expect("the keys can be read");
            set(menus(true), cx).expect("the keys can be read");
            assert_eq!(keys_of(&Save, cx).as_deref(), Some(SAVE_KEYS));
            assert_eq!(
                cx.key_bindings()
                    .borrow()
                    .bindings_for_action(&Save)
                    .count(),
                1
            );
            assert_eq!(keys_of(&Grid, cx), None, "an entry without keys binds none");
        });
    }

    #[gpui_kit::test]
    fn keys_that_cannot_be_read_bind_nothing(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let bad = vec![
                Menu::new("Datei")
                    .entry(Entry::action("Sichern", Save).keys("secondary-s"))
                    .entry(Entry::action("Beenden", Quit).keys("secondary-nokey-q")),
            ];
            let err = set(bad, cx).expect_err("an unknown modifier cannot be read");
            assert_eq!(err.entry.as_ref(), "Beenden");
            assert_eq!(keys_of(&Save, cx), None, "nothing was bound");
        });
    }

    #[gpui_kit::test]
    fn the_drawn_bar_takes_what_the_focus_answers_and_its_keys_work_in_the_shell(
        cx: &mut TestAppContext,
    ) {
        let saved = Rc::new(Cell::new(0));
        let kept = Rc::clone(&saved);
        let grids = Rc::new(Cell::new(0));
        let kept_grids = Rc::clone(&grids);
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                set(menus(true), cx).expect("the keys can be read");
                gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                    cx.new(|cx| {
                        let focus = cx.focus_handle();
                        window.focus(&focus, cx);
                        Answers {
                            focus,
                            saved: kept,
                            grids: kept_grids,
                        }
                    })
                })
            })
            .opened(cx)
            .0;
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            let menus = menus(true);
            let answers = |action: &dyn gpui_kit::Action| window.is_action_available(action, cx);
            let answered: &dyn Fn(&dyn gpui_kit::Action) -> bool = &answers;
            let mut file = Vec::new();
            flattened(&menus[1].entries, false, Some(answered), cx, &mut file);
            let shown: Vec<_> = file
                .iter()
                .map(|(item, _)| {
                    (
                        item.label.as_ref(),
                        item.disabled,
                        item.divided,
                        item.checked,
                    )
                })
                .collect();
            assert_eq!(
                shown,
                vec![
                    ("Sichern", false, false, None),
                    ("Raster", false, true, Some(true))
                ],
                "the submenu's entries stand after a line, ticked as given"
            );
            assert_eq!(file[0].0.keys.as_deref(), Some(SAVE_KEYS));

            let mut app = Vec::new();
            flattened(&menus[0].entries, false, Some(answered), cx, &mut app);
            assert_eq!(app.len(), 1, "the services are the system's: left out");
            assert!(
                app[0].0.disabled,
                "nothing on the way from the focus answers Quit"
            );
            assert!(
                !app[0].0.divided,
                "a line before the first item draws nothing"
            );
        })
        .unwrap();

        cx.simulate_keystrokes(window, SAVE_KEYS);
        assert_eq!(
            saved.get(),
            1,
            "the entry's keys work where the focus is in the shell"
        );

        // Through the drawn bar: Tab to "Katalog", Tab to "Datei", Enter opens it, Enter takes "Sichern".
        // A key clicks as Enter comes up, as a button of the system does: down and up are sent.
        let mut visual = VisualTestContext::from_window(window, cx);
        press(&mut visual, &["tab", "tab", "enter", "enter"]);
        assert_eq!(
            saved.get(),
            2,
            "the drawn bar dispatches the entry's action to the focus"
        );

        // Back on "Datei": the submenu's entry after its line is the second item, and takes its own action.
        press(&mut visual, &["enter", "down", "enter"]);
        assert_eq!(
            (saved.get(), grids.get()),
            (2, 1),
            "the item after a line maps to its own entry"
        );
    }
}
