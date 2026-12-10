//! The least app in Schimmer's look: a window with a rail of two pages and one slab, a key on it.
//!
//! ```sh
//! cargo run -p schimmer --example hello
//! ```

use std::rc::Rc;

use gpui_kit::assets::{Assets, IconName};
use gpui_kit::component::v_flex;
use gpui_kit::*;
use schimmer::parts::Key;
use schimmer::shell::{self, Page, Rail, Shell, Slab};
use schimmer::theme::{self, Appearance, Glass};
use schimmer::window::{self, Opening};

/// The window's size, px.
const WINDOW: (f32, f32) = (900., 600.);
/// The room between the slab's parts, px.
const GAP: f32 = 12.;

/// The app's one view: which page is chosen.
struct Hello {
    page: usize,
}

impl Render for Hello {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let page = |index: usize, icon: IconName, label: &'static str| {
            let this = this.clone();
            Page::new(
                icon,
                label,
                Rc::new(move |_, cx: &mut App| {
                    this.update(cx, |hello, cx| {
                        hello.page = index;
                        cx.notify();
                    })
                    .ok();
                }),
            )
        };
        let rail = Rail::new()
            .pages([
                page(0, IconName::Inbox, "Überblick"),
                page(1, IconName::Settings, "Settings"),
            ])
            .chosen(self.page);
        let content = v_flex()
            .gap(px(GAP))
            .child(div().text_lg().child("Hello, Schimmer"))
            .child("A slab floating over the desktop, drawn by Schimmer.")
            .child(Key::new("greet", "Greet").primary().on_click(|_, _, _| {}));
        Shell::new("hello")
            .rail(rail)
            .slab(Slab::new("only", content))
    }
}

fn main() {
    // Its texts are English: the parts speak it too.
    schimmer::lang::set(schimmer::lang::Lang::En);
    application().with_assets(Assets).run(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
        shell::bind_keys(cx);
        shell::dress(Appearance::System, Glass::default(), None, cx);
        let opening = Opening::main(WINDOW.0, WINDOW.1).title("Hello");
        // The window opens on the app's next turn: only then is it known whether it did.
        let opened = window::open(&opening, cx, |_, cx| cx.new(|_| Hello { page: 0 }));
        cx.spawn(async move |cx| {
            if let Err(err) = opened.await {
                eprintln!("the window did not open: {err}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
