//! Spike (2026-11-19): a window that is nothing but slabs floating over the desktop — a dark rail (at the left, the
//! top or the bottom), as many slabs of content as asked for, and a menu floating above them as an object of its own.
//! It asks the questions the floating look depends on, on the real desktop (`docs/slabs-spike.md`):
//!
//! * whether the gaps show the desktop (a transparent window) or frosted glass (a blurred one), and whether macOS's
//!   blur can be masked to the slabs alone (`--glass`);
//! * how the window looks without macOS's shadow and hairline round its rectangle (`--no-shadow`);
//! * whether a click in a gap reaches the window (printed: `gap click at …`) or the app beneath;
//! * how GEO Monitor's colours look on it (`--geo`: light grey slabs, white cards, a dark rail, red).
//!
//! `cargo run -p schimmer --example slabs -- [--light] [--geo] [--glass | --blur] [--rail left|top|bottom]
//! [--slabs N] [--menu] [--no-shadow]`

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::assets::{Assets, IconName};
use gpui_kit::component::{Icon, Theme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use schimmer::glass::{self, Button, Switch, segmented};
use schimmer::theme::{self, Appearance, Glass};

/// The room round the slabs inside the window: their shadows fall into it.
const MARGIN: f32 = 24.;
/// The gap between two slabs, px.
const GAP: f32 = 12.;
/// A slab's corner, px.
const SLAB_RADIUS: f32 = 26.;
/// The rail's width standing, its height lying, px.
const RAIL_WIDTH: f32 = 220.;
const RAIL_HEIGHT: f32 = 60.;
/// The height of a row in the rail, px.
const ROW: f32 = 38.;
/// The room the window's three buttons take, px.
const LIGHTS_ROOM: f32 = 72.;
/// How far above the slabs' top the menu floats, px from the window's top.
const MENU_TOP: f32 = 8.;

/// Where the rail lies.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Top,
    Bottom,
}

/// The colours of the slabs.
#[derive(Clone, Copy)]
struct Colours {
    rail_top: Hsla,
    rail_bottom: Hsla,
    rail_ink: Hsla,
    rail_quiet: Hsla,
    slab: Hsla,
    slab_edge: Hsla,
    card: Hsla,
    ink: Hsla,
    quiet: Hsla,
    /// The colour of what is chosen in the rail: its icon's circle.
    chosen: Hsla,
    chosen_ink: Hsla,
}

impl Colours {
    fn of(light: bool, geo: bool, glass: bool) -> Self {
        let grey = |l: f32, a: f32| hsla(0., 0., l, a);
        // On glass the slabs let the blur show through; the cards stay solid enough to read.
        let see: f32 = if glass { 0.62 } else { 1. };
        if geo {
            // GEO Monitor's draft: a graphite rail, a light grey page, white cards, black for what is picked.
            Self {
                rail_top: grey(0.33, see.max(0.85)),
                rail_bottom: grey(0.18, see.max(0.85)),
                rail_ink: grey(0.98, 1.),
                rail_quiet: grey(0.98, 0.66),
                slab: grey(0.945, see),
                slab_edge: grey(1., 0.9),
                card: grey(1., if glass { 0.88 } else { 1. }),
                ink: grey(0.07, 1.),
                quiet: grey(0.07, 0.55),
                chosen: grey(1., 1.),
                chosen_ink: hsla(6. / 360., 0.62, 0.45, 1.),
            }
        } else if light {
            Self {
                rail_top: grey(0.30, see.max(0.85)),
                rail_bottom: grey(0.20, see.max(0.85)),
                rail_ink: grey(0.97, 1.),
                rail_quiet: grey(0.97, 0.62),
                slab: grey(0.945, see),
                slab_edge: grey(1., 0.9),
                card: grey(1., if glass { 0.85 } else { 1. }),
                ink: grey(0.09, 1.),
                quiet: grey(0.09, 0.58),
                chosen: grey(1., 1.),
                chosen_ink: grey(0.1, 1.),
            }
        } else {
            Self {
                rail_top: grey(0.105, see.max(0.85)),
                rail_bottom: grey(0.07, see.max(0.85)),
                rail_ink: grey(0.96, 1.),
                rail_quiet: grey(0.96, 0.55),
                slab: grey(0.16, see),
                slab_edge: grey(1., 0.08),
                card: grey(0.21, if glass { 0.8 } else { 1. }),
                ink: grey(0.95, 1.),
                quiet: grey(0.95, 0.58),
                chosen: grey(1., 1.),
                chosen_ink: grey(0.1, 1.),
            }
        }
    }
}

