//! A link: words in the ink, underlined, that lead somewhere — a page of the app, a file, an address on the web.
//! Never in the accent: a link is no primary action. Under the pointer its line grows firmer. It takes focus,
//! answers Enter, keeps its click, and is a link to a screen reader; behaviour is gpui-base's.
//!
//! Where it leads is the app's: [`Link::on_click`] for a page of its own, [`Link::href`] for an address, which opens
//! in the system's browser unless the app says otherwise ([`Link::open_with`]).

use std::rc::Rc;

use gpui_kit::base::Link as BaseLink;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{DISABLED, focus_of};
use crate::ring::KeyedRing as _;
use crate::shell::Palette;

/// How strongly its line shows at rest.
const LINE_REST: f32 = 0.45;
/// How strongly its line shows under the pointer.
const LINE_HOVER: f32 = 1.;

type Activated = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type Opened = Rc<dyn Fn(&str, &ClickEvent, &mut Window, &mut App)>;

/// A link.
#[derive(IntoElement)]
pub struct Link {
    id: ElementId,
    text: SharedString,
    href: Option<SharedString>,
    open: Option<Opened>,
    click: Option<Activated>,
    disabled: bool,
}

impl Link {
    /// A link that says `text`.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            href: None,
            open: None,
            click: None,
            disabled: false,
        }
    }

    /// The address it leads to, opened in the system's browser on a click, Enter or Space.
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// How its address ([`Link::href`]) is opened, in place of the system's browser: a view of the app's own, a page
    /// inside it. Without an address it is not called.
    pub fn open_with(
        mut self,
        open: impl Fn(&str, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.open = Some(Rc::new(open));
        self
    }

    /// Called on a click, Enter or Space: for a link to a page of the app.
    pub fn on_click(
        mut self,
        click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.click = Some(Rc::new(click));
        self
    }

    /// Whether it leads nowhere now: fainter, and not a stop for the Tab key.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Link {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Palette::of(cx);
        // gpui-base keeps the link's focus under its id, as `focus_of` does: the same handle, so the ring follows it.
        let focused = !self.disabled && focus_of(&self.id, window, cx).is_focused(window);
        let open: Opened = self.open.unwrap_or_else(|| {
            Rc::new(|href: &str, _: &ClickEvent, _: &mut Window, cx: &mut App| cx.open_url(href))
        });
        let click = self.click;
        let ink = palette.ink;
        BaseLink::new(self.id)
            .accessibility_label(self.text.clone())
            .disabled(self.disabled)
            .when_some(self.href, |link, href| {
                link.href(href)
                    .open_with(move |href, event, window, cx| open(href, event, window, cx))
            })
            // A click on a link is the link's: nothing under it is clicked too.
            .on_activate(move |event, window, cx| {
                cx.stop_propagation();
                if let Some(click) = &click {
                    click(event, window, cx);
                }
            })
            .text_color(ink)
            .underline()
            .text_decoration_color(ink.opacity(LINE_REST))
            .when(!self.disabled, |link| {
                link.cursor_pointer()
                    .hover(move |style| style.text_decoration_color(ink.opacity(LINE_HOVER)))
            })
            .when(self.disabled, |link| link.opacity(DISABLED))
            .keyed_ring(focused, window, cx)
            .child(self.text)
    }
}
