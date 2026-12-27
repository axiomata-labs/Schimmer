//! Schimmer's catalog (`docs/plans/library.md` Q23): an app of its own that shows every part there is, in its
//! states, with the code that draws it beside it — light and dark, solid and glass —, and a page to try an app's
//! own colours (Q22) on all of it at once. It grew from the gallery, which stays the library's bench.
//!
//! `cargo run -p schimmer-katalog -- [--light] [--glass] [--rail left|top|bottom|dock] [--page N]`; a picture without a
//! screen: `--features shots` and `--shot FILE.png [--window WxH] [--scale 2]`, the scale for a screen of double
//! density; what a screen reader is told of the page, as JSON: `--a11y FILE.json` (macOS); the words scaled:
//! `--text-scale 1.5`; more contrast, as the system may ask: `--contrast`; words written in the chat's field that
//! suggests, its list open: `--entry Chat --state Suggestions --typed /`; a drag over the page before the picture is
//! taken, to show text that is chosen: `--drag X,Y,X,Y` (a click where it ends as it begins), and keys pressed after
//! it: `--keys "right 1"`.

mod groups;
mod sample;

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::assets::{Assets, IconName};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use schimmer::parts::{
    Card, Choice, CodeView, ColorField, ColorNames, Key, Statement, Tabs, TabsLook, grown, words,
};
use schimmer::shell::{
    self, Anchor, Colours, DockBar, Float, OwnColours, Page, Palette, Rail, RailKey, Shell, Side,
    Slab,
};
use schimmer::theme::{self, Appearance, Glass};
use schimmer::window::{self, Opening};

use groups::windows::{NewWindow, OpenSettings, Quit, ToggleGlass, ToggleLight};
use groups::{Ctx, Group, Store};
use schimmer::menus::{self, Entry, Menu};

// The icons the catalog shows beyond the ones gpui-kit embeds by default.
gpui_kit::assets::icon_assets!(
    ExtraIcons,
    [
        Bold,
        CircleQuestionMark,
        Eraser,
        GitBranch,
        Italic,
        MousePointer2,
        Palette,
        Pencil,
        Repeat,
        Square,
        Underline,
        Volume2,
        VolumeX
    ]
);

/// gpui-kit's icons and the catalog's extra ones.
struct CatalogAssets;

impl AssetSource for CatalogAssets {
    fn load(&self, path: &str) -> Result<Option<std::borrow::Cow<'static, [u8]>>> {
        match ExtraIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

/// The glass's opacity the catalog shows, percent.
const GLASS_OPACITY: u8 = 70;
/// The room between a page's parts, inside a card, and between a part's states, px.
const PAGE_GAP: f32 = 16.;
const CARD_GAP: f32 = 14.;
const STATES_GAP: f32 = 24.;
/// The role of the well among the colours to try: a veil that keeps how much it lets through.
const WELL: &str = "Well";
/// The float of switches: its height and the room inside it, px.
const FLOAT_HEIGHT: f32 = 48.;
const FLOAT_PAD: f32 = 8.;
/// The room between a state's name and the state, px.
const LABEL_GAP: f32 = 8.;
/// The room at a page's end: the float lies over it, not over the last part, px.
const FLOAT_ROOM: f32 = 72.;
/// The window's size unless asked otherwise, and the least it may be — wide enough that the float stays clear of
/// the window's buttons, px.
const WINDOW: (f32, f32) = (1400., 900.);
const WINDOW_LEAST: (f32, f32) = (720., 520.);
/// The least width of the page's slab, px.
const PAGE_LEAST: f32 = 420.;

/// The catalog's navigation: a rail, or a dock.
enum Navigation {
    Rail(Rail),
    Dock(DockBar),
}

/// What the catalog is seen in.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Sight {
    light: bool,
    glass: bool,
    side: Side,
    /// The navigation is a dock at the top (`--rail dock`), not a rail at `side`.
    docked: bool,
}

impl Sight {
    fn appearance(self) -> Appearance {
        if self.light {
            Appearance::Light
        } else {
            Appearance::Dark
        }
    }

    fn glass(self) -> Glass {
        Glass {
            on: self.glass,
            opacity: GLASS_OPACITY,
        }
    }

    /// Where the float of switches lies: away from the rail, so the two never cover each other.
    fn float_anchor(self) -> Anchor {
        match self.side {
            Side::Bottom if !self.docked => Anchor::Top,
            _ => Anchor::Bottom,
        }
    }
}

