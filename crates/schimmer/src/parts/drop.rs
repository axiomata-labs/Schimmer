//! A place to give files: a well with a dashed edge that says what it takes, and a key that opens the system's
//! dialog to choose them. Files dragged over it light its edge; let go, they are the app's. A click anywhere on it
//! opens the dialog as the key does; the key is its one stop for the Tab key, answering Enter and Space. What may be
//! given — which kinds, how many — the app decides when it gets the paths; Schimmer only asks the system for files
//! or folders, one or several. A dialog the system cannot open, or one left without a choice, gives nothing.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{DISABLED, Inert as _, Key, grown};
use crate::shell::Palette;

/// The room inside the well, and between its sign, words and key, px.
const DROP_PAD: f32 = 24.;
const DROP_GAP: f32 = 10.;
/// Its corner, px.
const DROP_CORNER: f32 = 18.;
/// How strongly its dashed edge shows at rest; files over it show it in full.
const DROP_EDGE: f32 = 0.28;
/// The side of its sign, px.
const DROP_SIGN: f32 = 28.;

type Given = Rc<dyn Fn(Vec<PathBuf>, &mut Window, &mut App)>;

/// Lets files dragged from another window be seen by what holds this, right after a key was pressed, too. GPUI takes
/// nothing for being under the pointer from a key on until the pointer moves, and files being dragged do not count as
/// that: who writes, goes to the Finder by the keys and drags a file back would let it go over nothing.
pub(super) fn sees_files_after_keys() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |_, (), window, _| {
            window.on_mouse_event(|event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture
                    && cx.has_active_drag()
                    && window.last_input_was_keyboard()
                {
                    let moved = PlatformInput::MouseMove(event.clone());
                    window.defer(cx, move |window, cx| {
                        window.dispatch_event(moved, cx);
                    });
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// What the system's dialog lets be chosen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DropTakes {
    /// One file.
    #[default]
    File,
    /// Several files.
    Files,
    /// One folder.
    Folder,
}

/// A place to give files.
#[derive(IntoElement)]
pub struct DropZone {
    id: ElementId,
    says: SharedString,
    key: SharedString,
    takes: DropTakes,
    given: Option<Given>,
    disabled: bool,
}

impl DropZone {
    /// A place that says `says` ("Bilder hierher ziehen") with a key `key` ("Datei wählen").
    pub fn new(
        id: impl Into<ElementId>,
        says: impl Into<SharedString>,
        key: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            says: says.into(),
            key: key.into(),
            takes: DropTakes::default(),
            given: None,
            disabled: false,
        }
    }

    /// What the dialog lets be chosen.
    pub fn takes(mut self, takes: DropTakes) -> Self {
        self.takes = takes;
        self
    }

    /// Called with the paths dropped on it or chosen in the dialog; never with none.
    pub fn on_files(
        mut self,
        given: impl Fn(Vec<PathBuf>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.given = Some(Rc::new(given));
        self
    }

    /// Whether it takes nothing now.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// Opens the system's dialog for what `takes` allows, and hands what was chosen to `given`.
fn choose(takes: DropTakes, given: Option<Given>, window: &mut Window, cx: &mut App) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: takes != DropTakes::Folder,
        directories: takes == DropTakes::Folder,
        multiple: takes == DropTakes::Files,
        prompt: None,
    });
    window
        .spawn(cx, async move |cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            if paths.is_empty() {
                return;
            }
            cx.update(|window, cx| {
                if let Some(given) = &given {
                    given(paths, window, cx);
                }
            })
            .ok();
        })
        .detach();
}

impl RenderOnce for DropZone {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        let usable = !self.disabled;
        let (takes, given) = (self.takes, self.given.clone());
        let edge = palette.ink.opacity(DROP_EDGE);
        let lit = palette.ink;
        let (on_click, on_drop) = (self.given.clone(), self.given);
        div()
            .id(self.id.clone())
            .role(Role::Group)
            .aria_label(self.says.clone())
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(grown(DROP_GAP))
            .p(grown(DROP_PAD))
            .rounded(grown(DROP_CORNER))
            .bg(palette.well)
            .border_1()
            .border_dashed()
            .border_color(edge)
            .text_color(palette.quiet)
            .text_sm()
            .when(!usable, |zone| {
                zone.inert().cursor_not_allowed().opacity(DISABLED)
            })
            .when(usable, |zone| {
                zone.cursor_pointer()
                    // A click on it is its own, and asks for files as its key does; the key keeps its own click.
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        choose(takes, on_click.clone(), window, cx);
                    })
                    .drag_over::<ExternalPaths>(move |style, _, _, _| style.border_color(lit))
                    .on_drop(move |paths: &ExternalPaths, window, cx| {
                        cx.stop_propagation();
                        let paths = paths.paths().to_vec();
                        if paths.is_empty() {
                            return;
                        }
                        if let Some(given) = &on_drop {
                            given(paths, window, cx);
                        }
                    })
            })
            .child(sees_files_after_keys())
            .child(
                Icon::new(IconName::File)
                    .size(grown(DROP_SIGN))
                    .text_color(palette.quiet),
            )
            .child(super::words("says", self.says))
            .child(
                Key::new((self.id, "choose"), self.key)
                    .disabled(!usable)
                    .on_click(move |_, window, cx| choose(takes, given.clone(), window, cx)),
            )
    }
}
