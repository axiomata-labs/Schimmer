//! A picture in place of a block of code in Markdown: a diagram, a formula, whatever an app draws from what is written
//! there ([`Markdown::code_pictures`](super::Markdown::code_pictures)). Schimmer knows no such language: it asks the
//! app for each block and shows what it has — the code while the picture is still drawn, with a quiet sign in its
//! corner; the picture on the code's ground, in its own size and never larger than there is room; or the code with a
//! line under it that says why there is none.
//!
//! A picture opens with a click, Enter or Space. A key in its corner, which names the language, shows its code in its
//! place, and the picture again; the copy key copies the code. Where something is looked for and stands in its code,
//! the code is shown as long as it is looked for: in a picture nothing can be marked. Chosen with the text round it, it
//! is chosen as a whole and copied as its code.

use std::rc::Rc;

use gpui_kit::base::Button as BaseButton;
use gpui_kit::*;

use super::code::{copied_lines, on_ground};
use super::picture::{Fit, Shown, framed};
use super::selecting::{Piece, is_choosing, whole};
use super::sign::{PICTURE, SOURCE};
use super::{CONTROL_HEIGHT, CodeView, CopyKey, Key, Spinner, focus_of, grown, grown_px, words};
use crate::lang;
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// How much of the window's height a picture takes at most: what it belongs to stays in sight beside it.
const WINDOW_SHARE: f32 = 0.6;
/// A picture's corner, px.
const CORNER: f32 = 6.;
/// The room between a block of code and the words that say why it has no picture, px, and how many lines they take at
/// most: they may come from whatever draws the pictures, not from the app.
const REASON_GAP: f32 = 6.;
const REASON_LINES: usize = 3;

type Asks = Rc<dyn Fn(&str, &str, &mut App) -> Option<CodePicture>>;
type Opens = Rc<dyn Fn(&str, &str, &mut Window, &mut App)>;

/// What an app shows in place of a block of code ([`Markdown::code_pictures`](super::Markdown::code_pictures)).
#[derive(Clone)]
pub enum CodePicture {
    /// It is still being drawn: the code stands there, with a quiet sign in its corner.
    Drawing,
    /// The picture, best made with [`CodePicture::drawn`].
    Drawn {
        /// Where it comes from: the source a [`LightBox`](super::LightBox) takes, too.
        source: ImageSource,
        /// Its own size, px at the words' own size: it grows with them.
        size: Size<f32>,
        /// What it shows, for a screen reader.
        name: SharedString,
    },
    /// It cannot be drawn: the code stands there, and under it why, in a few words.
    Failed(SharedString),
}

impl CodePicture {
    /// The picture from `source`, `width` to `height` px large at the words' own size and called `name` for a screen
    /// reader ("Flussdiagramm: Anmeldung"). It lies on the ground code lies on, so it is best without a ground of its
    /// own; with pixels for twice its size it stays sharp on a dense screen.
    pub fn drawn(
        source: impl Into<ImageSource>,
        width: f32,
        height: f32,
        name: impl Into<SharedString>,
    ) -> Self {
        Self::Drawn {
            source: source.into(),
            size: size(width, height),
            name: name.into(),
        }
    }
}

/// How the pictures of code are asked for, and what opens one.
#[derive(Clone)]
pub(super) struct CodePictures {
    asks: Asks,
    opens: Opens,
}

impl CodePictures {
    pub(super) fn new(
        asks: impl Fn(&str, &str, &mut App) -> Option<CodePicture> + 'static,
        opens: impl Fn(&str, &str, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            asks: Rc::new(asks),
            opens: Rc::new(opens),
        }
    }

    /// What the app has for `code` written in `language`.
    pub(super) fn ask(&self, language: &str, code: &str, cx: &mut App) -> Option<CodePicture> {
        (self.asks)(language, code, cx)
    }
}