/// The catalog's menus: one description for the system's menu bar on macOS, the bar drawn in the window elsewhere,
/// and the keys its hints show. The ticks follow how the catalog is seen.
fn catalog_menus(sight: Sight) -> Vec<Menu> {
    vec![
        Menu::new("Catalog")
            .entry(Entry::action("Settings …", OpenSettings).keys("secondary-,"))
            .entry(Entry::separator())
            .entry(Entry::services("Services"))
            .entry(Entry::separator())
            .entry(Entry::action("Quit Catalog", Quit).keys("secondary-q")),
        Menu::new("Edit")
            .entry(Entry::action("Undo", schimmer::undo::Undo).os(OsAction::Undo))
            .entry(Entry::action("Redo", schimmer::undo::Redo).os(OsAction::Redo)),
        Menu::new("View")
            .entry(
                Entry::action("Papier", ToggleLight)
                    .keys("secondary-shift-l")
                    .checked(sight.light),
            )
            .entry(
                Entry::action("Glass", ToggleGlass)
                    .keys("secondary-shift-g")
                    .checked(sight.glass),
            )
            .entry(Entry::separator())
            .entry(Entry::action("Fold rail", shell::FoldRail)),
        Menu::new("Window").entry(Entry::action("New window", NewWindow).keys("secondary-n")),
    ]
}

/// Sets the catalog's menus as `sight` has them; keys that cannot be read are the catalog's own fault, told once.
fn set_menus(sight: Sight, cx: &mut App) {
    if let Err(err) = menus::set(catalog_menus(sight), cx) {
        eprintln!("the catalog's menus: {err}");
    }
}

/// The colours a reader tries on the page "Own colours", per appearance.
#[derive(Clone, Copy, Default)]
struct Trying {
    own: OwnColours,
}

/// The catalog's window.
pub struct Catalog {
    sight: Sight,
    page: usize,
    pub store: Store,
    groups: Rc<Vec<Group>>,
    /// The state whose code is shown, per page and part.
    shown: HashMap<(usize, usize), usize>,
    trying: Trying,
    desk: bool,
    /// The one entry the page shows, by its title (`--entry`): a picture of one part where the page runs longer than
    /// a window.
    only: Option<String>,
    /// The one state of that entry the page shows, by its label (`--state`), with its code.
    only_state: Option<String>,
    /// The rail starts folded (`--fold`), as if the owner had folded it last time.
    folded: bool,
    focus: FocusHandle,
}

impl Catalog {
    fn set_sight(&mut self, sight: Sight, window: &mut Window, cx: &mut Context<Self>) {
        self.sight = sight;
        shell::dress(sight.appearance(), sight.glass(), Some(window), cx);
        shell::colours(self.trying.own, cx);
        set_menus(sight, cx);
        cx.notify();
    }

    /// The float that switches how the catalog is seen.
    fn switches(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let sight = self.sight;
        let this = cx.entity().downgrade();
        let pick = move |change: fn(Sight, usize) -> Sight| {
            let this = this.clone();
            move |index: usize, window: &mut Window, cx: &mut App| {
                this.update(cx, |catalog, cx| {
                    catalog.set_sight(change(sight, index), window, cx)
                })
                .ok();
            }
        };
        h_flex()
            .h(grown(FLOAT_HEIGHT))
            .px(grown(FLOAT_PAD))
            .gap(grown(FLOAT_PAD))
            .child(
                Choice::new("appearance", ["Graphit", "Papier"])
                    .name("Appearance")
                    .chosen(usize::from(sight.light))
                    .on_pick(pick(|sight, index| Sight {
                        light: index == 1,
                        ..sight
                    })),
            )
            .child(
                Choice::new("glass", ["Solid", "Glass"])
                    .name("Slabs")
                    .chosen(usize::from(sight.glass))
                    .on_pick(pick(|sight, index| Sight {
                        glass: index == 1,
                        ..sight
                    })),
            )
            .child(
                Choice::new("side", ["Left", "Top", "Bottom", "Dock"])
                    .name("Navigation")
                    .chosen(match (sight.docked, sight.side) {
                        (true, _) => 3,
                        (false, Side::Left) => 0,
                        (false, Side::Top) => 1,
                        (false, Side::Bottom) => 2,
                    })
                    .on_pick(pick(|sight, index| Sight {
                        side: match index {
                            1 => Side::Top,
                            2 => Side::Bottom,
                            3 => sight.side,
                            _ => Side::Left,
                        },
                        docked: index == 3,
                        ..sight
                    })),
            )
    }

