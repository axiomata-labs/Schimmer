//! Schimmer's gallery (`docs/plans/library.md` Q7, Q20): the library's own window, showing its parts in every state —
//! light and dark, glass and solid. Step 1 of the plan: the shell itself, with a float that switches what it shows.
//!
//! `cargo run -p schimmer --example gallery -- [--light] [--glass] [--rail left|top|bottom] [--slabs N] [--red] [--own]
//! [--page N] [--palette]`; a picture without a screen (no glass, a painted desktop): `--features shots` and
//! `--shot FILE.png [--window WxH]`. Another typeface than the library's Inter (Q12): `--font FILE.ttf|FOLDER
//! --family NAME` — a folder holds a file per weight; `--family NAME` alone takes one the system has.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::assets::{Assets, IconName};
use gpui_kit::base::slider::SliderState;
use gpui_kit::base::{OtpState, TimeFieldState};
use gpui_kit::component::input::{InputState, TextareaState};
use gpui_kit::component::{Theme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use schimmer::grid::{Cell, Grid, Size};
use schimmer::menus::{self, Entry, Menu};
use schimmer::parts::{
    Accordion, Avatar, Badge, BadgeTone, BoxNames, Breadcrumb, Calendar, CalendarNames, Card,
    Check, Chip, Choice, Column, Combobox, Command, CommandPalette, ContextMenu, DateField, Dialog,
    Disclosure, Divider, DropTakes, DropZone, DropdownKey, EmptyState, Facts, Figure, Fit, Form,
    FormField, HoverCard, Kbd, Key, Link, LongList, MenuBar, MenuItem, NaiveDate, Notice,
    NoticeTone, NumberField, Order, OtpField, Pagination, PasswordField, Picker, Picture, Pictures,
    Popover, Progress, Radio, Radios, Row, SearchField, SectionHeading, SettingRow, ShortcutField,
    Skeleton, Slider, Spinner, Split, SplitKey, Statement, Stepper, Switch as Toggle, Table, Tabs,
    TabsLook, Tags, TextArea, TextField, TimeField, Tip, Toast, ToggleGroup, ToggleItem, Toolbar,
    Tree, TreeItem, Trend, show_toast,
};
use schimmer::parts::{
    AspectRatio, BarChart, Carousel, CodeView, ColorField, ColorNames, ColorPicker, Datelike as _,
    Dock, DockArea, DockTab, Gauge, LineChart, Markdown, PieChart, ScrollArea, Series, Sparkline,
    Weekday,
};
use schimmer::shell::{
    self, Anchor, Colours, Float, Ground, OwnColours, Page, Palette, Rail, Shell, Side, Slab,
};
use schimmer::theme::{self, Appearance, Glass};

actions!(gallery, [Quit]);

// The icons the gallery shows beyond the ones gpui-kit embeds by default: an app names those it uses.
gpui_kit::assets::icon_assets!(
    ExtraIcons,
    [Bold, Italic, Underline, Command, Image, Palette]
);

/// gpui-kit's icons and the gallery's extra ones.
struct GalleryAssets;

impl AssetSource for GalleryAssets {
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

/// Tells the gallery what was done last on the page "Befehle".
type Did = Rc<dyn Fn(String, &mut App)>;

/// The glass's opacity the gallery shows, percent.
const GLASS_OPACITY: u8 = 70;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Sight {
    light: bool,
    glass: bool,
    side: Side,
    slabs: usize,
    red: bool,
    /// The gallery's own colours (Q22) instead of the library's.
    own: bool,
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
}

struct Gallery {
    sight: Sight,
    page: usize,
    switch: bool,
    choice: usize,
    /// The parts' own states on the page "Knöpfe".
    board: Board,
    /// The fields and sliders on the page "Werte".
    fields: Fields,
    /// The chips and the shortcut on the page "Eingabe".
    tags: Vec<SharedString>,
    shortcut: Option<SharedString>,
    /// The page "Befehle": the marks on, whether the palette is open, and what was done last.
    marks: Vec<bool>,
    palette: bool,
    done: SharedString,
    /// The page "Zeit": the day chosen, and a span of days.
    day: Option<NaiveDate>,
    span: (Option<NaiveDate>, Option<NaiveDate>),
    /// The page "Wege": the page of the list shown, the step at hand, the folder and the row chosen.
    list_page: usize,
    step: usize,
    folder: Option<Vec<usize>>,
    voice_row: Option<usize>,
    /// The page "Raum": the dock's areas, each its tabs and the one shown.
    dock: Vec<(Vec<&'static str>, usize)>,
    /// The page "Farbe": the colour chosen, and the accent's.
    colour: Hsla,
    accent: Hsla,
    /// The page "Inhalt": the slide shown.
    slide: usize,
    /// A painted desktop behind the slabs, for a picture taken without a screen.
    desk: bool,
    /// The gallery's focus, held by the shell's root: its keys (⌘0, Esc) count from the start.
    focus: FocusHandle,
}

/// What the parts on the page "Knöpfe" stand at.
struct Board {
    switch: bool,
    check: bool,
    radio: usize,
    choice: usize,
    line_tab: usize,
    pill_tab: usize,
    /// The chips on the page "Anzeige": which are chosen, and whether the added one is still there.
    chips: [bool; 3],
    added: bool,
    /// The row chosen on the page "Anzeige".
    row: usize,
    /// The table on the page "Anzeige": what it is sorted by, and its row chosen.
    sort: (usize, Order),
    /// The voice chosen, by name: it stays chosen wherever a sort puts it.
    picked: Option<&'static str>,
    /// The overlays on the page "Ebenen".
    voice: Option<usize>,
    popover: bool,
    dialog: bool,
    more: bool,
    section: Option<usize>,
}

impl Default for Board {
    fn default() -> Self {
        Self {
            switch: true,
            check: true,
            radio: 1,
            choice: 1,
            line_tab: 0,
            pill_tab: 1,
            chips: [true, false, false],
            added: true,
            row: 0,
            sort: (0, Order::Rising),
            picked: Some("Ben Kessler"),
            voice: Some(0),
            popover: false,
            dialog: false,
            more: false,
            section: Some(0),
        }
    }
}

/// The fields and sliders on the page "Werte": they keep their own text and measure.
struct Fields {
    name: Entity<InputState>,
    search: Entity<InputState>,
    note: Entity<TextareaState>,
    count: Entity<InputState>,
    volume: Entity<SliderState>,
    pitch: Entity<SliderState>,
    span: Entity<SliderState>,
    /// A slider that cannot be moved, and the parts on the card: each part keeps a state of its own.
    held: Entity<SliderState>,
    card_volume: Entity<SliderState>,
    card_search: Entity<InputState>,
    /// The form on the page "Formulare".
    form_name: Entity<InputState>,
    form_mail: Entity<InputState>,
    form_note: Entity<TextareaState>,
    code: Entity<OtpState>,
    /// The fields on the page "Eingabe".
    city: Entity<InputState>,
    tag: Entity<InputState>,
    password: Entity<InputState>,
    /// The command palette's field on the page "Befehle".
    command: Entity<InputState>,
    /// The time field on the page "Zeit".
    time: Entity<TimeFieldState>,
}

impl Fields {
    fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            name: cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("Name der Stimme")
                    .default_value("Aurora")
            }),
            search: cx.new(|cx| InputState::new(window, cx).placeholder("Stimmen suchen")),
            note: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .placeholder("Wie soll sie klingen?")
                    .rows(3)
            }),
            count: cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value("3")
                    .step(1.)
                    .min(1.)
                    .max(12.)
            }),
            volume: cx.new(|_| {
                SliderState::new()
                    .min(0.)
                    .max(100.)
                    .step(1.)
                    .default_value(64.)
            }),
            held: cx.new(|_| {
                SliderState::new()
                    .min(0.)
                    .max(100.)
                    .step(1.)
                    .default_value(64.)
            }),
            card_volume: cx.new(|_| {
                SliderState::new()
                    .min(0.)
                    .max(100.)
                    .step(1.)
                    .default_value(40.)
            }),
            card_search: cx.new(|cx| InputState::new(window, cx).placeholder("Stimmen suchen")),
            form_name: cx.new(|cx| InputState::new(window, cx).default_value("Ada Lovelace")),
            form_mail: cx.new(|cx| InputState::new(window, cx).default_value("ada@beispiel")),
            form_note: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .placeholder("Was wir wissen sollten")
                    .rows(3)
            }),
            code: cx.new(|cx| OtpState::new(6, window, cx).default_value("482")),
            city: cx.new(|cx| InputState::new(window, cx).placeholder("Stadt")),
            tag: cx.new(|cx| InputState::new(window, cx).placeholder("Schlagwort und Enter")),
            password: cx.new(|cx| {
                InputState::new(window, cx)
                    .masked(true)
                    .default_value("geheim123")
            }),
            command: cx.new(|cx| InputState::new(window, cx).placeholder("Befehl suchen")),
            time: cx.new(|cx| TimeFieldState::new(window, cx)),
            pitch: cx.new(|_| {
                SliderState::new()
                    .min(-12.)
                    .max(12.)
                    .step(1.)
                    .default_value(3.)
            }),
            span: cx.new(|_| {
                SliderState::new()
                    .min(0.)
                    .max(24.)
                    .step(1.)
                    .default_value((8., 18.))
            }),
        }
    }
}