/// A block of code in Markdown whose app draws pictures. It draws the code itself, not as a part in it: a part's name
/// is in the path GPUI keeps the focus under, and the keys would lose it as a picture comes and as it is turned.
#[derive(IntoElement)]
pub(super) struct PicturedCode {
    pub(super) id: ElementId,
    pub(super) language: SharedString,
    pub(super) code: SharedString,
    /// What the app has for it.
    pub(super) picture: Option<CodePicture>,
    pub(super) pictures: CodePictures,
    /// Whether what is looked for stands in the code.
    pub(super) found: bool,
    /// How the code is joined to what stands before it when both are copied.
    pub(super) begins: Piece,
    pub(super) copy: Option<(SharedString, SharedString)>,
    pub(super) flat: bool,
    /// The code itself, drawn.
    pub(super) view: CodeView,
}

/// The size a picture of `own` px is shown in, its sides kept to each other: its own, or as high as `most`. None where
/// it has no size, or no room.
fn shown_size(own: Size<f32>, most: f32) -> Option<Size<f32>> {
    let has_size = |side: f32| side.is_finite() && side > 0.;
    (has_size(own.width) && has_size(own.height) && has_size(most)).then(|| {
        let scale = (most / own.height).min(1.);
        own.map(|side| side * scale)
    })
}

