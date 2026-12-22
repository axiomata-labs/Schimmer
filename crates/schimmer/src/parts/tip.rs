//! The tooltip: a small sheet that names what the pointer rests on — a key that is only its sign, a chip's ×, a page
//! in the folded rail — and, where it has one, the keys that do the same ([`Kbd`]). Drawn by Schimmer on gpui-base's
//! unstyled tooltip, which says "tooltip" to a screen reader; when it shows and where it stands is GPUI's. It fades in
//! as an overlay comes ([`crate::motion::comes`]), and stays away while a menu is open in its window.
//!
//! An element takes it as GPUI's tooltips are taken: `.tooltip(tip("Löschen"))`, or
//! `.tooltip(move |window, cx| Tip::new(name.clone()).keys("cmd-backspace").build(window, cx))`.

use gpui_kit::base::Tooltip as BaseTooltip;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::menu::menu_open;
use super::overlay::sheet;
use super::{Kbd, grown};
use crate::motion::comes;
use crate::shell::Palette;

/// The room round its words and between its words and its keys, px.
const TIP_PAD_X: f32 = 10.;
const TIP_PAD_Y: f32 = 5.;
const TIP_GAP: f32 = 10.;
/// Its corner, px: smaller than a sheet's, as it is smaller.
const TIP_CORNER: f32 = 10.;
/// How far it stays from what it names, px.
const TIP_OFFSET: f32 = 8.;
/// The widest it gets before its words wrap, px.
const TIP_MAX: f32 = 320.;

/// A tooltip's view.
pub struct Tip {
    text: SharedString,
    keys: Option<SharedString>,
}

impl Tip {
    /// A tooltip that says `text`.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            keys: None,
        }
    }

    /// The keys that do the same, as a key binding is written ("cmd-shift-k", see [`Kbd::new`]).
    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.keys = Some(keys.into());
        self
    }

    /// The view an element's `.tooltip(..)` asks for.
    pub fn build(self, _window: &mut Window, cx: &mut App) -> AnyView {
        cx.new(|_| self).into()
    }
}

impl Render for Tip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // GPUI shows a tooltip it was already waiting to show even where a menu has opened over its element since:
        // it asks only whether the pointer is within the element, not what lies on top.
        if menu_open(window, cx) {
            return div();
        }
        let palette = Palette::of(cx);
        // The wrapper keeps the sheet off the pointer and off what it names: GPUI places the view's own box there.
        // A tooltip lies beside the window's root, not in it, so it takes the typeface itself.
        div()
            .font_family(cx.theme().font_family.clone())
            .p(grown(TIP_OFFSET))
            .child(
                BaseTooltip::new("schimmer-tip").child(comes(
                    "schimmer-tip-comes",
                    sheet(&palette)
                        .debug_selector(|| "tip".into())
                        .rounded(grown(TIP_CORNER))
                        .flex()
                        .items_center()
                        .gap(grown(TIP_GAP))
                        .max_w(grown(TIP_MAX))
                        .px(grown(TIP_PAD_X))
                        .py(grown(TIP_PAD_Y))
                        .text_sm()
                        .child(
                            // GPUI lays a tooltip out as narrow as it can be, which for words is their whole line:
                            // only told that they may be narrower do they wrap at the sheet's edge.
                            div()
                                .min_w_0()
                                .debug_selector(|| "tip-words".into())
                                .child(self.text.clone()),
                        )
                        .when_some(self.keys.clone(), |sheet, keys| sheet.child(Kbd::new(keys))),
                    cx,
                )),
            )
    }
}

