//! Keys, choices and values.

use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::*;
use schimmer::parts::{
    Check, Choice, FontPicker, Key, Picker, Radio, Radios, Rating, Slider, Switch, Tabs, TabsLook,
    grown,
};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Controls",
        icon: IconName::Frame,
        lead: "Keys, switches, choices and sliders.",
        source: include_str!("controls.rs"),
        entries: vec![
            Entry {
                title: "Key",
                about: "A pill to press. A page's one primary action wears the accent.",
                states: vec![
                    state!("Plain", key_plain),
                    state!("Primary", key_primary),
                    state!("Quiet", key_quiet),
                    state!("Destructive", key_grave),
                    state!("Icon only", key_icon),
                    state!("Disabled", key_disabled),
                ],
            },
            Entry {
                title: "Switch",
                about: "On or off, in effect at once.",
                states: vec![
                    state!("Enabled", switch),
                    state!("Disabled", switch_disabled),
                ],
            },
            Entry {
                title: "Checkbox and radios",
                about: "A checkbox for yes or no, a group of radios for one out of a few.",
                states: vec![state!("Checkbox", check), state!("Radios", radios)],
            },
            Entry {
                title: "Choice",
                about: "Two to five values side by side; the highlight glides to the chosen one.",
                states: vec![
                    state!("Enabled", choice),
                    state!("Disabled", choice_disabled),
                ],
            },
            Entry {
                title: "Tabs",
                about: "Pages of an area, as a line or as pills, with a number if wanted. Where they do not all fit, \
                        they scroll across and grow fainter towards the side where more follow.",
                states: vec![
                    state!("Line", tabs_line),
                    state!("Pills", tabs_pills),
                    state!("Many", tabs_many),
                ],
            },
            Entry {
                title: "Slider",
                about: "A value on a track, with the mouse or the arrow keys; with two handles a range, \
                        each handle a stop for the Tab key.",
                states: vec![state!("Slider", slider), state!("Range", price)],
            },
            Entry {
                title: "Rating",
                about: "Stars: ← → take and give one, a digit sets that many, a click on the rating \
                        already set takes it back. Shown only, also with part of a \
                        star.",
                states: vec![state!("Set", rating), state!("Display", rating_shown)],
            },
            Entry {
                title: "Select",
                about: "One choice among many, in a sheet below the pill.",
                states: vec![state!("Enabled", picker), state!("Empty", picker_empty)],
            },
            Entry {
                title: "Font picker",
                about: "Every typeface there is, each in its own letters, found by typing; for code only those \
                        whose letters are all as wide as each other.",
                states: vec![state!("Any", font), state!("For code", font_code)],
            },
        ],
    }
}

fn key_plain(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("key-plain", "Cancel")
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn key_primary(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("key-primary", "Save")
        .primary()
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn key_quiet(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("key-quiet", "More")
        .quiet()
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn key_grave(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("key-grave", "Delete")
        .grave()
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn key_icon(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::icon_only("key-icon", IconName::Settings, "Settings")
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn key_disabled(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("key-disabled", "Disabled")
        .disabled(true)
        .into_any_element()
}

fn switch(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, on| store.switch = on);
    Switch::new("switch", "Recording")
        .on(ctx.store.switch)
        .on_click(move |on, _, cx| set(*on, cx))
        .into_any_element()
}

fn switch_disabled(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Switch::new("switch-disabled", "Recording")
        .on(true)
        .disabled(true)
        .into_any_element()
}

fn check(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, on| store.check = on);
    Check::new("check", "Subtitles")
        .ticked(ctx.store.check)
        .on_click(move |on, _, cx| set(*on, cx))
        .into_any_element()
}

fn radios(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, chosen| store.radio = chosen);
    Radios::new(
        "loudness",
        "Volume",
        [
            Radio::new("Quiet"),
            Radio::new("Normal"),
            Radio::new("Loud"),
        ],
    )
    .chosen(ctx.store.radio)
    .on_pick(move |chosen, _, cx| set(chosen, cx))
    .into_any_element()
}

fn choice(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, chosen| store.choice = chosen);
    Choice::new("period", ["Day", "Week", "Month"])
        .name("Period")
        .tooltip("The period shown")
        .tooltip_keys("⌘P")
        .chosen(ctx.store.choice)
        .on_pick(move |chosen, _, cx| set(chosen, cx))
        .into_any_element()
}

fn choice_disabled(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Choice::new("period-disabled", ["Day", "Week", "Month"])
        .name("Period")
        .chosen(1)
        .disabled(true)
        .into_any_element()
}

fn tabs_line(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, tab| store.tab = tab);
    Tabs::new("tabs-line", ["Overview", "Drafts", "History"])
        .name("Views")
        .count(1, "3")
        .chosen(ctx.store.tab)
        .on_pick(move |tab, _, cx| set(tab, cx))
        .into_any_element()
}

fn tabs_pills(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, tab| store.tab = tab);
    Tabs::new("tabs-pills", ["All", "Voices", "Takes"])
        .name("Filter")
        .look(TabsLook::Pills)
        .chosen(ctx.store.tab)
        .on_pick(move |tab, _, cx| set(tab, cx))
        .into_any_element()
}

fn tabs_many(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, tab| store.tab = tab);
    let names = [
        "Overview", "Drafts", "History", "Voices", "Takes", "Files", "People",
    ];
    div()
        .w(grown(320.))
        .child(
            Tabs::new("tabs-many", names)
                .name("Areas")
                .chosen(ctx.store.tab)
                .on_pick(move |tab, _, cx| set(tab, cx)),
        )
        .into_any_element()
}

fn slider(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .w(grown(260.))
        .child(Slider::new("volume", &ctx.store.volume, "Volume"))
        .into_any_element()
}

fn price(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .w(grown(260.))
        .child(Slider::new("price", &ctx.store.price, "Price").ends("from", "to"))
        .into_any_element()
}

fn rating(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, stars| store.stars = stars);
    Rating::new("rating", "Rating", f32::from(ctx.store.stars))
        .spoken(format!("{} of 5 stars", ctx.store.stars))
        .on_rate(move |stars, _, cx| set(stars, cx))
        .into_any_element()
}

fn rating_shown(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Rating::new("rating-shown", "Average rating", 4.3)
        .spoken("4.3 of 5 stars")
        .side(16.)
        .into_any_element()
}

fn picker(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, picked| store.picked = Some(picked));
    Picker::new("voice", "Voice", ["Aurora", "Ben", "Clara", "David"])
        .chosen(ctx.store.picked)
        .on_pick(move |picked, _, cx| set(picked, cx))
        .into_any_element()
}

fn picker_empty(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Picker::new("voice-empty", "Voice", ["Aurora", "Ben"])
        .placeholder("Choose a voice")
        .on_pick(|_, _, _| {})
        .into_any_element()
}

fn font(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, family| store.font = family);
    FontPicker::new("font", "Typeface")
        .own("As the interface")
        .chosen(ctx.store.font.clone())
        .on_pick(move |family, _, cx| set(family, cx))
        .into_any_element()
}

fn font_code(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, family| store.font_code = family);
    FontPicker::new("font-code", "Typeface for code")
        .monospaced()
        .chosen(ctx.store.font_code.clone())
        .on_pick(move |family, _, cx| set(family, cx))
        .into_any_element()
}