struct Options {
    light: bool,
    geo: bool,
    /// macOS's blur, masked to the slabs.
    glass: bool,
    /// macOS's blur over the whole window, as today's glass.
    blur: bool,
    side: Side,
    slabs: usize,
    menu: bool,
    no_shadow: bool,
}

impl Options {
    fn from_args() -> Self {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let value = |name: &str| {
            args.iter()
                .position(|arg| arg == name)
                .and_then(|at| args.get(at + 1))
                .cloned()
        };
        let geo = args.iter().any(|arg| arg == "--geo");
        Self {
            light: geo || args.iter().any(|arg| arg == "--light"),
            geo,
            glass: args.iter().any(|arg| arg == "--glass"),
            blur: args.iter().any(|arg| arg == "--blur"),
            side: match value("--rail").as_deref() {
                Some("top") => Side::Top,
                Some("bottom") => Side::Bottom,
                _ => Side::Left,
            },
            slabs: value("--slabs")
                .and_then(|n| n.parse().ok())
                .unwrap_or(2usize)
                .clamp(1, 6),
            menu: args.iter().any(|arg| arg == "--menu"),
            no_shadow: args.iter().any(|arg| arg == "--no-shadow"),
        }
    }
}

/// Where the slabs stood in the last frame, for the blur's mask.
type Spots = Rc<RefCell<Vec<Bounds<Pixels>>>>;

struct Spike {
    options: Options,
    chosen_page: usize,
    choice: usize,
    switch: bool,
    spots: Spots,
    /// The slabs the mask was last made for: it is made again only when they moved.
    masked: Spots,
}

