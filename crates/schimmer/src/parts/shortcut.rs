//! A field that takes a key combination (a shortcut field): it shows the keys set ([`Kbd`]); focused, it waits for
//! the next combination pressed and takes it — a key with at least one modifier, or a function key alone, even one
//! the app has bound itself. Esc stops waiting and leaves it as it was, ⌫ empties it; Tab passes on as everywhere.
//! The app gets the combination as GPUI writes a key binding ("cmd-shift-k") and decides whether it may be used.

use std::rc::Rc;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::intercept::intercept_keys;
use super::{CONTROL_HEIGHT, DISABLED, Inert as _, Kbd, bounds, focus_of, grown};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// The room before its keys or words, px.
const SHORTCUT_LEAD: f32 = 10.;
/// Its least width, px: room for a few keys.
const SHORTCUT_MIN: f32 = 160.;

type Changed = Rc<dyn Fn(Option<SharedString>, &mut Window, &mut App)>;

/// A shortcut field.
#[derive(IntoElement)]
pub struct ShortcutField {
    id: ElementId,
    name: SharedString,
    keys: Option<SharedString>,
    empty: SharedString,
    waiting: SharedString,
    changed: Option<Changed>,
    disabled: bool,
}

impl ShortcutField {
    /// A field showing `keys` (`None`: no shortcut), named `name` for a screen reader ("Kurzbefehl für Suchen").
    /// `empty` stands in it while it holds none ("Kein Kurzbefehl"), `waiting` while it waits for keys
    /// ("Tasten drücken …").
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        keys: Option<SharedString>,
        empty: impl Into<SharedString>,
        waiting: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            keys,
            empty: empty.into(),
            waiting: waiting.into(),
            changed: None,
            disabled: false,
        }
    }

    /// Called with the combination pressed, or `None` when ⌫ emptied it.
    pub fn on_change(
        mut self,
        changed: impl Fn(Option<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.changed = Some(Rc::new(changed));
        self
    }

    /// Whether it takes no keys now.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// What a key pressed asks of a shortcut field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pressed {
    /// This combination, as a binding is written.
    Set(String),
    /// No shortcut.
    Clear,
    /// Leave it, and let the key go on (Tab, Esc, a lone letter).
    Pass,
}

/// What `keystroke` asks, written for `os`: a modifier with a key, or a function key, is a shortcut; ⌫ alone
/// empties; a key alone, or a modifier alone, is none.
pub(crate) fn pressed(keystroke: &Keystroke, os: OperatingSystem) -> Pressed {
    let key = keystroke.key.as_str();
    let modifiers = keystroke.modifiers;
    let held = modifiers.control
        || modifiers.alt
        || modifiers.platform
        || modifiers.function
        || modifiers.shift;
    let lone_modifier = matches!(
        key,
        "shift" | "control" | "alt" | "platform" | "function" | ""
    );
    let function_key =
        key.len() > 1 && key.starts_with('f') && key[1..].chars().all(|c| c.is_ascii_digit());
    if lone_modifier {
        return Pressed::Pass;
    }
    if !held {
        return match key {
            "backspace" | "delete" => Pressed::Clear,
            _ if function_key => Pressed::Set(keystroke.unparse(os)),
            _ => Pressed::Pass,
        };
    }
    // ⇧ alone with a letter types a capital: no shortcut.
    if !(modifiers.control || modifiers.alt || modifiers.platform || modifiers.function)
        && !function_key
    {
        return Pressed::Pass;
    }
    Pressed::Set(keystroke.unparse(os))
}

impl RenderOnce for ShortcutField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let usable = !self.disabled;
        let focus = focus_of(&self.id, window, cx).tab_stop(usable);
        let focused = usable && focus.is_focused(window);
        let changed = self.changed.clone();
        // Its keys come before anything bound to them: an app's own ⌘K is taken here, not done, while it waits.
        {
            let (focus, changed) = (focus.clone(), changed.clone());
            intercept_keys(
                (self.id.clone(), "keys"),
                window,
                cx,
                move |keystroke, window, cx| {
                    if !usable || !focus.is_focused(window) {
                        return false;
                    }
                    if keystroke.key == "escape" && !keystroke.modifiers.modified() {
                        // Esc stops the waiting and leaves the keys as they were.
                        window.blur(cx);
                        return true;
                    }
                    let keys = match pressed(keystroke, cx.platform_info().os) {
                        Pressed::Set(keys) => Some(SharedString::from(keys)),
                        Pressed::Clear => None,
                        Pressed::Pass => return false,
                    };
                    if let Some(changed) = &changed {
                        changed(keys, window, cx);
                    }
                    true
                },
            );
        }
        // While it waits it says so, beside the keys it holds: a combination pressed shows at once.
        let shown = div()
            .flex()
            .items_center()
            .gap(grown(SHORTCUT_LEAD))
            .children(self.keys.clone().map(Kbd::new))
            .when(self.keys.is_none() && !focused, |shown| {
                shown.child(div().text_color(palette.quiet).child(self.empty))
            })
            .when(focused, |shown| {
                shown.child(div().text_color(palette.quiet).child(self.waiting))
            });
        let spoken = match &self.keys {
            Some(keys) => SharedString::from(format!("{}: {}", self.name, keys)),
            None => self.name.clone(),
        };
        div()
            .id(self.id)
            .role(Role::TextInput)
            .aria_label(spoken)
            .flex()
            .items_center()
            .h(grown(CONTROL_HEIGHT))
            .min_w(grown(SHORTCUT_MIN))
            .pl(grown(SHORTCUT_LEAD))
            .pr(grown(SHORTCUT_LEAD))
            .rounded_full()
            .bg(palette.well)
            .border_1()
            .border_color(bounds(&palette))
            .text_sm()
            .when(!usable, |field| {
                field.inert().cursor_not_allowed().opacity(DISABLED)
            })
            .when(usable, |field| {
                let focus = focus.clone();
                field
                    .track_focus(&focus)
                    .cursor_pointer()
                    // A press on it is its own: it takes the focus to wait for keys.
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        window.focus(&focus, cx);
                        cx.stop_propagation();
                    })
            })
            .keyed_ring(focused, window, cx)
            .child(shown)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Keystroke, OperatingSystem};

    use super::{Pressed, pressed};

    fn press(source: &str) -> Pressed {
        let keystroke =
            Keystroke::parse_with_os(source, OperatingSystem::Mac).expect("a keystroke");
        pressed(&keystroke, OperatingSystem::Mac)
    }

    #[test]
    fn a_key_with_a_modifier_or_a_function_key_is_a_shortcut() {
        assert_eq!(press("cmd-shift-k"), Pressed::Set("cmd-shift-k".into()));
        assert_eq!(
            press("ctrl-alt-delete"),
            Pressed::Set("ctrl-alt-delete".into())
        );
        assert_eq!(press("f5"), Pressed::Set("f5".into()));
    }

    #[test]
    fn a_letter_alone_or_with_shift_is_typing_and_backspace_empties() {
        assert_eq!(press("k"), Pressed::Pass);
        assert_eq!(press("shift-k"), Pressed::Pass);
        assert_eq!(press("tab"), Pressed::Pass);
        assert_eq!(press("escape"), Pressed::Pass);
        assert_eq!(press("backspace"), Pressed::Clear);
    }
}