/// A picture of the gallery's own, drawn for it: `name` in `examples/pictures`.
fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples/pictures")
        .join(format!("{name}.png"))
}

/// The page "Hinweise": the tooltip, notices, placeholders, keys shown and a split (card #209).
fn hints() -> AnyElement {
    let notices = v_flex()
        .gap(px(10.))
        .child(
            Notice::new(
                "info",
                NoticeTone::Info,
                "Drei Einträge warten auf Prüfung.",
            )
            .text("Sie erscheinen, sobald jemand sie freigibt."),
        )
        .child(
            Notice::new("success", NoticeTone::Success, "Gespeichert.")
                .closable("Hinweis schließen", |_, _, _| {}),
        )
        .child(
            Notice::new(
                "warning",
                NoticeTone::Warning,
                "Der Speicher ist fast voll.",
            )
            .text("Noch 2 GB frei.")
            .action("Aufräumen", |_, _, _| {}),
        )
        .child(
            Notice::new("danger", NoticeTone::Danger, "Keine Verbindung.")
                .text("Der Server antwortet nicht.")
                .action("Erneut versuchen", |_, _, _| {})
                .closable("Hinweis schließen", |_, _, _| {}),
        );
    let keys = h_flex()
        .gap(px(16.))
        .flex_wrap()
        .child(Kbd::new("cmd-k"))
        .child(Kbd::new("cmd-shift-p"))
        .child(Kbd::new("ctrl-enter"))
        .child(Kbd::new("escape"))
        .child(Key::icon_only("tip-search", IconName::Search, "Suchen"))
        .child(
            div()
                .id("tip-keys")
                .text_sm()
                .child("Mit Tasten im Tooltip")
                .tooltip(|window, cx| Tip::new("Befehle").keys("cmd-shift-p").build(window, cx)),
        );
    let waiting = h_flex()
        .gap(px(14.))
        .items_start()
        .child(Skeleton::circle("wait-avatar", 40.))
        .child(
            v_flex()
                .flex_1()
                .gap(px(14.))
                .child(Skeleton::line("wait-title").width(180.))
                .child(Skeleton::lines("wait-text", 3))
                .child(Skeleton::block("wait-picture", 90.)),
        );
    let split = div().h(px(220.)).child(
        Split::new(
            "split",
            "Breite der Liste",
            v_flex()
                .p(px(12.))
                .gap(px(6.))
                .text_sm()
                .children(["Anna", "Bruno", "Clara", "David"].map(|name| div().child(name))),
            div()
                .p(px(12.))
                .text_sm()
                .child("Die Naht lässt sich ziehen, mit ← → bewegen, mit Enter zurücksetzen."),
        )
        .min(120., 200.)
        .share(0.35),
    );
    v_flex()
        .gap(px(16.))
        .child(Statement::new("Hinweise.").lead("Was eine Seite sagt, ohne zu stören."))
        .child(Card::new().title("Hinweise im Inhalt").child(notices))
        .child(Card::new().title("Tasten und Tooltips").child(keys))
        .child(Card::new().title("Während es lädt").child(waiting))
        .child(Card::new().title("Eine Naht, die sich zieht").child(split))
        .into_any_element()
}

/// The page "Bilder": pictures, alone and as a set (step 3, Q16).
fn pictures() -> AnyElement {
    let names = || BoxNames::new("Schließen", "Zurück", "Weiter");
    v_flex()
        .gap(px(16.))
        .child(Statement::new("Bilder.").lead("Ein Klick zeigt sie groß."))
        .child(
            Grid::new("pictures-grid").cells([
                Cell::new(
                    Picture::new("dunes", sample("dunes"), "Dünen am Abend")
                        .ratio(3. / 2.)
                        .caption("Zugeschnitten, mit Bildunterschrift")
                        .opens(names()),
                )
                .at(Size::Medium, 6),
                Cell::new(
                    Picture::new("sea", sample("sea"), "Das Meer")
                        .ratio(1.)
                        .fit(Fit::Contain)
                        .caption("Ganz gezeigt")
                        .opens(names()),
                )
                .at(Size::Medium, 3),
                Cell::new(
                    Picture::new("missing", sample("fehlt"), "Ein Bild, das fehlt")
                        .ratio(3. / 4.)
                        .caption("Kann nicht geladen werden"),
                )
                .at(Size::Medium, 3),
            ]),
        )
        .child(SectionHeading::new("set-heading", "Eine Reihe").note("← → in der Großansicht"))
        .child(
            Pictures::new("set", 4. / 3., names())
                .across(4)
                .picture(sample("dunes"), "Dünen", Some("Dünen".into()))
                .picture(sample("sea"), "Meer", Some("Meer".into()))
                .picture(sample("forest"), "Wald", Some("Wald".into()))
                .picture(sample("night"), "Nacht", Some("Nacht".into())),
        )
        .into_any_element()
}

/// Colours of its own, to show an app may have them (Q22): a blue rail, sand slabs on Papier, blue-grey ones on
/// Graphit.
fn own_colours() -> OwnColours {
    OwnColours {
        light: Colours {
            rail: Some(hsla(222. / 360., 0.42, 0.24, 1.)),
            slab: Some(hsla(40. / 360., 0.32, 0.92, 1.)),
            card: Some(hsla(40. / 360., 0.4, 0.98, 1.)),
            ..Colours::default()
        },
        dark: Colours {
            rail: Some(hsla(222. / 360., 0.38, 0.13, 1.)),
            slab: Some(hsla(222. / 360., 0.18, 0.17, 1.)),
            card: Some(hsla(222. / 360., 0.16, 0.22, 1.)),
            ..Colours::default()
        },
    }
}

/// Dresses the theme for `sight`, with GEO's red as the accent where asked.
fn dress(sight: Sight, window: Option<&mut Window>, cx: &mut App) {
    shell::dress(sight.appearance(), sight.glass(), window, cx);
    shell::colours(
        if sight.own {
            own_colours()
        } else {
            OwnColours::default()
        },
        cx,
    );
    if sight.red {
        let red = hsla(6. / 360., 0.62, 0.45, 1.);
        Theme::update(cx, |theme| {
            theme.primary = red;
            theme.primary_hover = red.blend(hsla(0., 0., 1., 0.1));
            theme.primary_active = red.blend(hsla(0., 0., 0., 0.1));
        });
    }
}

impl Gallery {
    fn set(&mut self, sight: Sight, window: &mut Window, cx: &mut Context<Self>) {
        self.sight = sight;
        dress(sight, Some(window), cx);
        cx.notify();
    }

    /// The float that switches what the gallery shows.
    fn switches(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let sight = self.sight;
        let this = cx.entity().downgrade();
        let pick = move |change: fn(Sight, usize) -> Sight| {
            let this = this.clone();
            move |index: usize, window: &mut Window, cx: &mut App| {
                this.update(cx, |gallery, cx| {
                    gallery.set(change(sight, index), window, cx)
                })
                .ok();
            }
        };
        h_flex()
            .h(px(48.))
            .px(px(8.))
            .gap(px(8.))
            .child(segmented(
                "appearance",
                ["Graphit", "Papier"].map(SharedString::from),
                usize::from(sight.light),
                pick(|sight, index| Sight {
                    light: index == 1,
                    ..sight
                }),
            ))
            .child(segmented(
                "glass",
                ["Deckend", "Glas"].map(SharedString::from),
                usize::from(sight.glass),
                pick(|sight, index| Sight {
                    glass: index == 1,
                    ..sight
                }),
            ))
            .child(segmented(
                "side",
                ["Links", "Oben", "Unten"].map(SharedString::from),
                match sight.side {
                    Side::Left => 0,
                    Side::Top => 1,
                    Side::Bottom => 2,
                },
                pick(|sight, index| Sight {
                    side: [Side::Left, Side::Top, Side::Bottom][index],
                    ..sight
                }),
            ))
            .child(segmented(
                "slabs",
                ["1", "2", "3", "4"].map(SharedString::from),
                sight.slabs - 1,
                pick(|sight, index| Sight {
                    slabs: index + 1,
                    ..sight
                }),
            ))
            .child(segmented(
                "colours",
                ["Schimmer", "Eigene"].map(SharedString::from),
                usize::from(sight.own),
                pick(|sight, index| Sight {
                    own: index == 1,
                    ..sight
                }),
            ))
    }