/// A slab: its own shadow, a one-pixel edge, rounded; it notes where it stands.
fn slab(colour: Hsla, edge: Hsla, spots: &Spots) -> Div {
    let spots = Rc::clone(spots);
    div()
        .relative()
        .bg(colour)
        .border_1()
        .border_color(edge)
        .rounded(px(SLAB_RADIUS))
        .shadow(vec![
            BoxShadow::new(px(0.), px(14.), hsla(0., 0., 0., 0.26)).blur_radius(px(30.)),
            BoxShadow::new(px(0.), px(2.), hsla(0., 0., 0., 0.16)).blur_radius(px(6.)),
        ])
        .child(
            canvas(
                move |bounds, _, _| spots.borrow_mut().push(bounds),
                |_, _, _, _| {},
            )
            // Pinned to the corner: without it an absolute child starts inside the slab's padding.
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
}

impl Spike {
    fn rail(&self, c: Colours, cx: &mut Context<Self>) -> impl IntoElement {
        let lying = self.options.side != Side::Left;
        let pages = [
            (IconName::LayoutDashboard, "Übersicht"),
            (IconName::Inbox, "Eingang"),
            (IconName::Bot, "Läufe"),
            (IconName::Settings, "Einstellungen"),
        ];
        let rows: Vec<_> = pages
            .iter()
            .enumerate()
            .map(|(index, (icon, label))| {
                let here = index == self.chosen_page;
                h_flex()
                    .id(("rail", index))
                    .h(px(ROW))
                    .pl(px(6.))
                    .pr(px(14.))
                    .gap(px(10.))
                    .rounded_full()
                    .cursor_pointer()
                    .text_sm()
                    .text_color(if here { c.rail_ink } else { c.rail_quiet })
                    .when(here, |row| row.bg(hsla(0., 0., 1., 0.12)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.chosen_page = index;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .size(px(28.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(if here {
                                c.chosen
                            } else {
                                hsla(0., 0., 1., 0.10)
                            })
                            .child(Icon::new(*icon).size_3p5().text_color(if here {
                                c.chosen_ink
                            } else {
                                c.rail_quiet
                            })),
                    )
                    .child(*label)
            })
            .collect();
        // The rail's head: room for the window's three buttons; the window is moved by it.
        let head = div()
            .id("rail-head")
            .flex_none()
            .when(lying, |head| head.w(px(LIGHTS_ROOM)).h_full())
            .when(!lying, |head| head.h(px(44.)))
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                cx.stop_propagation();
                window.start_window_move();
            });
        let surface = slab(c.rail_top, hsla(0., 0., 1., 0.06), &self.spots)
            .bg(linear_gradient(
                180.,
                linear_color_stop(c.rail_top, 0.),
                linear_color_stop(c.rail_bottom, 1.),
            ))
            .size_full()
            .p(px(10.))
            .flex()
            .gap(px(4.));
        let surface = if lying {
            surface
                .flex_row()
                .items_center()
                .when(self.options.side == Side::Top, |rail| rail.child(head))
                .children(rows)
        } else {
            surface.flex_col().child(head).children(rows)
        };
        div()
            .id("rail-slab")
            .flex_none()
            .when(lying, |rail| rail.w_full().h(px(RAIL_HEIGHT)))
            .when(!lying, |rail| rail.w(px(RAIL_WIDTH)).h_full())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(surface)
    }

    fn content(&self, index: usize, c: Colours, cx: &mut Context<Self>) -> AnyElement {
        let title = [
            "Übersicht",
            "Inspektor",
            "Verlauf",
            "Quellen",
            "Notizen",
            "Protokoll",
        ][index % 6];
        let card = |title: &'static str, body: AnyElement| {
            v_flex()
                .p(px(18.))
                .gap(px(10.))
                .rounded(px(18.))
                .bg(c.card)
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title))
                .child(body)
        };
        let this = cx.entity().downgrade();
        let choice = segmented(
            [
                "choice-0", "choice-1", "choice-2", "choice-3", "choice-4", "choice-5",
            ][index % 6],
            ["7 Tage", "14 Tage", "30 Tage"].map(SharedString::from),
            self.choice,
            move |chosen, _, cx| {
                this.update(cx, |this, cx| {
                    this.choice = chosen;
                    cx.notify();
                })
                .ok();
            },
        );
        let switch = Switch::new(("switch", index))
            .checked(self.switch)
            .named("Schalter")
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                this.switch = *on;
                cx.notify();
            }));
        // With the rail lying at the bottom, the first slab's head holds the window's three buttons.
        let lights = index == 0 && self.options.side == Side::Bottom;
        slab(c.slab, c.slab_edge, &self.spots)
            .id(("slab", index))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex_1()
            .min_w(px(240.))
            .h_full()
            .p(px(24.))
            .when(lights, |slab| slab.pt(px(52.)))
            .flex()
            .flex_col()
            .gap(px(16.))
            .text_color(c.ink)
            .child(
                v_flex()
                    .child(
                        div()
                            .text_3xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if index == 0 { "48 % sichtbar." } else { title }),
                    )
                    .when(index == 0, |head| {
                        head.child(
                            div()
                                .text_3xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c.quiet)
                                .child("Platz 7 von 7."),
                        )
                    }),
            )
            .child(div().text_sm().text_color(c.quiet).child(format!(
                "Platte {} von {}",
                index + 1,
                self.options.slabs
            )))
            .child(card(
                "Steuerung",
                v_flex()
                    .gap(px(12.))
                    .child(choice)
                    .child(
                        h_flex()
                            .justify_between()
                            .child(div().text_sm().child("Ein Schalter"))
                            .child(switch),
                    )
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .child(Button::new(("plain", index)).label("Knopf"))
                            .child(Button::new(("primary", index)).primary().label("Los")),
                    )
                    .into_any_element(),
            ))
            .into_any_element()
    }

    /// The menu as an object of its own, floating above the slabs: the window is moved by it.
    fn menu(&self, c: Colours) -> impl IntoElement {
        h_flex()
            .id("menu")
            .absolute()
            .top(px(MENU_TOP))
            .right(px(MARGIN + 24.))
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                cx.stop_propagation();
                window.start_window_move();
            })
            .child(
                slab(c.card, c.slab_edge, &self.spots)
                    .rounded_full()
                    .h(px(44.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_color(c.ink)
                    .text_sm()
                    .child(div().px(px(10.)).child("Filter"))
                    .child(div().px(px(10.)).child("DE"))
                    .child(div().px(px(10.)).child(Icon::new(IconName::Moon).size_4())),
            )
    }
}