    /// The page of the group `index`: its statement, and a card per part.
    fn group_page(&self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let groups = Rc::clone(&self.groups);
        let group = &groups[index];
        let ctx = Ctx {
            store: &self.store,
            catalog: cx.entity().downgrade(),
        };
        let mut page = v_flex()
            .pb(grown(FLOAT_ROOM))
            .gap(grown(PAGE_GAP))
            .child(Statement::new(group.title).lead(group.lead));
        for (at, entry) in group.entries.iter().enumerate() {
            if self.only.as_deref().is_some_and(|only| only != entry.title) {
                continue;
            }
            let only_state = self
                .only_state
                .as_deref()
                .and_then(|label| entry.states.iter().position(|state| state.label == label));
            let chosen = only_state
                .or_else(|| self.shown.get(&(index, at)).copied())
                .unwrap_or(0)
                .min(entry.states.len().saturating_sub(1));
            let states: Vec<AnyElement> = entry
                .states
                .iter()
                .enumerate()
                .filter(|(at, _)| only_state.is_none_or(|only| only == *at))
                .map(|(shown, state)| {
                    let id = SharedString::from(format!("state-{index}-{at}-{shown}"));
                    v_flex()
                        .gap(grown(LABEL_GAP))
                        .child(
                            div()
                                .text_xs()
                                .text_color(palette.quiet)
                                .child(words(id, state.label)),
                        )
                        .child((state.show)(&ctx, window, cx))
                        .into_any_element()
                })
                .collect();
            let code = entry
                .states
                .get(chosen)
                .map(|state| sample::code_of(group.source, state.name))
                .unwrap_or_default();
            let this = cx.entity().downgrade();
            let pick = move |state: usize, _: &mut Window, cx: &mut App| {
                this.update(cx, |catalog, cx| {
                    catalog.shown.insert((index, at), state);
                    cx.notify();
                })
                .ok();
            };
            let code_id = SharedString::from(format!("code-{index}-{at}"));
            let card = Card::new().title(entry.title).child(
                v_flex()
                    .gap(grown(CARD_GAP))
                    .child(div().text_sm().text_color(palette.quiet).child(words(
                        SharedString::from(format!("about-{index}-{at}")),
                        entry.about,
                    )))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .items_start()
                            .gap(grown(STATES_GAP))
                            .children(states),
                    )
                    .when(entry.states.len() > 1, |card| {
                        card.child(
                            Tabs::new(
                                SharedString::from(format!("states-{index}-{at}")),
                                entry.states.iter().map(|state| state.label),
                            )
                            .look(TabsLook::Pills)
                            .name(format!("States of {}", entry.title))
                            .chosen(chosen)
                            .on_pick(pick),
                        )
                    })
                    .child(
                        CodeView::new(code_id, code)
                            .language("rust")
                            .copy("Copy", "Copied"),
                    ),
            );
            page = page.child(card);
        }
        page.into_any_element()
    }

    /// The page "Own colours": the roles of the palette an app may colour, for the appearance shown, and every
    /// part wears them at once.
    fn colours_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let names = ColorNames::default();
        let palette = Palette::of(cx);
        let light = self.sight.light;
        let own = if light {
            self.trying.own.light
        } else {
            self.trying.own.dark
        };
        type Role = (
            &'static str,
            fn(&Colours) -> Option<Hsla>,
            fn(&mut Colours, Hsla),
            fn(&Palette) -> Hsla,
        );
        let roles: [Role; 6] = [
            (
                "Accent",
                |c| c.accent,
                |c, v| c.accent = Some(v),
                |p| p.accent,
            ),
            (
                "Chosen",
                |c| c.chosen,
                |c, v| c.chosen = Some(v),
                |p| p.chosen,
            ),
            ("Slab", |c| c.slab, |c, v| c.slab = Some(v), |p| p.slab),
            ("Card", |c| c.card, |c, v| c.card = Some(v), |p| p.card),
            (WELL, |c| c.well, |c, v| c.well = Some(v), |p| p.well),
            ("Rail", |c| c.rail, |c, v| c.rail = Some(v), |p| p.rail_top),
        ];
        let fields = roles
            .into_iter()
            .enumerate()
            .map(|(index, (name, read, write, seen))| {
                let this = cx.entity().downgrade();
                let value = read(&own).unwrap_or_else(|| seen(&palette));
                // The well is a veil: it keeps how much it lets through, the other roles are solid.
                let veil = name == WELL;
                let value = if veil { value } else { value.alpha(1.) };
                h_flex()
                    .justify_between()
                    .gap(grown(CARD_GAP))
                    .child(div().text_sm().child(name))
                    .child(
                        ColorField::new(
                            SharedString::from(format!("own-{index}")),
                            name,
                            &names,
                            value,
                        )
                        .alpha(veil)
                        .on_change(move |colour, _, cx| {
                            this.update(cx, |catalog, cx| {
                                let side = if light {
                                    &mut catalog.trying.own.light
                                } else {
                                    &mut catalog.trying.own.dark
                                };
                                write(side, colour);
                                shell::colours(catalog.trying.own, cx);
                                cx.notify();
                            })
                            .ok();
                        }),
                    )
            });
        let reset = cx.entity().downgrade();
        v_flex()
            .gap(grown(PAGE_GAP))
            .child(
                Statement::new("Own colours.")
                    .lead(if light {
                        "For Papier, on all pages at once."
                    } else {
                        "For Graphit, on all pages at once."
                    }),
            )
            .child(
                Card::new().title("Roles of the palette").child(
                    v_flex()
                        .gap(grown(CARD_GAP))
                        .children(fields)
                        .child(div().text_sm().text_color(palette.quiet).child(
                            "Where an app colours a ground and no ink, Schimmer takes the ink from its \
                             brightness.",
                        ))
                        .child(h_flex().child(Key::new("own-reset", "Reset").on_click(move |_, _, cx| {
                            reset
                                .update(cx, |catalog, cx| {
                                    catalog.trying = Trying::default();
                                    shell::colours(catalog.trying.own, cx);
                                    cx.notify();
                                })
                                .ok();
                        }))),
                ),
            )
            .into_any_element()
    }
}