    /// The page "Knöpfe": the new parts (step 3, keys, choices and tabs) in their states.
    fn board(&self, cx: &mut Context<Self>) -> AnyElement {
        let board = &self.board;
        let this = cx.entity().downgrade();
        let set = move |change: fn(&mut Board, usize)| {
            let this = this.clone();
            move |value: usize, _: &mut Window, cx: &mut App| {
                this.update(cx, |gallery, cx| {
                    change(&mut gallery.board, value);
                    cx.notify();
                })
                .ok();
            }
        };
        let section = |title: &'static str, body: AnyElement| Card::new().title(title).child(body);
        let row = || h_flex().gap(px(10.)).flex_wrap().items_center();
        let flip = set(|board, on| board.switch = on == 1);
        let tick = set(|board, on| board.check = on == 1);
        v_flex()
            .gap(px(16.))
            .child(Statement::new("Knöpfe, Auswahl, Reiter.").lead("Schritt 3, erste Gruppe."))
            .child(section(
                "Reiter",
                v_flex()
                    .gap(px(16.))
                    .child(
                        Tabs::new("line-tabs", ["Übersicht", "Entwürfe", "Verlauf", "Quellen"])
                            .count(1, "3")
                            .chosen(board.line_tab)
                            .on_pick(set(|board, tab| board.line_tab = tab)),
                    )
                    .child(
                        Tabs::new("pill-tabs", ["Alle", "Stimmen", "Aufnahmen"])
                            .look(TabsLook::Pills)
                            .count(2, "12")
                            .chosen(board.pill_tab)
                            .on_pick(set(|board, tab| board.pill_tab = tab)),
                    )
                    .into_any_element(),
            ))
            .child(section(
                "Knöpfe",
                v_flex()
                    .gap(px(12.))
                    .child(
                        row()
                            .child(Key::new("key-plain", "Abbrechen"))
                            .child(Key::new("key-icon", "Teilen").icon(IconName::ExternalLink))
                            .child(Key::new("key-quiet", "Mehr").quiet())
                            .child(Key::new("key-grave", "Löschen").grave())
                            .child(Key::icon_only(
                                "key-only",
                                IconName::Settings,
                                "Einstellungen",
                            ))
                            .child(Key::new("key-primary", "Speichern").primary()),
                    )
                    .child(
                        row()
                            .child(Key::new("key-chosen", "Gewählt").chosen(true))
                            .child(Key::new("key-off", "Gesperrt").disabled(true))
                            .child(
                                Key::new("key-primary-off", "Gesperrt")
                                    .primary()
                                    .disabled(true),
                            ),
                    )
                    .into_any_element(),
            ))
            .child(section(
                "Auswahl",
                v_flex()
                    .gap(px(14.))
                    .child(
                        Choice::new("board-choice", ["Tag", "Woche", "Monat", "Jahr"])
                            .chosen(board.choice)
                            .on_pick(set(|board, option| board.choice = option)),
                    )
                    .child(
                        row()
                            .gap(px(18.))
                            .child(
                                Toggle::new("board-switch", "Mitschnitt")
                                    .on(board.switch)
                                    .on_click(move |on, window, cx| {
                                        flip(usize::from(*on), window, cx)
                                    }),
                            )
                            .child(div().text_sm().child("Mitschnitt"))
                            .child(
                                Toggle::new("board-switch-off", "Gesperrt")
                                    .on(true)
                                    .disabled(true),
                            ),
                    )
                    .child(
                        row()
                            .gap(px(18.))
                            .child(
                                Check::new("board-check", "Untertitel")
                                    .ticked(board.check)
                                    .on_click(move |on, window, cx| {
                                        tick(usize::from(*on), window, cx)
                                    }),
                            )
                            .child(Check::new("board-half", "Einige Quellen").half())
                            .child(Check::new("board-check-off", "Gesperrt").disabled(true)),
                    )
                    .child(
                        Radios::new(
                            "board-radios",
                            "Lautstärke",
                            [
                                Radio::new("Leise"),
                                Radio::new("Normal"),
                                Radio::new("Laut"),
                                Radio::new("Gesperrt").disabled(true),
                            ],
                        )
                        .across()
                        .chosen(board.radio)
                        .on_pick(set(|board, radio| board.radio = radio)),
                    )
                    .into_any_element(),
            ))
            .into_any_element()
    }