impl Render for Spike {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Colours::of(self.options.light, self.options.geo, self.options.glass);
        self.spots.borrow_mut().clear();
        let contents: Vec<AnyElement> = (0..self.options.slabs)
            .map(|index| self.content(index, c, cx))
            .collect();
        let rail = self.rail(c, cx).into_any_element();
        let slabs = h_flex()
            .items_stretch()
            .flex_1()
            .min_h_0()
            .w_full()
            .gap(px(GAP))
            .children(contents);
        let body = match self.options.side {
            Side::Left => h_flex()
                .items_stretch()
                .size_full()
                .p(px(MARGIN))
                .gap(px(GAP))
                .child(rail)
                .child(slabs),
            Side::Top => v_flex()
                .size_full()
                .p(px(MARGIN))
                .gap(px(GAP))
                .child(rail)
                .child(slabs),
            Side::Bottom => v_flex()
                .size_full()
                .p(px(MARGIN))
                .gap(px(GAP))
                .child(slabs)
                .child(rail),
        };
        let glass = self.options.glass;
        let (spots, masked) = (Rc::clone(&self.spots), Rc::clone(&self.masked));
        div()
            .id("root")
            .relative()
            .size_full()
            // A click that no slab kept lands here: in a gap, or the margin round the slabs.
            .on_mouse_down(MouseButton::Left, |event, _, _| {
                println!(
                    "gap click at {:.0},{:.0}",
                    f32::from(event.position.x),
                    f32::from(event.position.y)
                );
            })
            .child(body)
            .when(self.options.menu, |root| root.child(self.menu(c)))
            // Last: every slab has noted where it stands; the blur is masked to them.
            .when(glass, |root| {
                root.child(
                    canvas(
                        |_, _, _| {},
                        move |_, _, window, _| {
                            let spots = spots.borrow().clone();
                            if *masked.borrow() != spots {
                                if mask_blur(window, &spots) {
                                    *masked.borrow_mut() = spots;
                                } else {
                                    window.request_animation_frame();
                                }
                            }
                        },
                    )
                    .absolute()
                    .size_full(),
                )
            })
    }
}

/// The window's NSView, if it is one.
#[cfg(target_os = "macos")]
fn ns_view(window: &Window) -> Option<*mut objc2::runtime::AnyObject> {
    use raw_window_handle::RawWindowHandle;
    let handle = raw_window_handle::HasWindowHandle::window_handle(window).ok()?;
    match handle.as_raw() {
        RawWindowHandle::AppKit(appkit) => Some(appkit.ns_view.as_ptr().cast()),
        _ => None,
    }
}

/// Takes macOS's shadow (and with it the hairline round the window's rectangle) away: the slabs draw their own.
#[cfg(target_os = "macos")]
fn drop_system_shadow(window: &Window) {
    use objc2::msg_send;
    use objc2::runtime::{AnyObject, Bool};
    let Some(view) = ns_view(window) else {
        return;
    };
    // SAFETY: the view is the window's own content view, alive while the window is; `window` and `setHasShadow:` are
    // plain NSView/NSWindow messages sent on the main thread.
    unsafe {
        let native: *mut AnyObject = msg_send![view, window];
        if !native.is_null() {
            let _: () = msg_send![native, setHasShadow: Bool::NO];
        }
    }
}