impl Render for Catalog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let page = |index: usize, icon: IconName, label: &'static str| {
            let this = this.clone();
            Page::new(
                icon,
                label,
                Rc::new(move |_, cx: &mut App| {
                    this.update(cx, |catalog, cx| {
                        catalog.page = index;
                        cx.notify();
                    })
                    .ok();
                }),
            )
        };
        let count = self.groups.len();
        let pages: Vec<Page> = self
            .groups
            .iter()
            .enumerate()
            .map(|(index, group)| page(index, group.icon, group.title).tip(group.lead))
            .collect();
        let own_colours =
            page(count, IconName::Palette, "Own colours").tip("Try own colours on all parts");
        let this = cx.entity().downgrade();
        let paper = RailKey::new(
            "papier",
            if self.sight.light {
                IconName::Moon
            } else {
                IconName::Sun
            },
            if self.sight.light {
                "Graphit"
            } else {
                "Papier"
            },
            Rc::new(move |window, cx| {
                this.update(cx, |catalog, cx| {
                    let sight = Sight {
                        light: !catalog.sight.light,
                        ..catalog.sight
                    };
                    catalog.set_sight(sight, window, cx);
                })
                .ok();
            }),
        );
        let settings = RailKey::new(
            "settings",
            IconName::Settings,
            "Settings",
            Rc::new(|window, cx| window.dispatch_action(Box::new(OpenSettings), cx)),
        );
        let navigation = if self.sight.docked {
            Navigation::Dock(
                DockBar::new()
                    .brand(IconName::GalleryVerticalEnd, "Schimmer")
                    .caption("Catalog")
                    .pages(pages.into_iter().chain([own_colours]))
                    .chosen(self.page)
                    .keys([paper, settings]),
            )
        } else {
            Navigation::Rail(
                Rail::new()
                    .side(self.sight.side)
                    .pages(pages)
                    .apart(own_colours)
                    .chosen(self.page)
                    .folded(self.folded.then_some(true)),
            )
        };
        let content = if self.page < count {
            self.group_page(self.page, window, cx)
        } else {
            self.colours_page(cx)
        };
        // Where the system has no menu bar of the app's own, the menus stand over the page.
        let content = match menus::bar("menus", "Menus", window, cx) {
            Some(bar) => v_flex()
                .size_full()
                .child(bar)
                .child(content)
                .into_any_element(),
            None => content,
        };
        let shell = match navigation {
            Navigation::Rail(rail) => Shell::new("catalog").rail(rail),
            Navigation::Dock(dock) => Shell::new("catalog").dock(dock),
        };
        let shell = shell
            .track_focus(&self.focus)
            .slab(
                Slab::new(SharedString::from(format!("page-{}", self.page)), content)
                    .min(PAGE_LEAST),
            )
            .float(Float::new("switches", self.switches(cx)).anchor(self.sight.float_anchor()));
        div()
            .relative()
            .size_full()
            .on_action(cx.listener(|catalog, _: &ToggleLight, window, cx| {
                let sight = Sight {
                    light: !catalog.sight.light,
                    ..catalog.sight
                };
                catalog.set_sight(sight, window, cx);
            }))
            .on_action(cx.listener(|catalog, _: &ToggleGlass, window, cx| {
                let sight = Sight {
                    glass: !catalog.sight.glass,
                    ..catalog.sight
                };
                catalog.set_sight(sight, window, cx);
            }))
            .when(self.desk, |root| {
                root.child(schimmer::look::desk(!self.sight.light))
            })
            .child(shell)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| {
        args.iter()
            .position(|arg| arg == name)
            .and_then(|at| args.get(at + 1))
            .cloned()
    };
    let flag = |name: &str| args.iter().any(|arg| arg == name);
    let sight = Sight {
        light: flag("--light"),
        glass: flag("--glass"),
        side: match value("--rail").as_deref() {
            Some("top") => Side::Top,
            Some("bottom") => Side::Bottom,
            _ => Side::Left,
        },
        docked: value("--rail").as_deref() == Some("dock"),
    };
    let shot = value("--shot").map(PathBuf::from);
    let heard = value("--a11y").map(PathBuf::from);
    let text_scale = value("--text-scale").map(|scale| {
        scale.parse::<f32>().unwrap_or_else(|_| {
            eprintln!("--text-scale takes a number, such as 1.25; not {scale:?}");
            std::process::exit(2)
        })
    });
    let scale = value("--scale").map_or(1., |scale| {
        scale.parse::<f32>().unwrap_or_else(|_| {
            eprintln!("--scale takes a number, such as 2; not {scale:?}");
            std::process::exit(2)
        })
    });
    let contrast = flag("--contrast");
    let folded = flag("--fold");
    let second = flag("--second");
    let folding = flag("--folding");
    let detail = value("--detail");
    if flag("--detail") && (detail.is_none() || !folding) {
        eprintln!("--detail wants the name of a task, and --folding the window it opens in");
        std::process::exit(2);
    }
    let typed = value("--typed");
    if flag("--typed") && typed.is_none() {
        eprintln!("--typed wants the words that stand in the chat's field that suggests");
        std::process::exit(2);
    }
    let drag = value("--drag").map(|places| {
        let numbers: Option<Vec<f32>> = places.split(',').map(|n| n.trim().parse().ok()).collect();
        match numbers.as_deref() {
            Some(&[from_x, from_y, to_x, to_y]) => {
                (point(px(from_x), px(from_y)), point(px(to_x), px(to_y)))
            }
            _ => {
                eprintln!("--drag wants where it begins and ends, in the window's pixels: X,Y,X,Y");
                std::process::exit(2);
            }
        }
    });
    // GPUI reads a key from a text that stays; these are read once and stay as long as the catalog runs.
    let keys: &'static str = value("--keys").unwrap_or_default().leak();
    let keys: Vec<Keystroke> = keys
        .split_whitespace()
        .map(|key| {
            Keystroke::parse(key).unwrap_or_else(|_| {
                eprintln!("--keys wants keys as a binding is written, such as \"right cmd-c\"; not {key:?}");
                std::process::exit(2);
            })
        })
        .collect();
    let only = value("--entry");
    if flag("--entry") && only.is_none() {
        eprintln!("--entry wants the title of an entry");
        std::process::exit(2);
    }
    // The page an entry asked for stands on: that title must be one of the catalog's.
    let entry_page = only.as_deref().map(|title| {
        let pages = groups::all();
        pages
            .iter()
            .position(|group| group.entries.iter().any(|entry| entry.title == title))
            .unwrap_or_else(|| {
                eprintln!("no entry is called \"{title}\"; the entries are:");
                for group in &pages {
                    for entry in &group.entries {
                        eprintln!("  {}: {}", group.title, entry.title);
                    }
                }
                std::process::exit(2);
            })
    });
    let only_state = value("--state");
    if flag("--state") && (only_state.is_none() || only.is_none()) {
        eprintln!("--state wants the label of a state, and --entry the entry it is of");
        std::process::exit(2);
    }
    // That label must be one of the entry's states.
    if let (Some(title), Some(label)) = (only.as_deref(), only_state.as_deref()) {
        let pages = groups::all();
        let entry = pages
            .iter()
            .flat_map(|group| &group.entries)
            .find(|entry| entry.title == title);
        if let Some(entry) = entry
            && !entry.states.iter().any(|state| state.label == label)
        {
            eprintln!("\"{title}\" has no state \"{label}\"; its states are:");
            for state in &entry.states {
                eprintln!("  {}", state.label);
            }
            std::process::exit(2);
        }
    }
    let first_page = value("--page")
        .and_then(|page| page.parse().ok())
        .or(entry_page)
        .unwrap_or(0usize);
    let (width, height) = value("--window")
        .and_then(|size| {
            let (w, h) = size.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or(WINDOW);
    // The catalog's own texts are English: the parts speak it too. Its pictures write numbers and days as the
    // United States do, whatever the machine they are taken on.
    schimmer::lang::set(schimmer::lang::Lang::En);
    if shot.is_some() {
        schimmer::formats::set(Some(schimmer::formats::Formats::of_locale("en-US")));
    }
    let start = Start {
        sight,
        first_page,
        size: (width, height),
        text_scale,
        contrast,
        folded,
        second,
        folding,
        detail,
        typed,
        drag,
        keys,
        only,
        only_state,
        desk: shot.is_some(),
    };
    // A picture is drawn without a window on the screen: nothing takes the focus.
    if let Some(path) = shot {
        shoot(start, &path, scale);
        return;
    }
    application().with_assets(CatalogAssets).run(move |cx| {
        let opening = start.open(cx);
        cx.spawn(async move |cx| match opening.await {
            Ok(window) => {
                if let Some(path) = heard {
                    cx.update(|cx| schimmer::look::listen(window, path, cx));
                }
            }
            Err(err) => {
                eprintln!("the window did not open: {err}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}

/// Draws the catalog as `start` says into the picture `path`, `scale` of its pixels to one of the window's, without a
/// window on the screen.
#[cfg(feature = "shots")]
fn shoot(start: Start, path: &std::path::Path, scale: f32) {
    let open = |cx: &mut App| start.open(cx);
    if let Err(err) = schimmer::look::render_scaled(CatalogAssets, open, path, scale) {
        eprintln!("no picture was taken: {err}");
        std::process::exit(1);
    }
}

/// Without the feature `shots` no picture can be taken.
#[cfg(not(feature = "shots"))]
fn shoot(_: Start, _: &std::path::Path, _: f32) {
    eprintln!("a picture needs a build with `--features shots`");
    std::process::exit(2);
}

/// How the catalog starts: what its arguments asked for.
struct Start {
    sight: Sight,
    first_page: usize,
    size: (f32, f32),
    text_scale: Option<f32>,
    contrast: bool,
    folded: bool,
    second: bool,
    /// The window whose list of boards folds, alone.
    folding: bool,
    /// The task whose details stand open in that window.
    detail: Option<String>,
    /// What is written in the chat's field that suggests, the focus in it: the list for it stands open.
    typed: Option<String>,
    /// Where the pointer is dragged from and to once the page stands.
    drag: Option<(Point<Pixels>, Point<Pixels>)>,
    /// The keys pressed after that.
    keys: Vec<Keystroke>,
    only: Option<String>,
    only_state: Option<String>,
    /// A picture is taken: the painted desktop lies behind the glass.
    desk: bool,
}

impl Start {
    /// Readies the app — its theme, keys, menus, the system's settings asked for — and opens its window: the task
    /// ends with it once it stands.
    fn open(self, cx: &mut App) -> Task<Result<AnyWindowHandle>> {
        let Start {
            sight,
            first_page,
            size: (width, height),
            text_scale,
            contrast,
            folded,
            second,
            folding,
            detail,
            typed,
            drag,
            keys,
            only,
            only_state,
            desk,
        } = self;
        gpui_kit::init(cx);
        theme::install(cx);
        shell::bind_keys(cx);
        schimmer::undo::init(cx);
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_action(|_: &OpenSettings, cx| groups::windows::open_settings(cx));
        cx.on_action(|_: &NewWindow, cx| groups::windows::open_second(cx));
        set_menus(sight, cx);
        shell::dress(sight.appearance(), sight.glass(), None, cx);
        if text_scale.is_some() {
            shell::set_text_scale(text_scale, cx);
        }
        if contrast {
            shell::set_needs(
                Some(shell::Needs {
                    more_contrast: true,
                    solid: true,
                    ..shell::needs(cx)
                }),
                cx,
            );
        }
        let opening = Opening::main(width, height)
            .least(WINDOW_LEAST.0, WINDOW_LEAST.1)
            .side(sight.side)
            .title("Schimmer Catalog");
        let opening = if sight.docked {
            opening.dock()
        } else {
            opening
        };
        // The second window alone, as the catalog's, to be looked at or drawn into a picture.
        if second {
            let opening = Opening::main(width, height)
                .side(Side::Bottom)
                .title("Second window");
            let dark = desk.then_some(!sight.light);
            let opened = window::open(&opening, cx, move |_, cx| {
                cx.new(|_| groups::windows::Second { desk: dark })
            });
            return handle_of(opened, cx);
        }
        if folding {
            let opening = Opening::main(width, height)
                .side(Side::Bottom)
                .title("Boards");
            let dark = desk.then_some(!sight.light);
            let opened = window::open(&opening, cx, move |_, cx| {
                cx.new(|cx| groups::windows::Folding::new(dark, folded, detail.as_deref(), cx))
            });
            return handle_of(opened, cx);
        }
        let opened = window::open(&opening, cx, move |window, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                let store = Store::new(window, cx);
                if let Some(typed) = typed {
                    store.ask_input.update(cx, |input, cx| {
                        input.insert(typed, window, cx);
                        input.focus(window, cx);
                    });
                }
                Catalog {
                    sight,
                    page: first_page,
                    store,
                    groups: Rc::new(groups::all()),
                    shown: HashMap::new(),
                    trying: Trying::default(),
                    desk,
                    only,
                    only_state,
                    folded,
                    focus,
                }
            })
        });
        let opened = handle_of(opened, cx);
        if drag.is_none() && keys.is_empty() {
            return opened;
        }
        cx.spawn(async move |cx| {
            let window = opened.await?;
            cx.spawn(async move |cx| {
                // Each is answered in a frame of its own, as a hand's are.
                for event in drag.into_iter().flat_map(|(from, to)| dragged(from, to)) {
                    cx.background_executor().timer(STANDS).await;
                    window.update(cx, |_, window, cx| window.dispatch_event(event, cx))?;
                }
                for key in keys {
                    cx.background_executor().timer(NEXT_KEY).await;
                    window.update(cx, |_, window, cx| window.dispatch_keystroke(key, cx))?;
                }
                Result::<()>::Ok(())
            })
            .detach();
            Ok(window)
        })
    }
}

/// How long the page is given to stand before the pointer comes, and between what it does.
const STANDS: Duration = Duration::from_millis(130);
/// How long after one key the next is pressed: many fit into the frames a picture waits for.
const NEXT_KEY: Duration = Duration::from_millis(10);

/// What a hand does that drags with the left button.
fn dragged(from: Point<Pixels>, to: Point<Pixels>) -> [PlatformInput; 3] {
    let button = MouseButton::Left;
    [
        PlatformInput::MouseDown(MouseDownEvent {
            button,
            position: from,
            click_count: 1,
            ..Default::default()
        }),
        PlatformInput::MouseMove(MouseMoveEvent {
            position: to,
            pressed_button: Some(button),
            ..Default::default()
        }),
        PlatformInput::MouseUp(MouseUpEvent {
            button,
            position: to,
            click_count: 1,
            ..Default::default()
        }),
    ]
}

/// The window `opened` ends with, without its view.
fn handle_of<V: 'static>(
    opened: Task<Result<(AnyWindowHandle, Entity<V>)>>,
    cx: &mut App,
) -> Task<Result<AnyWindowHandle>> {
    cx.spawn(async move |_| opened.await.map(|(window, _)| window))
}