    /// The page "Anzeige": what shows (step 3, the third group).
    fn shows(&self, cx: &mut Context<Self>) -> AnyElement {
        let board = &self.board;
        let this = cx.entity().downgrade();
        let change = move |change: Box<dyn Fn(&mut Board)>| {
            let this = this.clone();
            move |cx: &mut App| {
                this.update(cx, |gallery, cx| {
                    change(&mut gallery.board);
                    cx.notify();
                })
                .ok();
            }
        };
        let chip = |index: usize, label: &'static str| {
            let toggle = change(Box::new(move |board: &mut Board| {
                board.chips[index] = !board.chips[index]
            }));
            Chip::new(("chip", index), label)
                .chosen(board.chips[index])
                .on_click(move |_, _, cx| toggle(cx))
        };
        let remove = change(Box::new(|board: &mut Board| board.added = false));
        let row = |index: usize, title: &'static str, detail: &'static str| {
            let pick = change(Box::new(move |board: &mut Board| board.row = index));
            Row::new(("row", index), title)
                .detail(detail)
                .leading(Avatar::new(title))
                .chosen(board.row == index)
                .on_click(move |_, _, cx| pick(cx))
        };
        v_flex()
            .gap(px(16.))
            .child(Statement::new("Was sich zeigt.").lead("Schritt 3, dritte Gruppe."))
            .child(
                h_flex()
                    .gap(px(8.))
                    .flex_wrap()
                    .child(chip(0, "Alle Quellen"))
                    .child(chip(1, "Nur Stimmen"))
                    .child(chip(2, "Diese Woche"))
                    .when(board.added, |chips| {
                        chips.child(
                            Chip::new("chip-added", "Deutsch")
                                .chosen(true)
                                .on_remove("Deutsch entfernen", move |_, cx| remove(cx)),
                        )
                    })
                    .child(
                        Chip::new("chip-off", "Gesperrt")
                            .disabled(true)
                            .on_click(|_, _, _| {}),
                    ),
            )
            .child(
                Grid::new("show-figures").cells([
                    Cell::new(
                        Figure::new("Sichtbarkeit", "48 %")
                            .icon(IconName::Eye)
                            .trend(Trend::Up, "+6 seit letzter Woche"),
                    )
                    .at(Size::Medium, 6)
                    .at(Size::Wide, 4),
                    Cell::new(
                        Figure::new("Erwähnungen", "1.284")
                            .icon(IconName::BookOpen)
                            .trend(Trend::Down, "−3 % in 30 Tagen"),
                    )
                    .at(Size::Medium, 6)
                    .at(Size::Wide, 4),
                    Cell::new(
                        Figure::new("Quellen", "37")
                            .icon(IconName::Inbox)
                            .note("davon 12 neu"),
                    )
                    .at(Size::Wide, 4),
                ]),
            )
            .child(SectionHeading::new("voices-heading", "Stimmen").note("3 von 12"))
            .child(
                v_flex()
                    .gap(px(2.))
                    .child(row(0, "Aurora", "Deutsch · warm"))
                    .child(row(1, "Ben Kessler", "Deutsch · klar"))
                    .child(
                        Row::new("row-badge", "Clara Ostrow")
                            .detail("Englisch")
                            .leading(Avatar::new("Clara Ostrow"))
                            .trailing(Badge::new("neu").tone(BadgeTone::Live)),
                    ),
            )
            .child(SectionHeading::new("table-heading", "Alle Stimmen").note("sortierbar"))
            .child(self.voices(cx))
            .child(Divider::new())
            .child(SectionHeading::new("loading-heading", "Laden"))
            .child(
                h_flex()
                    .gap(px(16.))
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .child(Progress::new("loading", "Stimme wird geladen").done(62.)),
                    )
                    .child(Badge::new("62 %"))
                    .child(Badge::new("Fehler").tone(BadgeTone::Grave)),
            )
            .child(
                h_flex()
                    .gap(px(16.))
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .child(Progress::new("waiting", "Quellen werden gesucht")),
                    )
                    .child(Spinner::new("spinner", "Wird gesucht")),
            )
            .child(
                Card::new().child(
                    EmptyState::new(IconName::Mic, "Noch keine eigene Stimme.")
                        .lead("Sprich eine Minute vor, dann klingt sie wie du.")
                        .key(Key::new("record", "Aufnehmen").primary()),
                ),
            )
            .into_any_element()
    }

    /// The page "Ebenen": what lies over the page (step 3, the last group).
    fn layers(&self, cx: &mut Context<Self>) -> AnyElement {
        let board = &self.board;
        let this = cx.entity().downgrade();
        let change = move |change: fn(&mut Board)| {
            let this = this.clone();
            move |_: &mut Window, cx: &mut App| {
                this.update(cx, |gallery, cx| {
                    change(&mut gallery.board);
                    cx.notify();
                })
                .ok();
            }
        };
        let pick_voice = {
            let this = cx.entity().downgrade();
            move |voice: usize, _: &mut Window, cx: &mut App| {
                this.update(cx, |gallery, cx| {
                    gallery.board.voice = Some(voice);
                    cx.notify();
                })
                .ok();
            }
        };
        let open_popover = change(|board: &mut Board| board.popover = !board.popover);
        let close_popover = change(|board: &mut Board| board.popover = false);
        let open_dialog = change(|board: &mut Board| board.dialog = true);
        let close_dialog = change(|board: &mut Board| board.dialog = false);
        let (cancel, delete) = (close_dialog.clone(), close_dialog.clone());
        let more = {
            let toggle = change(|board: &mut Board| board.more = !board.more);
            move |_: &bool, window: &mut Window, cx: &mut App| toggle(window, cx)
        };
        let section = {
            let this = cx.entity().downgrade();
            move |section: Option<usize>, _: &mut Window, cx: &mut App| {
                this.update(cx, |gallery, cx| {
                    gallery.board.section = section;
                    cx.notify();
                })
                .ok();
            }
        };
        let toast = |says: &'static str, grave: bool| {
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                let toast = Toast::new(says, "Schließen");
                let toast = if grave {
                    toast.grave()
                } else {
                    toast.key("Rückgängig", |_, _| {})
                };
                show_toast(toast, cx);
            }
        };
        v_flex()
            .gap(px(16.))
            .child(Statement::new("Was darüber liegt.").lead("Schritt 3, letzte Gruppe."))
            .child(
                h_flex()
                    .gap(px(12.))
                    .flex_wrap()
                    .items_center()
                    .child(
                        Picker::new(
                            "voice-picker",
                            "Stimme",
                            ["Aurora", "Ben Kessler", "Clara Ostrow", "Dario Neri", "Edda Lund"],
                        )
                        .placeholder("Stimme wählen")
                        .chosen(board.voice)
                        .on_pick(pick_voice),
                    )
                    .child(
                        Popover::new(
                            "about-voice",
                            "Über die Stimme",
                            Key::new("about-key", "Über die Stimme")
                                .icon(IconName::Info)
                                .on_click(move |_, window, cx| open_popover(window, cx)),
                            v_flex()
                                .gap(px(8.))
                                .w(px(260.))
                                .child(div().font_weight(FontWeight::SEMIBOLD).child("Aurora"))
                                .child(div().text_sm().child("Warm, ruhig, Deutsch. 64 Sekunden Aufnahme."))
                                .child(Toggle::new("popover-switch", "Als Standard").on(true)),
                        )
                        .open(board.popover)
                        .on_close(close_popover),
                    )
                    .child(
                        Key::new("dialog-key", "Stimme löschen")
                            .grave()
                            .on_click(move |_, window, cx| open_dialog(window, cx)),
                    )
                    .child(Key::new("toast-key", "Speichern").on_click(toast("Stimme gespeichert.", false)))
                    .child(Key::new("toast-grave", "Fehler zeigen").quiet().on_click(toast(
                        "Die Stimme konnte nicht geladen werden.",
                        true,
                    ))),
            )
            .child(
                ContextMenu::new(
                    "context",
                    Card::new()
                        .title("Aurora")
                        .child(div().text_sm().child("Rechtsklick oder ⌃-Klick hier öffnet ein Menü.")),
                    [
                        MenuItem::new("Abspielen").icon(IconName::Mic),
                        MenuItem::new("Umbenennen"),
                        MenuItem::new("Kopieren").icon(IconName::Copy),
                        MenuItem::new("Teilen").disabled(true),
                        MenuItem::new("Löschen").grave(),
                    ],
                )
                .on_take(|item, _, cx| {
                    let says = format!("Menüpunkt {} gewählt.", item + 1);
                    show_toast(Toast::new(says, "Schließen"), cx);
                }),
            )
            .child(
                Card::new()
                    .child(Disclosure::new(
                        "more",
                        "Mehr Einstellungen",
                        v_flex()
                            .child(
                                SettingRow::new("Pausen glätten")
                                    .detail("Lange Pausen beim Sprechen werden kürzer.")
                                    .control(Toggle::new("more-a", "Pausen glätten").on(true)),
                            )
                            .child(Divider::new())
                            .child(
                                SettingRow::new("Atmen hörbar")
                                    .detail("Sie atmet zwischen den Sätzen, leise.")
                                    .control(Toggle::new("more-b", "Atmen hörbar")),
                            ),
                    )
                    .open(board.more)
                    .on_toggle(more)),
            )
            .child(
                Accordion::new("faq")
                    .section("Wie lange dauert eine Aufnahme?", div().text_sm().child("Etwa eine Minute."))
                    .section("Wo liegt meine Stimme?", div().text_sm().child("Nur auf diesem Mac."))
                    .section("Kann ich sie löschen?", div().text_sm().child("Jederzeit, unter Stimmen."))
                    .open(board.section)
                    .on_open(section),
            )
            .child(
                Dialog::new("delete-dialog", "Stimme löschen?")
                    .body("Aurora und ihre Aufnahme sind dann fort. Das lässt sich nicht rückgängig machen.")
                    .key(Key::new("dialog-cancel", "Abbrechen").on_click(move |_, window, cx| cancel(window, cx)))
                    .key(
                        Key::new("dialog-delete", "Löschen")
                            .primary()
                            .grave()
                            .on_click(move |_, window, cx| delete(window, cx)),
                    )
                    .open(board.dialog)
                    .on_close(close_dialog),
            )
            .into_any_element()
    }

    /// The table of voices on the page "Anzeige", sorted as the board says.
    fn voices(&self, cx: &mut Context<Self>) -> AnyElement {
        const VOICES: [(&str, &str, u32, u32); 5] = [
            ("Aurora", "Deutsch", 64, 212),
            ("Ben Kessler", "Deutsch", 41, 87),
            ("Clara Ostrow", "Englisch", 92, 15),
            ("Dario Neri", "Italienisch", 30, 140),
            ("Edda Lund", "Schwedisch", 55, 3),
        ];
        // The columns in the order the table shows them.
        const NAME: usize = 0;
        const LANGUAGE: usize = 1;
        const LENGTH: usize = 2;
        let (column, order) = self.board.sort;
        let mut voices = VOICES.to_vec();
        voices.sort_by(|a, b| {
            let by = match column {
                NAME => a.0.cmp(b.0),
                LANGUAGE => a.1.cmp(b.1).then(a.0.cmp(b.0)),
                LENGTH => a.2.cmp(&b.2),
                _ => a.3.cmp(&b.3),
            };
            if order == Order::Rising {
                by
            } else {
                by.reverse()
            }
        });
        let (sort, pick) = (cx.entity().downgrade(), cx.entity().downgrade());
        let names: Vec<&'static str> = voices.iter().map(|voice| voice.0).collect();
        let mut table = Table::new(
            "voices",
            "Stimmen",
            [
                Column::new("Name").shares(2.).sortable(),
                Column::new("Sprache").sortable(),
                Column::new("Länge").fixed(96.).end().sortable(),
                Column::new("Genutzt").fixed(96.).end().sortable(),
            ],
        )
        .sorted(column, order)
        .order_names("aufsteigend", "absteigend")
        .chosen(
            self.board
                .picked
                .and_then(|picked| voices.iter().position(|voice| voice.0 == picked)),
        )
        .on_sort(move |column, order, _, cx| {
            sort.update(cx, |gallery, cx| {
                gallery.board.sort = (column, order);
                cx.notify();
            })
            .ok();
        })
        .on_pick(move |row, _, cx| {
            pick.update(cx, |gallery, cx| {
                gallery.board.picked = names.get(row).copied();
                cx.notify();
            })
            .ok();
        });
        for (name, language, seconds, uses) in voices {
            table = table.row([
                h_flex()
                    .gap(px(10.))
                    .child(Avatar::new(name).side(24.))
                    .child(name)
                    .into_any_element(),
                div().child(language).into_any_element(),
                div().child(format!("{seconds} s")).into_any_element(),
                div().child(format!("{uses}×")).into_any_element(),
            ]);
        }
        table.into_any_element()
    }

    /// Tells the gallery what a command, a menu or a tool did.
    fn did(&self, cx: &mut Context<Self>) -> Did {
        let this = cx.entity().downgrade();
        Rc::new(move |done: String, cx: &mut App| {
            this.update(cx, |gallery, cx| {
                gallery.done = done.into();
                cx.notify();
            })
            .ok();
        })
    }

    /// The page "Befehle": a command palette, a menu bar, dropdown and split keys, a toggle group, a toolbar and a
    /// hover card (card #211).
    fn commands(&self, cx: &mut Context<Self>) -> AnyElement {
        let did = self.did(cx);
        let (marks, opens, closes) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        let menus = ["Datei", "Bearbeiten", "Ansicht"];
        let names = [
            "Neue Stimme",
            "Stimme duplizieren",
            "Stimme löschen",
            "Als WAV exportieren",
            "Als MP3 exportieren",
            "Projekt schließen",
            "Helles Erscheinungsbild",
        ];
        let commands = [
            Command::new(names[0])
                .group("Stimmen")
                .keys("cmd-n")
                .icon(IconName::Plus),
            Command::new(names[1]).group("Stimmen"),
            Command::new(names[2])
                .group("Stimmen")
                .keys("cmd-backspace"),
            Command::new(names[3]).group("Datei").keys("cmd-e"),
            Command::new(names[4]).group("Datei"),
            Command::new(names[5]).group("Datei").disabled(true),
            Command::new(names[6]).group("Ansicht"),
        ];
        let (on_menu, on_split, on_more, on_drop, on_run) = (
            did.clone(),
            did.clone(),
            did.clone(),
            did.clone(),
            did.clone(),
        );
        let toolbar = Toolbar::new("tools", "Werkzeuge")
            .child(
                ToggleGroup::new(
                    "marks",
                    "Auszeichnung",
                    [
                        ToggleItem::icon(IconName::Bold, "Fett"),
                        ToggleItem::icon(IconName::Italic, "Kursiv"),
                        ToggleItem::icon(IconName::Underline, "Unterstrichen"),
                    ],
                )
                .on(self.marks.clone())
                .on_toggle(move |index, on, _, cx| {
                    marks
                        .update(cx, |gallery, cx| {
                            gallery.marks[index] = on;
                            cx.notify();
                        })
                        .ok();
                }),
            )
            .rule()
            .child(
                DropdownKey::new(
                    "insert",
                    "Einfügen",
                    [
                        MenuItem::new("Bild").icon(IconName::Image),
                        MenuItem::new("Tabelle"),
                        MenuItem::new("Trennlinie"),
                    ],
                )
                .quiet()
                .on_take(move |index, _, cx| on_drop(format!("Einfügen, Eintrag {index}"), cx)),
            )
            .rule()
            .child(Key::icon_only("undo", IconName::Undo2, "Rückgängig").quiet())
            .child(Key::icon_only("redo", IconName::Redo2, "Wiederholen").quiet());
        let bar = MenuBar::new("menus", "Menüs")
            .menu(
                menus[0],
                [
                    MenuItem::new("Neu"),
                    MenuItem::new("Öffnen …"),
                    MenuItem::new("Schließen").disabled(true),
                ],
            )
            .menu(
                menus[1],
                [
                    MenuItem::new("Ausschneiden"),
                    MenuItem::new("Kopieren"),
                    MenuItem::new("Löschen").grave(),
                ],
            )
            .menu(
                menus[2],
                [MenuItem::new("Rail links"), MenuItem::new("Rail oben")],
            )
            .on_take(move |menu, item, _, cx| {
                on_menu(format!("{}, Eintrag {item}", menus[menu]), cx)
            });
        let split = SplitKey::new(
            "export",
            "Exportieren",
            "Weitere Formate",
            [MenuItem::new("Als MP3"), MenuItem::new("Als FLAC")],
        )
        .primary()
        .on_click(move |_, cx| on_split("Exportieren".into(), cx))
        .on_take(move |index, _, cx| on_more(format!("Exportieren, Format {index}"), cx));
        let person = HoverCard::new(
            "ada",
            "Über Ada Lovelace",
            Link::new("ada-link", "Ada Lovelace"),
            v_flex()
                .gap(px(8.))
                .child(
                    h_flex()
                        .gap(px(10.))
                        .child(Avatar::new("Ada Lovelace"))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Ada Lovelace"),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .child("Schrieb 1843 das erste Programm für eine Maschine."),
                ),
        );
        let palette = CommandPalette::new(
            "palette",
            &self.fields.command,
            "Befehle",
            commands,
            "Kein Befehl passt.",
        )
        .open(self.palette)
        .on_run(move |index, _, cx| on_run(names[index].to_string(), cx))
        .on_close(move |_, cx| {
            closes
                .update(cx, |gallery, cx| {
                    gallery.palette = false;
                    cx.notify();
                })
                .ok();
        });
        v_flex()
            .gap(px(16.))
            .child(Statement::new("Befehle.").lead("⌘K öffnet die Palette."))
            .child(
                Card::new().title("Werkzeuge").child(
                    v_flex()
                        .gap(px(14.))
                        .child(bar)
                        .child(toolbar)
                        .child(
                            h_flex()
                                .gap(px(10.))
                                .child(split)
                                .child(
                                    Key::new("open-palette", "Befehlspalette")
                                        .icon(IconName::Search)
                                        .on_click(move |_, _, cx| {
                                            opens
                                                .update(cx, |gallery, cx| {
                                                    gallery.palette = true;
                                                    cx.notify();
                                                })
                                                .ok();
                                        }),
                                )
                                .child(Kbd::new("cmd-k")),
                        )
                        .child(div().text_sm().child(format!("Zuletzt: {}", self.done))),
                ),
            )
            .child(
                Card::new().title("Mehr beim Zeigen").child(
                    h_flex()
                        .gap(px(6.))
                        .text_sm()
                        .child("Zeig auf")
                        .child(person)
                        .child("und warte kurz."),
                ),
            )
            .child(palette)
            .into_any_element()
    }

    /// The page "Zeit": a calendar, a date field for a day and one for a span, a time field (card #205).
    fn times(&self, cx: &mut Context<Self>) -> AnyElement {
        let names = CalendarNames::new(
            [
                "Januar",
                "Februar",
                "März",
                "April",
                "Mai",
                "Juni",
                "Juli",
                "August",
                "September",
                "Oktober",
                "November",
                "Dezember",
            ],
            ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
            "Voriger Monat",
            "Nächster Monat",
        );
        let today = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap_or_default();
        let german = |day: NaiveDate| SharedString::from(day.format("%d.%m.%Y").to_string());
        let calendar_spanned = cx.entity().downgrade();
        let (picked, field_picked, spanned) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        let set_day = move |gallery: &gpui_kit::WeakEntity<Self>, day: NaiveDate, cx: &mut App| {
            gallery
                .update(cx, |gallery, cx| {
                    gallery.day = Some(day);
                    cx.notify();
                })
                .ok();
        };
        let form = Form::new("times-form").labels_beside(None).fields([
            FormField::new(
                "Abreise",
                DateField::new("departure", "Abreise", &names)
                    .chosen(self.day)
                    .today(today)
                    .format(german)
                    .placeholder("Datum wählen")
                    .on_pick(move |day, _, cx| set_day(&field_picked, day, cx)),
            ),
            FormField::new(
                "Reise",
                DateField::new("trip", "Reise", &names)
                    .span(self.span.0, self.span.1)
                    .today(today)
                    .format(german)
                    .width(260.)
                    .placeholder("Zeitraum wählen")
                    .on_span(move |start, end, _, cx| {
                        spanned
                            .update(cx, |gallery, cx| {
                                gallery.span = (Some(start), end);
                                cx.notify();
                            })
                            .ok();
                    }),
            ),
            FormField::new(
                "Beginn",
                TimeField::new("start", &self.fields.time, "Beginn"),
            )
            .help("Ziffern tippen oder ↑ ↓; ← → wechseln zwischen Stunden und Minuten."),
        ]);
        v_flex()
            .gap(px(16.))
            .child(Statement::new("Zeit.").lead("Tage, Zeiträume und Uhrzeiten."))
            .child(
                Card::new().title("Kalender").child(
                    h_flex()
                        .flex_wrap()
                        .items_start()
                        .gap(px(32.))
                        .child(
                            Calendar::new("calendar", &names)
                                .chosen(self.day)
                                .today(today)
                                .unavailable(|day| day.weekday() == Weekday::Sun)
                                .on_pick(move |day, _, cx| set_day(&picked, day, cx)),
                        )
                        .child(
                            Calendar::new("calendar-span", &names)
                                .span(self.span.0, self.span.1)
                                .today(today)
                                .on_span(move |start, end, _, cx| {
                                    calendar_spanned
                                        .update(cx, |gallery, cx| {
                                            gallery.span = (Some(start), end);
                                            cx.notify();
                                        })
                                        .ok();
                                }),
                        ),
                ),
            )
            .child(Card::new().title("Felder").child(form))
            .into_any_element()
    }

    /// Sets a field of the gallery and draws it again.
    fn setter<T: 'static>(
        cx: &mut Context<Self>,
        set: impl Fn(&mut Self, T) + 'static,
    ) -> impl Fn(T, &mut App) + 'static {
        let this = cx.entity().downgrade();
        move |value: T, cx: &mut App| {
            this.update(cx, |gallery, cx| {
                set(gallery, value);
                cx.notify();
            })
            .ok();
        }
    }

    /// The page "Wege": a breadcrumb, pages, a stepper, a tree and a long list (card #207).
    fn ways(&self, cx: &mut Context<Self>) -> AnyElement {
        let page = Self::setter(cx, |gallery, page: usize| gallery.list_page = page);
        let step = Self::setter(cx, |gallery, step: usize| gallery.step = step);
        let folder = Self::setter(cx, |gallery, path: Vec<usize>| gallery.folder = Some(path));
        let row = Self::setter(cx, |gallery, row: usize| gallery.voice_row = Some(row));
        // The breadcrumb's steps lead to pages of the gallery: Platten, and the page itself.
        let crumb = Self::setter(cx, |gallery, step: usize| {
            gallery.page = if step == 0 { 0 } else { 11 }
        });
        let tree = Tree::new(
            "folders",
            "Ordner",
            [
                TreeItem::new("Projekte").icon(IconName::Folder).children([
                    TreeItem::new("Hauch").icon(IconName::Folder).children([
                        TreeItem::new("Stimmen.json").icon(IconName::File),
                        TreeItem::new("Sätze.txt").icon(IconName::File),
                    ]),
                    TreeItem::new("Lirvel").icon(IconName::Folder),
                ]),
                TreeItem::new("Notizen").icon(IconName::Folder),
                TreeItem::new("Liesmich.md").icon(IconName::File),
            ],
        )
        .chosen(self.folder.clone())
        .on_pick(move |path, _, cx| folder(path.to_vec(), cx));
        let list = LongList::new("voices-long", "Stimmen", 10_000, |index, _, _| {
            h_flex()
                .w_full()
                .justify_between()
                .child(format!("Stimme {}", index + 1))
                .child(div().text_xs().child(format!("{} s", (index * 7) % 60)))
                .into_any_element()
        })
        .height(240.)
        .chosen(self.voice_row)
        .on_pick(move |index, _, cx| row(index, cx));
        v_flex()
            .gap(px(16.))
            .child(
                Breadcrumb::new(
                    "crumbs",
                    "Pfad",
                    ["Platten", "Projekte", "Hauch", "Stimmen"],
                )
                .on_pick(move |index, _, cx| crumb(index, cx)),
            )
            .child(Statement::new("Wege.").lead("Wo man ist, und wie es weitergeht."))
            .child(
                Card::new().title("Schritte und Seiten").child(
                    v_flex()
                        .gap(px(18.))
                        .child(
                            Stepper::new(
                                "steps",
                                "Schritte",
                                ["Stimme", "Sätze", "Aufnahme", "Fertig"],
                            )
                            .at(self.step)
                            .on_pick(move |index, _, cx| step(index, cx)),
                        )
                        .child(
                            Pagination::new("pages", "Seiten", 20, "Vorige Seite", "Nächste Seite")
                                .page_name(|page| format!("Seite {page}").into())
                                .shown(self.list_page)
                                .on_pick(move |index, _, cx| page(index, cx)),
                        ),
                ),
            )
            .child(
                h_flex()
                    .items_start()
                    .gap(px(16.))
                    .child(div().flex_1().child(Card::new().title("Baum").child(tree)))
                    .child(
                        div()
                            .flex_1()
                            .child(Card::new().title("10 000 Zeilen").child(list)),
                    ),
            )
            .into_any_element()
    }

    /// The page "Raum": a scroll area with Schimmer's scrollbar, a dock, a frame of a fixed shape (card #213).
    fn room(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let pick = Self::setter(cx, |gallery, (area, tab): (usize, usize)| {
            gallery.dock[area].1 = tab
        });
        let shift = Self::setter(cx, |gallery, (from, tab, to): (usize, usize, usize)| {
            let title = gallery.dock[from].0.remove(tab);
            let (tabs, chosen) = &mut gallery.dock[from];
            // The tab shown stays shown where one before it left.
            if tab < *chosen {
                *chosen -= 1;
            }
            *chosen = (*chosen).min(tabs.len().saturating_sub(1));
            gallery.dock[to].0.push(title);
            gallery.dock[to].1 = gallery.dock[to].0.len() - 1;
        });
        let mut dock = Dock::new("dock", "Arbeitsbereich", "Breite")
            .on_pick(move |area, tab, _, cx| pick((area, tab), cx))
            .on_move(move |from, tab, to, _, cx| shift((from, tab, to), cx));
        let sides = ["Links", "Mitte", "Rechts"];
        for (place, (tabs, chosen)) in self.dock.iter().enumerate() {
            dock = dock.area(
                DockArea::new(
                    sides[place % sides.len()],
                    tabs.iter().map(|title| {
                        DockTab::new(
                            *title,
                            *title,
                            div()
                                .text_sm()
                                .text_color(palette.quiet)
                                .child(format!("Was „{title}“ zeigt.")),
                        )
                    }),
                )
                .chosen(*chosen),
            );
        }
        let lines = v_flex().gap(px(6.)).children((1..=40).map(|line| {
            div()
                .text_sm()
                .child(format!("Zeile {line} einer langen Liste"))
        }));
        v_flex()
            .gap(px(16.))
            .child(Statement::new("Raum.").lead("Bereiche, die man schiebt, rollt und zieht."))
            .child(
                Card::new()
                    .title("Dock")
                    .child(div().h(px(240.)).child(dock)),
            )
            .child(
                h_flex()
                    .items_start()
                    .gap(px(16.))
                    .child(
                        div().flex_1().child(
                            Card::new()
                                .title("Eigene Rollbalken")
                                .child(ScrollArea::new("lines", "Zeilen", lines).height(200.)),
                        ),
                    )
                    .child(
                        div().flex_1().child(
                            Card::new().title("16 : 9").child(AspectRatio::new(
                                16. / 9.,
                                div()
                                    .size_full()
                                    .rounded(px(12.))
                                    .bg(palette.well)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(palette.quiet)
                                    .child("Seitenverhältnis bleibt"),
                            )),
                        ),
                    ),
            )
            .into_any_element()
    }

    /// The page "Farbe": a colour picker, and a colour field that opens one (card #206).
    fn colours(&self, cx: &mut Context<Self>) -> AnyElement {
        let names = ColorNames::new(
            "Sättigung und Helligkeit",
            "Farbton",
            "Deckkraft",
            "Hex",
            "Vorgaben",
        );
        let swatches = [
            hsla(0.05, 0.8, 0.54, 1.),
            hsla(0.13, 0.9, 0.55, 1.),
            hsla(0.36, 0.55, 0.45, 1.),
            hsla(0.56, 0.62, 0.5, 1.),
            hsla(0.72, 0.5, 0.55, 1.),
            hsla(0., 0., 0.2, 1.),
        ];
        let set = Self::setter(cx, |gallery, colour: Hsla| gallery.colour = colour);
        let set_accent = Self::setter(cx, |gallery, colour: Hsla| gallery.accent = colour);
        v_flex()
            .gap(px(16.))
            .child(Statement::new("Farbe.").lead("Fläche, Farbton, Deckkraft und Hex."))
            .child(
                h_flex()
                    .items_start()
                    .gap(px(16.))
                    .child(
                        Card::new().title("Farbwähler").child(
                            ColorPicker::new("picker", &names, self.colour)
                                .alpha(true)
                                .swatches(swatches)
                                .on_change(move |colour, _, cx| set(colour, cx)),
                        ),
                    )
                    .child(
                        div().flex_1().child(
                            Card::new().title("Farbfeld").child(
                                Form::new("colour-form").labels_beside(None).fields([
                                    FormField::new(
                                        "Akzent",
                                        ColorField::new("accent", "Akzent", &names, self.accent)
                                            .swatches(swatches)
                                            .on_change(move |colour, _, cx| set_accent(colour, cx)),
                                    ),
                                ]),
                            ),
                        ),
                    ),
            )
            .into_any_element()
    }

    /// The page "Inhalt": Markdown, code, gauges and a carousel (card #212).
    fn contents(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let slide = Self::setter(cx, |gallery, slide: usize| gallery.slide = slide);
        let text = "## Schimmer\n\nDie Teile der Familie, **von Schimmer selbst** gezeichnet — mit *Betonung*, \
            `Code` und [einem Link](https://example.org).\n\n\
            - Platten, die schweben\n- Teile, die ganz sind\n  1. Fokus\n  2. Enter und Leertaste\n\n\
            > Orange nur, wo etwas lebt.\n\n\
            | Teil | Gruppe |\n|---|---|\n| Kalender | Zeit |\n| Baum | Wege |\n\n\
            ```rust\nfn main() {\n    // Ein Gruß\n    println!(\"Hallo, {}!\", 42);\n}\n```\n";
        let slides = ["Erste", "Zweite", "Dritte"].map(|name| {
            div()
                .size_full()
                .bg(palette.well)
                .flex()
                .items_center()
                .justify_center()
                .text_xl()
                .text_color(palette.quiet)
                .child(format!("{name} Folie"))
                .into_any_element()
        });
        v_flex()
            .gap(px(16.))
            .child(Statement::new("Inhalt.").lead("Text, Code und was mehr zeigt."))
            .child(Card::new().title("Markdown").child(Markdown::new("readme", text).copy("Kopieren", "Kopiert")))
            .child(
                Card::new().title("Code").child(
                    CodeView::new(
                        "toml",
                        "[dependencies]\n# Die Teile\nschimmer = { path = \"../Schimmer\" }\nversion = 3",
                    )
                    .language("toml")
                    .copy("Kopieren", "Kopiert"),
                ),
            )
            .child(
                h_flex()
                    .items_start()
                    .gap(px(16.))
                    .child(
                        Card::new().title("Messanzeige").child(
                            h_flex()
                                .gap(px(16.))
                                .child(Gauge::new("memory", "Speicher", 0.72, "72 %"))
                                .child(Gauge::new("load", "Last", 0.18, "18 %")),
                        ),
                    )
                    .child(
                        div().flex_1().child(
                            Card::new().title("Karussell").child(
                                Carousel::new("slides", "Folien", slides, "Vorige Folie", "Nächste Folie")
                                    .shown(self.slide)
                                    .height(180.)
                                    .slide_name(|slide| format!("Folie {slide}").into())
                                    .on_pick(move |index, _, cx| slide(index, cx)),
                            ),
                        ),
                    ),
            )
            .into_any_element()
    }

    /// The page "Diagramme": lines and areas, bars, a pie and sparklines (card #202).
    fn charts(&self) -> AnyElement {
        let days = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
        let whole = |value: f32| SharedString::from(format!("{value:.0}"));
        v_flex()
            .gap(px(16.))
            .child(Statement::new("Diagramme.").lead("Werte, die man auf einen Blick liest."))
            .child(
                Card::new().title("Linien").child(
                    LineChart::new(
                        "mentions",
                        "Erwähnungen je Tag",
                        days,
                        [
                            Series::new("Erwähnungen", [120., 180., 150., 240., 310., 280., 350.]),
                            Series::new("Quellen", [40., 60., 90., 80., 120., 150., 140.]),
                        ],
                    )
                    .area()
                    .format(whole),
                ),
            )
            .child(
                h_flex()
                    .items_start()
                    .gap(px(16.))
                    .child(
                        div().flex_1().child(
                            Card::new().title("Balken").child(
                                BarChart::new(
                                    "takes",
                                    "Aufnahmen je Monat",
                                    ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun"],
                                    [12., 18., 9., 22., 27., 16.],
                                )
                                .height(160.)
                                .format(whole),
                            ),
                        ),
                    )
                    .child(
                        Card::new().title("Anteile").child(
                            PieChart::new(
                                "storage",
                                "Speicher nach Art",
                                [
                                    ("Stimmen", 42.),
                                    ("Sätze", 23.),
                                    ("Bilder", 18.),
                                    ("Rest", 7.),
                                ],
                            )
                            .format(|value| format!("{value:.0} GB").into()),
                        ),
                    ),
            )
            .child(
                Card::new().title("Sparklines").child(
                    h_flex()
                        .gap(px(24.))
                        .child(
                            h_flex()
                                .gap(px(10.))
                                .child(div().text_sm().child("Sichtbarkeit 48 %"))
                                .child(Sparkline::new([30., 34., 31., 40., 44., 42., 48.])),
                        )
                        .child(
                            h_flex()
                                .gap(px(10.))
                                .child(div().text_sm().child("Quellen 37"))
                                .child(
                                    Sparkline::new([20., 22., 28., 25., 31., 35., 37.]).series(1),
                                ),
                        ),
                ),
            )
            .into_any_element()
    }

    /// The page "Eingabe": suggestions, chips in a field, a password, a place for files, a shortcut (card #208).
    fn input(&self, cx: &mut Context<Self>) -> AnyElement {
        let fields = &self.fields;
        let (added, removed, set) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        let cities = [
            "Hamburg", "Berlin", "Bern", "Bamberg", "Augsburg", "Bremen", "Bonn",
        ];
        let form = Form::new("input-form").labels_beside(None).fields([
            FormField::new(
                "Stadt",
                Combobox::new("city", &fields.city, "Stadt", cities),
            )
            .help("Tippen schlägt vor; ↓ ↑ und Enter wählen."),
            FormField::new(
                "Schlagwörter",
                Tags::new(
                    "tags",
                    &fields.tag,
                    "Schlagwörter",
                    "Entfernen",
                    self.tags.clone(),
                )
                .on_add(move |word, _, cx| {
                    added
                        .update(cx, |gallery, cx| {
                            if !gallery.tags.contains(&word) {
                                gallery.tags.push(word);
                            }
                            cx.notify();
                        })
                        .ok();
                })
                .on_remove(move |index, _, cx| {
                    removed
                        .update(cx, |gallery, cx| {
                            gallery.tags.remove(index);
                            cx.notify();
                        })
                        .ok();
                }),
            )
            .help("Enter oder Komma macht ein Wort zum Chip."),
            FormField::new(
                "Passwort",
                PasswordField::new(
                    "password",
                    &fields.password,
                    "Passwort",
                    "Passwort zeigen",
                    "Passwort verbergen",
                ),
            ),
            FormField::new(
                "Kurzbefehl",
                ShortcutField::new(
                    "shortcut",
                    "Kurzbefehl",
                    self.shortcut.clone(),
                    "Kein Kurzbefehl",
                    "Tasten drücken …",
                )
                .on_change(move |keys, _, cx| {
                    set.update(cx, |gallery, cx| {
                        gallery.shortcut = keys;
                        cx.notify();
                    })
                    .ok();
                }),
            ),
        ]);
        v_flex()
            .gap(px(16.))
            .child(Statement::new("Eingabe.").lead("Mehr als ein Textfeld."))
            .child(Card::new().title("Felder").child(form))
            .child(
                Card::new().title("Dateien").child(
                    DropZone::new("drop", "Dateien hierher ziehen", "Dateien wählen")
                        .takes(DropTakes::Files)
                        .on_files(|_, _, _| {}),
                ),
            )
            .into_any_element()
    }

    /// The page "Formulare": a form with labels beside, help and a fault, facts, links and a code (card #210).
    fn forms(&self) -> AnyElement {
        let fields = &self.fields;
        let mail_fault = Some("Der Adresse fehlt die Endung, etwa „.de“.");
        let form = Form::new("form").labels_beside(None).fields([
            FormField::new("Name", TextField::new(&fields.form_name).name("Name")).required(true),
            FormField::new(
                "E-Mail",
                TextField::new(&fields.form_mail)
                    .name("E-Mail")
                    .invalid(true),
            )
            .required(true)
            .help("Nur für Antworten auf Ihre Nachricht.")
            .when_some(mail_fault, |field, fault| field.fault(fault)),
            FormField::new(
                "Nachricht",
                TextArea::new(&fields.form_note).name("Nachricht"),
            )
            .help("Höchstens 500 Zeichen."),
            FormField::new(
                "Code",
                OtpField::new("code", &fields.code, "Bestätigungscode"),
            )
            .help("Sechs Ziffern aus der Nachricht, die wir geschickt haben."),
        ]);
        let facts = Facts::new("facts")
            .fact("Größe", "2,4 MB")
            .fact("Erstellt", "3. Mai 2026")
            .fact("Zustand", Badge::new("Geprüft"))
            .fact(
                "Quelle",
                Link::new("source", "beispiel.de/datei").href("https://example.com"),
            );
        let links = h_flex()
            .gap(px(16.))
            .text_sm()
            .child(Link::new("link-page", "Zu den Einstellungen").on_click(|_, _, _| {}))
            .child(Link::new("link-off", "Nicht erreichbar").disabled(true));
        v_flex()
            .gap(px(16.))
            .child(Statement::new("Formulare.").lead("Beschriftung, Hilfe, Fehler."))
            .child(Card::new().title("Ein Formular").child(form))
            .child(Card::new().title("Fakten").child(facts))
            .child(Card::new().title("Links").child(links))
            .into_any_element()
    }

    /// The page "Werte": sliders and fields (step 3, values and words).
    fn values(&self, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let fields = &self.fields;
        let labelled = |label: &'static str, part: AnyElement| {
            v_flex()
                .gap(px(6.))
                .child(div().text_sm().text_color(palette.quiet).child(label))
                .child(part)
        };
        v_flex()
            .gap(px(16.))
            .child(Statement::new("Regler und Felder.").lead("Schritt 3, zweite Gruppe."))
            .child(
                v_flex()
                    .gap(px(14.))
                    .child(labelled(
                        "Lautstärke",
                        Slider::new("volume", &fields.volume, "Lautstärke").into_any_element(),
                    ))
                    .child(labelled(
                        "Tonhöhe",
                        Slider::new("pitch", &fields.pitch, "Tonhöhe")
                            .from_middle()
                            .into_any_element(),
                    ))
                    .child(labelled(
                        "Ruhezeit",
                        Slider::new("span", &fields.span, "Ruhezeit")
                            .ends("Von", "Bis")
                            .into_any_element(),
                    ))
                    .child(labelled(
                        "Gesperrt",
                        Slider::new("held", &fields.held, "Gesperrt")
                            .disabled(true)
                            .into_any_element(),
                    )),
            )
            .child(
                v_flex()
                    .gap(px(14.))
                    .child(SearchField::new(&fields.search, "Stimmen suchen"))
                    .child(labelled(
                        "Name",
                        TextField::new(&fields.name)
                            .icon(IconName::User)
                            .clearable()
                            .into_any_element(),
                    ))
                    .child(labelled(
                        "Beschreibung",
                        TextArea::new(&fields.note).into_any_element(),
                    ))
                    .child(labelled(
                        "Sätze",
                        NumberField::new(&fields.count, "Sätze")
                            .steps("Weniger", "Mehr")
                            .into_any_element(),
                    )),
            )
            .child(
                Card::new()
                    .title("Auf einer Kachel")
                    .child(Slider::new(
                        "card-volume",
                        &fields.card_volume,
                        "Lautstärke",
                    ))
                    .child(SearchField::new(&fields.card_search, "Stimmen suchen"))
                    .child(Choice::new("card-choice", ["Leise", "Normal", "Laut"]).chosen(1))
                    .child(Toggle::new("card-switch", "Mitschnitt").on(true)),
            )
            .into_any_element()
    }

    fn content(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let palette = Palette::of(cx);
        let card = |title: &'static str, body: AnyElement| {
            v_flex()
                .p(px(18.))
                .gap(px(10.))
                .rounded(px(18.))
                .bg(palette.card)
                .text_color(palette.card_ink)
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(title))
                .child(body)
        };
        let switch = Toggle::new(("switch", index), "Ein Schalter")
            .on(self.switch)
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                this.switch = *on;
                cx.notify();
            }));
        let this = cx.entity().downgrade();
        let choice = segmented(
            ["days-0", "days-1", "days-2", "days-3"][index % 4],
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
        let head = match index {
            0 => Statement::new("48 % sichtbar.")
                .lead("Platz 7 von 7.")
                .into_any_element(),
            1 => Statement::new("Inspektor").into_any_element(),
            2 => Statement::new("Verlauf").into_any_element(),
            _ => Statement::new("Quellen").into_any_element(),
        };
        let figure = |label: &'static str, value: &'static str, note: &'static str| {
            card(
                label,
                v_flex()
                    .child(
                        div()
                            .text_3xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(value),
                    )
                    .child(div().text_sm().text_color(palette.card_quiet).child(note))
                    .into_any_element(),
            )
        };
        // The first slab shows the grid: three figures side by side where it is wide, one under the other where not.
        let figures = (index == 0).then(|| {
            Grid::new("figures").cells([
                Cell::new(figure("Sichtbarkeit", "48 %", "+6 seit letzter Woche"))
                    .at(Size::Medium, 6)
                    .at(Size::Wide, 4),
                Cell::new(figure("Erwähnungen", "1.284", "in 30 Tagen"))
                    .at(Size::Medium, 6)
                    .at(Size::Wide, 4),
                Cell::new(figure("Quellen", "37", "davon 12 neu")).at(Size::Wide, 4),
            ])
        });
        v_flex()
            .gap(px(16.))
            .child(head)
            .children(figures)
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
                            .child(Key::new(("plain", index), "Knopf"))
                            .child(Key::new(("primary", index), "Los").primary()),
                    )
                    .into_any_element(),
            ))
            .children((0..6).map(|line| {
                div().text_sm().text_color(palette.quiet).child(format!(
                    "Zeile {} der Platte {}",
                    line + 1,
                    index + 1
                ))
            }))
            .into_any_element()
    }
}