impl RenderOnce for PicturedCode {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Asked for whatever the app has: it stays while a picture is drawn anew, in the other appearance's colours.
        let reads_code = window.use_keyed_state((self.id.clone(), "source"), cx, |_, _| false);
        let (source, own, name) = match self.picture {
            None => return RenderOnce::render(self.view, window, cx).into_any_element(),
            Some(CodePicture::Drawing) => {
                let waits = Spinner::new((self.id, "drawing"), lang::words().being_drawn);
                // As large as the key that will stand there: nothing moves when it comes.
                let waits = div()
                    .size(grown(CONTROL_HEIGHT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(waits);
                let view = self.view.under_copy(waits);
                return RenderOnce::render(view, window, cx).into_any_element();
            }
            Some(CodePicture::Failed(reason)) => {
                let palette = Palette::of(cx);
                return div()
                    .flex()
                    .flex_col()
                    .gap(grown(REASON_GAP))
                    .child(RenderOnce::render(self.view, window, cx))
                    .child(
                        div()
                            .text_xs()
                            .line_clamp(REASON_LINES)
                            .text_ellipsis()
                            .text_color(palette.quiet)
                            .child(words((self.id, "reason"), reason)),
                    )
                    .into_any_element();
            }
            Some(CodePicture::Drawn { source, size, name }) => (source, size, name),
        };
        let own = own.map(|side| f32::from(grown_px(side, window)));
        let most = f32::from(window.viewport_size().height) * WINDOW_SHARE;
        let Some(shown) = shown_size(own, most) else {
            return RenderOnce::render(self.view, window, cx).into_any_element();
        };

        let shows_code = self.found || *reads_code.read(cx);
        let words = lang::words();
        let (sign, says) = if shows_code {
            (PICTURE, words.picture.into())
        } else {
            // A picture does not say what it was made from; the key to its code does.
            let says = format!("{} ({})", words.source, self.language);
            (SOURCE, SharedString::from(says))
        };
        let turn = Key::sign_only((self.id.clone(), "turn"), sign, says)
            .quiet()
            // What is looked for is marked in the code: until it is looked for no more, there is no picture to go to.
            .disabled(self.found)
            .on_click(move |_, _, cx| {
                reads_code.update(cx, |reads, cx| {
                    *reads = !*reads;
                    cx.notify();
                });
            });
        if shows_code {
            let view = self.view.under_copy(turn);
            return RenderOnce::render(view, window, cx).into_any_element();
        }
        let palette = if self.flat {
            Palette::of(cx)
        } else {
            Palette::of(cx).for_code(cx)
        };
        let picture = Shown {
            source,
            name: name.clone(),
            caption: None,
        };
        let ratio = shown.width / shown.height;
        let focus = focus_of(&(self.id.clone(), "picture").into(), window, cx);
        let focused = focus.is_focused(window);
        let copied = self.code.trim_end_matches('\n');
        let pieces = copied_lines(copied, &self.begins).collect();
        let (opens, language, code) = (self.pictures.opens, self.language, self.code.clone());
        let picture = BaseButton::new((self.id.clone(), "picture"))
            .track_focus(&focus)
            .accessibility_label(name)
            .on_click(move |event, window, cx| {
                cx.stop_propagation();
                // Text chosen from it, or over it, is no click.
                if event.is_keyboard() || !is_choosing(window, cx) {
                    opens(&language, &code, window, cx);
                }
            })
            .size_full()
            .rounded(grown(CORNER))
            .cursor_pointer()
            .keyed_ring(focused, window, cx)
            .child(framed(&picture, Fit::Contain, ratio, CORNER, palette.quiet));
        let room = div()
            .id((self.id.clone(), "room"))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .debug_selector(|| "code-picture".into())
                    .w(px(shown.width))
                    .max_w_full()
                    .aspect_ratio(ratio)
                    .child(whole(picture, pieces)),
            );
        let copy = self.copy.map(|(name, done)| {
            CopyKey::new((self.id.clone(), "copy"), self.code, name, done).into_any_element()
        });
        let keys = copy
            .into_iter()
            .chain([turn.into_any_element()])
            .collect::<Vec<_>>();
        on_ground(self.id, self.flat, &palette, room, keys)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::HashSet;
    use std::rc::Rc;
    use std::sync::Arc;

    use gpui_kit::{
        AppContext as _, Bounds, Context, ElementId, Image, ImageFormat, InteractiveElement as _,
        IntoElement, KeyUpEvent, Keystroke, Modifiers, MouseButton, ParentElement as _, Pixels,
        Point, Render, Styled as _, TestAppContext, VisualTestContext, Window, WindowOptions, div,
        point, px, size,
    };

    use super::{CodePicture, WINDOW_SHARE, shown_size};
    use crate::parts::{ChatHistory, ChatMessage, Markdown, Selectable, Sought};
    use crate::testing::Opened as _;

    /// How wide the page is, px.
    const WIDE: f32 = 500.;
    const DIAGRAM: &str = "graph LR\n\nA --> B";

    /// What a page shows, and what its picture told.
    #[derive(Clone)]
    struct Told {
        source: Rc<RefCell<String>>,
        picture: Rc<RefCell<Option<CodePicture>>>,
        sought: Rc<RefCell<String>>,
        asked: Rc<RefCell<Vec<(String, String)>>>,
        opened: Rc<RefCell<Vec<(String, String)>>>,
        chat: Rc<Cell<bool>>,
    }

    impl Render for Told {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (picture, asked) = (Rc::clone(&self.picture), Rc::clone(&self.asked));
            let opened = Rc::clone(&self.opened);
            let ask = move |language: &str, code: &str, _: &mut gpui_kit::App| {
                asked.borrow_mut().push((language.into(), code.into()));
                picture.borrow().clone()
            };
            let open = move |language: &str, code: &str, _: &mut Window, _: &mut gpui_kit::App| {
                opened.borrow_mut().push((language.into(), code.into()));
            };
            let source = self.source.borrow().clone();
            let sought = Sought::new(self.sought.borrow().clone());
            let words = if self.chat.get() {
                ChatMessage::theirs("page", "Aurora", source)
                    .copy("Kopieren", "Kopiert")
                    .code_pictures(ask, open)
                    .into_any_element()
            } else {
                Markdown::new("page", source)
                    .copy("Kopieren", "Kopiert")
                    .found(sought)
                    .code_pictures(ask, open)
                    .into_any_element()
            };
            let page = div().debug_selector(|| "page".into()).child(words);
            div().w(px(WIDE)).child(Selectable::new("choosing", page))
        }
    }