/// What `.tooltip(..)` takes for a tooltip that says `text`.
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| Tip::new(text.clone()).build(window, cx)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::Duration;

    use gpui_kit::assets::IconName;
    use gpui_kit::{
        AppContext as _, Context, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
        ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, TestAppContext,
        VisualTestContext, Window, WindowOptions, div, point, px,
    };

    use super::Tip;
    use crate::parts::{ContextMenu, DropdownKey, MenuItem, Picker};
    use crate::testing::Opened as _;

    /// Longer than GPUI waits before it shows a tooltip.
    const WAITED: Duration = Duration::from_secs(1);
    /// Two lines, the second wider than a tooltip gets.
    const LONG: &str = "First question\n22.12.2026 15:00 · some-vendor/some-long-model-name-1017 · 0.0042 $ in all";

    /// Things that have a tooltip: a row with a context menu, a key with a menu, and rows with much to say;
    /// and a picker, locked while the cell says so.
    struct Page(Rc<Cell<bool>>);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let row = |name: &'static str, tip: fn() -> Tip| {
                div()
                    .id(name)
                    .debug_selector(move || name.into())
                    .w(px(300.))
                    .h(px(40.))
                    .tooltip(move |window, cx| tip().build(window, cx))
            };
            div()
                .flex()
                .flex_col()
                .items_start()
                .child(ContextMenu::new(
                    "context",
                    row("row", || Tip::new("A row")),
                    [MenuItem::new("Rename"), MenuItem::new("Delete")],
                ))
                .child(
                    div().debug_selector(|| "more".into()).child(
                        DropdownKey::new("more", "", [MenuItem::new("Rename")])
                            .icon(IconName::Ellipsis)
                            .wordless("More")
                            .bare(),
                    ),
                )
                .child(
                    div().debug_selector(|| "picker".into()).child(
                        Picker::new("picker", "Voice", ["Anna", "Ben"])
                            .disabled(self.0.get())
                            .on_pick(|_, _, _| {}),
                    ),
                )
                .child(row("long", || Tip::new(LONG)))
                .child(row("long-keys", || Tip::new(LONG).keys("cmd-shift-p")))
        }
    }

    fn opened(locked: &Rc<Cell<bool>>, cx: &mut TestAppContext) -> VisualTestContext {
        let locked = Rc::clone(locked);
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                gpui_kit::open_window(WindowOptions::default(), cx, |_, cx| {
                    cx.new(|_| Page(locked))
                })
            })
            .opened(cx)
            .0;
        let visual = VisualTestContext::from_window(window, cx);
        visual.run_until_parked();
        visual
    }

    /// Moves the pointer to the middle of `name`.
    fn point_at(name: &'static str, visual: &mut VisualTestContext) {
        let middle = visual.debug_bounds(name).expect("it is drawn").center();
        visual.simulate_mouse_move(middle, None, Modifiers::none());
    }

    /// Presses `button` where the pointer rests on `name`, and lets it go.
    fn press(name: &'static str, button: MouseButton, visual: &mut VisualTestContext) {
        let middle = visual.debug_bounds(name).expect("it is drawn").center();
        visual.simulate_mouse_down(middle, button, Modifiers::none());
        visual.simulate_mouse_up(middle, button, Modifiers::none());
    }

    /// Whether a tooltip is drawn once the pointer has rested.
    fn told(visual: &mut VisualTestContext) -> bool {
        visual.executor().advance_clock(WAITED);
        visual.run_until_parked();
        visual.debug_bounds("tip").is_some()
    }

    #[gpui_kit::test]
    fn a_tooltip_waited_for_stays_away_while_a_context_menu_is_open(cx: &mut TestAppContext) {
        let mut visual = opened(&Rc::default(), cx);
        point_at("row", &mut visual);
        assert!(told(&mut visual), "without a menu it comes");

        press("row", MouseButton::Right, &mut visual);
        assert!(!told(&mut visual), "a press takes one that is shown");

        // Away and back, so that it is waited for again, and the menu asked for before it came.
        visual.simulate_keystrokes("escape");
        visual.simulate_mouse_move(point(px(900.), px(700.)), None, Modifiers::none());
        assert!(!told(&mut visual));
        point_at("row", &mut visual);
        press("row", MouseButton::Right, &mut visual);
        assert!(!told(&mut visual), "it does not come over the menu");
        // Beside the menu, still over the row.
        let row = visual.debug_bounds("row").expect("it is drawn");
        visual.simulate_mouse_move(row.origin + point(px(5.), px(5.)), None, Modifiers::none());
        assert!(!told(&mut visual), "nor beside it");

        visual.simulate_keystrokes("escape");
        point_at("row", &mut visual);
        assert!(told(&mut visual), "the menu closed, it comes again");
    }

    #[gpui_kit::test]
    fn a_key_s_tooltip_stays_away_while_its_menu_is_open(cx: &mut TestAppContext) {
        let mut visual = opened(&Rc::default(), cx);
        point_at("more", &mut visual);
        press("more", MouseButton::Left, &mut visual);
        assert!(!told(&mut visual));
    }

    #[gpui_kit::test]
    fn a_picker_locked_while_open_closes_and_lets_tooltips_come_again(cx: &mut TestAppContext) {
        let locked = Rc::new(Cell::new(false));
        let mut visual = opened(&locked, cx);
        press("picker", MouseButton::Left, &mut visual);
        point_at("row", &mut visual);
        assert!(!told(&mut visual), "its menu is open");

        locked.set(true);
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
        visual.simulate_mouse_move(point(px(900.), px(700.)), None, Modifiers::none());
        point_at("row", &mut visual);
        assert!(told(&mut visual), "its menu went with it");
    }

    #[gpui_kit::test]
    fn long_words_wrap_inside_the_tooltip(cx: &mut TestAppContext) {
        let mut visual = opened(&Rc::default(), cx);
        for name in ["long", "long-keys"] {
            point_at(name, &mut visual);
            assert!(told(&mut visual));
            let sheet = visual.debug_bounds("tip").expect("it is drawn");
            let words = visual.debug_bounds("tip-words").expect("they are drawn");
            assert!(
                words.right() < sheet.right() && words.bottom() < sheet.bottom(),
                "{name}: the words {words:?} stay inside the sheet {sheet:?}"
            );
            let line = visual.update(|window, _| window.line_height());
            assert!(
                words.size.height > line * 2.,
                "{name}: the second line wraps"
            );
        }
    }
}