impl Render for Gallery {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let page = |index: usize, icon: IconName, label: &'static str| {
            let this = this.clone();
            Page::new(
                icon,
                label,
                Rc::new(move |_, cx: &mut App| {
                    this.update(cx, |gallery, cx| {
                        gallery.page = index;
                        cx.notify();
                    })
                    .ok();
                }),
            )
        };
        let rail = Rail::new()
            .side(self.sight.side)
            .pages([
                page(0, IconName::LayoutDashboard, "Platten").tip("Die Platten und das Raster"),
                page(1, IconName::Frame, "Knöpfe").waiting("2", "2 warten"),
                page(2, IconName::Eye, "Anzeige"),
                page(3, IconName::ChartPie, "Werte"),
                page(4, IconName::Copy, "Ebenen"),
                page(5, IconName::Maximize, "Bilder"),
                page(6, IconName::Info, "Hinweise"),
                page(7, IconName::BookOpen, "Formulare"),
                page(8, IconName::Search, "Eingabe"),
                page(9, IconName::Command, "Befehle").tip_keys("Befehle und Werkzeuge", "cmd-k"),
                page(10, IconName::Calendar, "Zeit").tip("Kalender, Datum und Uhrzeit"),
                page(11, IconName::Map, "Wege"),
                page(12, IconName::PanelLeft, "Raum"),
                page(13, IconName::Palette, "Farbe"),
                page(14, IconName::BookOpen, "Inhalt"),
                page(15, IconName::ChartPie, "Diagramme").tip("Linien, Balken und Anteile"),
            ])
            .apart(page(16, IconName::Settings, "Einstellungen"))
            .chosen(self.page);
        let mut shell = Shell::new("gallery")
            .rail(rail)
            .seam_name("Breite der Platten")
            .track_focus(&self.focus);
        for index in 0..self.sight.slabs {
            let slab = Slab::new(
                SharedString::from(format!("slab-{index}")),
                if self.page == 1 && index == 0 {
                    self.board(cx)
                } else if self.page == 2 && index == 0 {
                    self.shows(cx)
                } else if self.page == 15 && index == 0 {
                    self.charts()
                } else if self.page == 14 && index == 0 {
                    self.contents(cx)
                } else if self.page == 13 && index == 0 {
                    self.colours(cx)
                } else if self.page == 12 && index == 0 {
                    self.room(cx)
                } else if self.page == 11 && index == 0 {
                    self.ways(cx)
                } else if self.page == 10 && index == 0 {
                    self.times(cx)
                } else if self.page == 9 && index == 0 {
                    self.commands(cx)
                } else if self.page == 8 && index == 0 {
                    self.input(cx)
                } else if self.page == 7 && index == 0 {
                    self.forms()
                } else if self.page == 6 && index == 0 {
                    hints()
                } else if self.page == 5 && index == 0 {
                    pictures()
                } else if self.page == 4 && index == 0 {
                    self.layers(cx)
                } else if self.page == 3 && index == 0 {
                    self.values(cx)
                } else {
                    self.content(index, cx)
                },
            );
            let slab = match index {
                0 => slab.min(420.).grow(3.),
                1 => slab
                    .min(320.)
                    .grow(1.)
                    .yields("Inspektor", IconName::PanelRight),
                // The third slab shows a deep ground: where a dark figure must stand out from a slab's grey.
                2 => slab
                    .min(300.)
                    .grow(1.)
                    .ground(Ground::Deep)
                    .yields("Mehr", IconName::PanelRightOpen),
                _ => slab
                    .min(300.)
                    .grow(1.)
                    .yields("Mehr", IconName::PanelRightOpen),
            };
            shell = shell.slab(slab);
        }
        let shell = shell.float(Float::new("switches", self.switches(cx)).anchor(Anchor::Bottom));
        let palette = cx.entity().downgrade();
        div()
            .relative()
            .size_full()
            // ⌘K opens the command palette from anywhere, as an app binds it.
            .on_key_down(move |event, _, cx| {
                let keys = &event.keystroke;
                if keys.key == "k" && keys.modifiers.secondary(cx) && !keys.modifiers.shift {
                    cx.stop_propagation();
                    palette
                        .update(cx, |gallery, cx| {
                            gallery.page = 9;
                            gallery.palette = true;
                            cx.notify();
                        })
                        .ok();
                }
            })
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
        slabs: value("--slabs")
            .and_then(|n| n.parse().ok())
            .unwrap_or(3usize)
            .clamp(1, 4),
        red: flag("--red"),
        own: flag("--own"),
    };
    let shot = value("--shot").map(PathBuf::from);
    // The command palette open from the start: for a picture of it.
    let palette_open = flag("--palette");
    let first_page = value("--page")
        .and_then(|page| page.parse().ok())
        .unwrap_or(0usize);
    let font = value("--font").map(PathBuf::from);
    let family = value("--family");
    let (width, height) = value("--window")
        .and_then(|size| {
            let (w, h) = size.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((1400f32, 860f32));
    application().with_assets(GalleryAssets).run(move |cx| {
        gpui_kit::init(cx);
        theme::install(cx);
        shell::bind_keys(cx);
        schimmer::undo::init(cx);
        cx.on_action(|_: &Quit, cx| cx.quit());
        let gallery_menus = vec![
            Menu::new("Galerie").entry(Entry::action("Galerie beenden", Quit).keys("secondary-q")),
            Menu::new("Bearbeiten")
                .entry(Entry::action("Rückgängig", schimmer::undo::Undo).os(OsAction::Undo))
                .entry(Entry::action("Wiederholen", schimmer::undo::Redo).os(OsAction::Redo)),
            Menu::new("Darstellung").entry(Entry::action("Leiste einklappen", shell::FoldRail)),
        ];
        if let Err(err) = menus::set(gallery_menus, cx) {
            eprintln!("the gallery's menus: {err}");
        }
        if font.is_some() && family.is_none() {
            eprintln!("--font needs --family: the name the typeface is known by");
        }
        if let Some(family) = &family {
            // A variable font gives GPUI only its default weight: a folder of fixed weights shows the font as it is.
            let files: Vec<PathBuf> = match &font {
                Some(file) => match std::fs::read_dir(file) {
                    Ok(entries) => entries
                        .filter_map(Result::ok)
                        .map(|entry| entry.path())
                        .filter(|path| {
                            path.extension()
                                .is_some_and(|ext| ext == "ttf" || ext == "otf")
                        })
                        .collect(),
                    Err(_) => vec![file.clone()],
                },
                None => Vec::new(),
            };
            let chosen = files
                .iter()
                .map(|file| {
                    std::fs::read(file)
                        .map(Into::into)
                        .map_err(|err| err.to_string())
                })
                .collect::<Result<Vec<_>, _>>()
                .and_then(|fonts| {
                    schimmer::font::choose(family.clone(), fonts, cx).map_err(|err| err.to_string())
                });
            if let Err(err) = chosen {
                eprintln!("the typeface {family} could not be loaded: {err}");
            }
        }
        dress(sight, None, cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(width), px(height)),
                cx,
            ))),
            titlebar: Some(shell::titlebar(sight.side)),
            window_background: shell::background(sight.glass()),
            ..Default::default()
        };
        let desk = shot.is_some();
        let opened = gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                Gallery {
                    sight,
                    page: first_page,
                    switch: true,
                    choice: 1,
                    board: Board::default(),
                    fields: Fields::new(window, cx),
                    tags: vec!["Jazz".into(), "Soul".into()],
                    marks: vec![true, false, false],
                    palette: palette_open,
                    done: "nichts".into(),
                    day: NaiveDate::from_ymd_opt(2026, 11, 24),
                    list_page: 4,
                    step: 2,
                    folder: Some(vec![0, 1]),
                    voice_row: Some(3),
                    slide: 0,
                    colour: hsla(0.56, 0.62, 0.5, 1.),
                    accent: hsla(0.05, 0.8, 0.54, 1.),
                    dock: vec![
                        (vec!["Stimmen", "Sätze"], 0),
                        (vec!["Inspektor"], 0),
                        (vec!["Verlauf", "Quellen"], 1),
                    ],
                    span: (
                        NaiveDate::from_ymd_opt(2026, 12, 3),
                        NaiveDate::from_ymd_opt(2026, 12, 9),
                    ),
                    shortcut: Some("cmd-shift-k".into()),
                    desk,
                    focus,
                }
            })
        });
        match opened {
            Ok((window, _)) => {
                let _ = window.update(cx, |_, window, cx| theme::clear_ground(window, cx));
                if let Some(path) = shot {
                    schimmer::look::shoot(window, path, cx);
                }
            }
            Err(err) => {
                eprintln!("the window did not open: {err}");
                cx.quit();
            }
        }
        cx.activate(true);
    });
}

/// A choice of a few `options` with `chosen` chosen, telling `pick` what a click, Enter or Space asks for.
fn segmented(
    id: impl Into<ElementId>,
    options: impl IntoIterator<Item = SharedString>,
    chosen: usize,
    pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Choice {
    Choice::new(id, options).chosen(chosen).on_pick(pick)
}