/// Lets macOS's blur show only behind `slabs`: the blur view GPUI lays under the content gets a mask of rounded
/// rectangles, one per slab, so the gaps stay clear.
#[cfg(target_os = "macos")]
fn mask_blur(window: &Window, slabs: &[Bounds<Pixels>]) -> bool {
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_core_graphics::CGColor;
    use objc2_quartz_core::{CALayer, CATransaction};
    let Some(content) = ns_view(window) else {
        return false;
    };
    // SAFETY: plain AppKit and Core Animation messages on the main thread, to views and layers the window owns.
    unsafe {
        // GPUI's view lies in the window's content view, and the blur beside it there.
        let window: *mut AnyObject = msg_send![content, window];
        let top: *mut AnyObject = msg_send![window, contentView];
        let subviews: *mut AnyObject = msg_send![top, subviews];
        let count: usize = msg_send![subviews, count];
        let mut blur: *mut AnyObject = std::ptr::null_mut();
        for index in 0..count {
            let view: *mut AnyObject = msg_send![subviews, objectAtIndex: index];
            let is_effect: bool = msg_send![view, isKindOfClass: objc2::class!(NSVisualEffectView)];
            if is_effect {
                blur = view;
            }
        }
        if blur.is_null() {
            return false;
        }
        let layer: *mut CALayer = msg_send![blur, layer];
        // The blur gets its layer some frames after the window opens: until then the mask waits.
        let Some(layer) = layer.as_ref() else {
            return false;
        };
        let height = layer.bounds().size.height;
        CATransaction::begin();
        CATransaction::setDisableActions(true);
        let mask: Retained<CALayer> = CALayer::new();
        mask.setFrame(layer.bounds());
        let black = CGColor::new_generic_gray(0., 1.);
        for spot in slabs {
            let piece: Retained<CALayer> = CALayer::new();
            let (x, y) = (
                f64::from(f32::from(spot.origin.x)),
                f64::from(f32::from(spot.origin.y)),
            );
            let (w, h) = (
                f64::from(f32::from(spot.size.width)),
                f64::from(f32::from(spot.size.height)),
            );
            // Core Animation counts from the bottom; the window from the top.
            piece.setFrame(CGRect::new(
                CGPoint::new(x, height - y - h),
                CGSize::new(w, h),
            ));
            piece.setCornerRadius(f64::from(SLAB_RADIUS).min(h / 2.));
            piece.setBackgroundColor(Some(&black));
            mask.addSublayer(&piece);
        }
        layer.setMask(Some(&mask));
        CATransaction::commit();
    }
    true
}

#[cfg(not(target_os = "macos"))]
fn drop_system_shadow(_window: &Window) {}

#[cfg(not(target_os = "macos"))]
fn mask_blur(_window: &Window, _slabs: &[Bounds<Pixels>]) -> bool {
    true
}

fn main() {
    let options = Options::from_args();
    application().with_assets(Assets).run(move |cx| {
        gpui_kit::init(cx);
        theme::install(cx);
        let appearance = if options.light {
            Appearance::Light
        } else {
            Appearance::Dark
        };
        let blurred = options.blur || options.glass;
        glass::dress(
            appearance,
            Glass {
                on: blurred,
                opacity: 60,
            },
            None,
            cx,
        );
        if options.geo {
            // GEO's red where something lives or for the one primary action.
            let red = hsla(6. / 360., 0.62, 0.45, 1.);
            Theme::update(cx, |theme| {
                theme.primary = red;
                theme.primary_hover = red.blend(hsla(0., 0., 1., 0.1));
                theme.primary_active = red.blend(hsla(0., 0., 0., 0.1));
            });
        }
        let background = if blurred {
            WindowBackgroundAppearance::Blurred
        } else {
            WindowBackgroundAppearance::Transparent
        };
        let lights = match options.side {
            Side::Left | Side::Top => (MARGIN + 18., MARGIN + 22.),
            Side::Bottom => (MARGIN + 24., MARGIN + 20.),
        };
        let no_shadow = options.no_shadow;
        let window = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1280.), px(800.)),
                cx,
            ))),
            titlebar: Some(TitlebarOptions {
                title: None,
                appears_transparent: true,
                traffic_light_position: Some(point(px(lights.0), px(lights.1))),
            }),
            window_background: background,
            ..Default::default()
        };
        let opened = gpui_kit::open_window(window, cx, |_, cx| {
            cx.new(|_| Spike {
                options,
                chosen_page: 0,
                choice: 1,
                switch: true,
                spots: Rc::default(),
                masked: Rc::default(),
            })
        });
        match opened {
            Ok((window, _)) => {
                let _ = window.update(cx, |_, window, cx| {
                    theme::clear_ground(window, cx);
                    if no_shadow {
                        drop_system_shadow(window);
                    }
                    let bounds = window.bounds();
                    println!(
                        "window at {:.0},{:.0} size {:.0}x{:.0}",
                        f32::from(bounds.origin.x),
                        f32::from(bounds.origin.y),
                        f32::from(bounds.size.width),
                        f32::from(bounds.size.height)
                    );
                });
            }
            Err(err) => {
                eprintln!("the window did not open: {err}");
                cx.quit();
            }
        }
        cx.activate(true);
    });
}