    /// A picture of `width` to `height` px.
    fn drawn(width: f32, height: f32) -> CodePicture {
        let bytes = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}"></svg>"#
        );
        let image = Image::from_bytes(ImageFormat::Svg, bytes.into_bytes());
        CodePicture::drawn(Arc::new(image), width, height, "Von A nach B")
    }

    fn page(
        source: &str,
        picture: Option<CodePicture>,
        cx: &mut TestAppContext,
    ) -> (VisualTestContext, Told) {
        let told = Told {
            source: Rc::new(RefCell::new(source.into())),
            picture: Rc::new(RefCell::new(picture)),
            sought: Rc::default(),
            asked: Rc::default(),
            opened: Rc::default(),
            chat: Rc::default(),
        };
        let kept = told.clone();
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                cx.set_reduce_motion(true);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| cx.new(|_| kept))
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        again(&mut visual);
        (visual, told)
    }

    fn again(visual: &mut VisualTestContext) {
        visual.update(|window, _| window.refresh());
        visual.run_until_parked();
    }

    /// "Vorher", the diagram, "Nachher".
    fn around() -> String {
        format!("Vorher\n\n```mermaid\n{DIAGRAM}\n```\n\nNachher")
    }

    fn shown(visual: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
        visual.debug_bounds("code-picture")
    }

    /// The middle of the lower of the two keys in the corner.
    fn turning(visual: &mut VisualTestContext) -> Point<Pixels> {
        let keys = visual.debug_bounds("code-keys").expect("keys are drawn");
        point(keys.center().x, keys.bottom() - px(16.))
    }

    /// Presses `key` and lets it go: a key is pressed as it comes up.
    fn presses(visual: &mut VisualTestContext, key: &'static str) {
        visual.simulate_keystrokes(key);
        let keystroke = Keystroke::parse(key).expect("it is a key");
        visual.simulate_event(KeyUpEvent { keystroke });
        visual.run_until_parked();
    }

    fn near(one: Pixels, other: f32) -> bool {
        (f32::from(one) - other).abs() < 1.
    }

    #[test]
    fn a_picture_is_never_larger_than_it_is_nor_higher_than_there_is_room() {
        assert_eq!(shown_size(size(300., 200.), 600.), Some(size(300., 200.)));
        assert_eq!(shown_size(size(300., 1200.), 600.), Some(size(150., 600.)));
        assert_eq!(shown_size(size(300., 200.), 0.), None);
        for own in [(0., 10.), (10., 0.), (f32::NAN, 10.), (10., f32::INFINITY)] {
            assert_eq!(shown_size(size(own.0, own.1), 600.), None, "{own:?}");
        }
    }

    #[gpui_kit::test]
    fn a_picture_keeps_its_sides_and_ends_before_the_keys(cx: &mut TestAppContext) {
        let (mut visual, told) = page(&around(), Some(drawn(120., 60.)), cx);
        let small = shown(&mut visual).expect("it is drawn").size;
        assert!(
            near(small.width, 120.) && near(small.height, 60.),
            "{small:?}"
        );
        told.picture.replace(Some(drawn(2000., 1000.)));
        again(&mut visual);
        let wide = shown(&mut visual).expect("it is drawn");
        let keys = visual.debug_bounds("code-keys").expect("keys are drawn");
        assert!(wide.right() <= keys.left(), "{wide:?} {keys:?}");
        assert!(
            wide.size.width > px(400.),
            "it takes the room there is: {wide:?}"
        );
        assert!(
            near(wide.size.height, f32::from(wide.size.width) / 2.),
            "{wide:?}"
        );
        told.picture.replace(Some(drawn(1000., 4000.)));
        again(&mut visual);
        let high = shown(&mut visual).expect("it is drawn").size;
        let window = visual.update(|window, _| f32::from(window.viewport_size().height));
        assert!(near(high.height, window * WINDOW_SHARE), "{high:?}");
        assert!(near(high.width, window * WINDOW_SHARE / 4.), "{high:?}");
    }

    #[gpui_kit::test]
    fn a_picture_opens_by_a_click_and_by_the_keys(cx: &mut TestAppContext) {
        let (mut visual, told) = page(&around(), Some(drawn(120., 60.)), cx);
        let at = shown(&mut visual).expect("it is drawn").center();
        visual.simulate_click(at, Modifiers::none());
        // The press gave it the focus, too.
        presses(&mut visual, "enter");
        presses(&mut visual, "space");
        let own = ("mermaid".to_owned(), DIAGRAM.to_owned());
        assert_eq!(*told.opened.borrow(), vec![own; 3]);
    }

    #[gpui_kit::test]
    fn a_key_shows_the_code_and_the_picture_again(cx: &mut TestAppContext) {
        let (mut visual, told) = page(&around(), Some(drawn(120., 60.)), cx);
        assert!(visual.debug_bounds("code-lines").is_none());
        let key = turning(&mut visual);
        visual.simulate_click(key, Modifiers::none());
        visual.run_until_parked();
        assert!(shown(&mut visual).is_none());
        assert!(visual.debug_bounds("code-lines").is_some());
        assert_eq!(
            turning(&mut visual),
            key,
            "the key stays where it was pressed"
        );
        // The key keeps the focus as it turns from the one to the other.
        presses(&mut visual, "enter");
        assert!(shown(&mut visual).is_some());
        assert!(told.opened.borrow().is_empty());
        presses(&mut visual, "enter");
        let picture = told.picture.replace(Some(CodePicture::Drawing));
        again(&mut visual);
        told.picture.replace(picture);
        again(&mut visual);
        assert!(shown(&mut visual).is_none(), "drawn anew, it is not turned");
    }

    #[gpui_kit::test]
    fn the_copy_key_keeps_the_focus_as_the_picture_comes(cx: &mut TestAppContext) {
        let (mut visual, told) = page(&around(), None, cx);
        visual.simulate_keystrokes("tab");
        let focused = |visual: &mut VisualTestContext| {
            again(visual);
            visual.update(|window, cx| window.focused(cx))
        };
        let copy = focused(&mut visual);
        assert!(copy.is_some());
        for picture in [
            CodePicture::Drawing,
            CodePicture::Failed("Unklar.".into()),
            drawn(120., 60.),
        ] {
            told.picture.replace(Some(picture));
            assert_eq!(focused(&mut visual), copy);
        }
        presses(&mut visual, "enter");
        let text = visual.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
        assert_eq!(text.as_deref(), Some(DIAGRAM), "the picture's code");
    }

    #[gpui_kit::test]
    fn the_code_is_shown_while_something_in_it_is_looked_for(cx: &mut TestAppContext) {
        let (mut visual, told) = page(&around(), Some(drawn(120., 60.)), cx);
        told.sought.replace("Vorher".into());
        again(&mut visual);
        assert!(shown(&mut visual).is_some(), "it stands elsewhere");
        told.sought.replace("graph".into());
        again(&mut visual);
        assert!(shown(&mut visual).is_none());
        assert_eq!(Markdown::hits_in(&around(), "graph"), 1);
        let key = turning(&mut visual);
        visual.simulate_click(key, Modifiers::none());
        told.sought.replace(String::new());
        again(&mut visual);
        assert!(
            shown(&mut visual).is_some(),
            "the key did nothing meanwhile"
        );
    }

    /// Chooses from `from` to `to` and copies.
    fn chosen(visual: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) -> String {
        visual.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        visual.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
        visual.run_until_parked();
        visual.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        visual.run_until_parked();
        copied(visual)
    }

    /// What ⌘C takes.
    fn copied(visual: &mut VisualTestContext) -> String {
        visual
            .update(|_, cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("–".into())));
        let copy = if cfg!(target_os = "macos") {
            "cmd-c"
        } else {
            "ctrl-c"
        };
        visual.simulate_keystrokes(copy);
        visual.run_until_parked();
        visual
            .update(|_, cx| cx.read_from_clipboard())
            .and_then(|item| item.text())
            .unwrap_or_default()
    }

    #[gpui_kit::test]
    fn a_picture_is_chosen_whole_and_copied_as_its_code(cx: &mut TestAppContext) {
        let (mut visual, told) = page(&around(), Some(drawn(120., 60.)), cx);
        let all = visual.debug_bounds("page").expect("it is drawn");
        let picture = shown(&mut visual).expect("it is drawn");
        let start = all.origin + point(px(1.), px(4.));
        let end = all.bottom_right() - point(px(40.), px(4.));
        let whole = format!("Vorher\n\n{DIAGRAM}\n\nNachher");
        assert_eq!(chosen(&mut visual, start, end), whole);
        // What is chosen stays so when the code takes the picture's place.
        told.picture.take();
        again(&mut visual);
        assert_eq!(copied(&mut visual), whole);
        told.picture.replace(Some(drawn(120., 60.)));
        again(&mut visual);
        let above = picture.center() - point(px(0.), px(20.));
        assert_eq!(chosen(&mut visual, start, above), "Vorher");
        let below = picture.center() + point(px(0.), px(20.));
        assert_eq!(
            chosen(&mut visual, start, below),
            format!("Vorher\n\n{DIAGRAM}")
        );
        // From its lower half on, it is not among what is chosen, and leaves no empty lines before it.
        assert_eq!(chosen(&mut visual, below, end), "Nachher");
        assert_eq!(
            chosen(&mut visual, end, above),
            format!("{DIAGRAM}\n\nNachher")
        );
        assert!(told.opened.borrow().is_empty(), "choosing opens nothing");
    }

    #[gpui_kit::test]
    fn only_a_block_with_a_language_and_written_to_its_end_is_asked_for(cx: &mut TestAppContext) {
        let (mut visual, told) = page("```mermaid\ngraph", Some(drawn(120., 60.)), cx);
        for (source, asks) in [
            ("```mermaid\ngraph LR", false),
            ("```mermaid\ngraph LR\n``", false),
            ("```mermaid", false),
            ("```mermaid\n```", true),
            ("```mermaid\ngraph LR\n```", true),
            ("```mermaid\ngraph LR\n```  \n\n", true),
            ("````mermaid\ngraph LR\n```", false),
            ("~~~mermaid\ngraph LR\n~~~", true),
            ("~~~mermaid\ngraph LR\n```", false),
            ("> ```mermaid\n> graph LR\n> ```", true),
            ("> ```mermaid\n> graph LR", false),
            ("> ```mermaid\n> graph LR\n>", false),
            ("> ```mermaid\n> graph LR\n> ", false),
            ("> > ```mermaid\n> > graph LR\n> >", false),
            ("> - ```mermaid\n>   graph LR\n>", false),
            ("> - ```mermaid\n>   graph LR\n>   ```\n>", true),
            ("> ```mermaid\n> graph LR\n\nNachher", true),
            ("```mermaid\ngraph LR\n    ```", false),
            ("```mermaid\ngraph LR\n> ```", false),
            ("```mermaid\n> ```", false),
            ("```mermaid\n    ```\n```", true),
            ("```mermaid\n\n\n```", true),
            ("```mermaid\ngraph LR\n\n", false),
            ("```mermaid\r\ngraph LR\r\n```\r\n", true),
            ("```mermaid\r\ngraph LR\r\n", false),
            ("- ```mermaid\n  graph LR\n\n  A\n  ```", true),
            ("- ```mermaid\n  graph LR\n\n  A", false),
            ("- a\n\n  ```mermaid\n  graph LR\n  ```", true),
            ("```\ngraph LR\n```", false),
            ("    graph LR\n\nNachher", false),
        ] {
            told.source.replace(source.into());
            told.asked.borrow_mut().clear();
            again(&mut visual);
            assert_eq!(!told.asked.borrow().is_empty(), asks, "{source:?}");
            assert_eq!(shown(&mut visual).is_some(), asks, "{source:?}");
        }
    }

    #[gpui_kit::test]
    fn nothing_moves_from_the_sign_to_the_key_and_a_reason_stands_under_the_code(
        cx: &mut TestAppContext,
    ) {
        let (mut visual, told) = page(&around(), Some(CodePicture::Drawing), cx);
        let waits = visual.debug_bounds("code-keys").expect("keys are drawn");
        assert!(visual.debug_bounds("code-lines").is_some());
        told.picture.replace(Some(drawn(120., 60.)));
        again(&mut visual);
        assert_eq!(visual.debug_bounds("code-keys"), Some(waits));
        told.picture.take();
        again(&mut visual);
        let plain = visual
            .debug_bounds("page")
            .expect("it is drawn")
            .size
            .height;
        told.picture
            .replace(Some(CodePicture::Failed("Zeile 2 ist unklar.".into())));
        again(&mut visual);
        assert!(visual.debug_bounds("code-lines").is_some());
        let told_why = visual
            .debug_bounds("page")
            .expect("it is drawn")
            .size
            .height;
        assert!(told_why > plain + px(10.), "{told_why:?} {plain:?}");
        // Whatever draws the pictures may have much to say.
        told.picture
            .replace(Some(CodePicture::Failed("lang ".repeat(400).into())));
        again(&mut visual);
        let long = visual
            .debug_bounds("page")
            .expect("it is drawn")
            .size
            .height;
        assert!(
            long > told_why && long < plain + px(80.),
            "{long:?} {plain:?}"
        );
    }

    /// A long conversation, a diagram in each of its messages, and which were asked for.
    struct Long(Rc<RefCell<Vec<String>>>);

    /// How many messages it has, and how high its window is, px: a few of them are in sight.
    const MESSAGES: usize = 200;
    const HIGH: f32 = 400.;

    impl Render for Long {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let keys: Vec<ElementId> = (0..MESSAGES).map(|key| ("said", key).into()).collect();
            let asked = Rc::clone(&self.0);
            let history = ChatHistory::new("log", "Verlauf", "Zum Neuesten", keys, {
                move |index, _, _| {
                    let asked = Rc::clone(&asked);
                    let said = format!("```mermaid\nA --> B{index}\n```");
                    ChatMessage::theirs("said", "Aurora", said)
                        .unnamed()
                        .code_pictures(
                            move |_, code, _| {
                                asked.borrow_mut().push(code.into());
                                Some(drawn(120., 60.))
                            },
                            |_, _, _, _| {},
                        )
                        .into_any_element()
                }
            });
            div()
                .w(px(WIDE))
                .h(px(HIGH))
                .debug_selector(|| "long".into())
                .child(history)
        }
    }

    #[gpui_kit::test]
    fn a_long_conversation_asks_only_for_what_is_near_and_not_for_what_is_only_copied(
        cx: &mut TestAppContext,
    ) {
        let asked: Rc<RefCell<Vec<String>>> = Rc::default();
        let kept = Rc::clone(&asked);
        let window = cx
            .update(|cx| {
                gpui_kit::init(cx);
                crate::theme::install(cx);
                crate::parts::words_at_own_size(cx);
                cx.set_reduce_motion(true);
                gpui_kit::open_window(WindowOptions::default(), cx, move |_, cx| {
                    cx.new(|_| Long(kept))
                })
            })
            .opened(cx)
            .0;
        let mut visual = VisualTestContext::from_window(window, cx);
        again(&mut visual);
        let met = |asked: &Rc<RefCell<Vec<String>>>| {
            asked.borrow().iter().cloned().collect::<HashSet<_>>().len()
        };
        let near = met(&asked);
        assert!(near > 0 && near < 40, "{near} of {MESSAGES}");
        let at = visual.debug_bounds("long").expect("it is drawn");
        visual.simulate_click(
            at.bottom_right() - point(px(40.), px(30.)),
            Modifiers::none(),
        );
        visual.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-a"
        } else {
            "ctrl-a"
        });
        visual.run_until_parked();
        let text = copied(&mut visual);
        assert!(
            text.contains("A --> B0") && text.contains("A --> B100"),
            "{text}"
        );
        assert_eq!(met(&asked), near, "what is copied is not drawn for it");
    }

    #[gpui_kit::test]
    fn a_message_shows_them_too_and_a_screen_reader_hears_the_picture_and_its_keys(
        cx: &mut TestAppContext,
    ) {
        let (mut visual, told) = page(&around(), Some(drawn(120., 60.)), cx);
        told.chat.set(true);
        again(&mut visual);
        assert!(shown(&mut visual).is_some());
        visual.simulate_accessibility_activation();
        again(&mut visual);
        let tree = visual
            .update(|window, _| window.debug_a11y_tree_json())
            .expect("a tree is built");
        let source = format!("{} (mermaid)", crate::lang::words().source);
        for name in ["Von A nach B", "Kopieren", &source] {
            assert!(tree.contains(name), "{name}: {tree}");
        }
    }
}
