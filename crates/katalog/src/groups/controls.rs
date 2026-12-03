//! Keys, choices and values.

use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::*;
use schimmer::parts::{
    Check, Choice, Key, Picker, Radio, Radios, Rating, Slider, Switch, Tabs, TabsLook,
};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Bedienen",
        icon: IconName::Frame,
        lead: "Tasten, Schalter, Auswahl und Regler.",
        source: include_str!("controls.rs"),
        entries: vec![
            Entry {
                title: "Taste",
                about: "Eine Pille zum Drücken. Die eine Hauptaktion einer Seite trägt den Akzent.",
                states: vec![
                    state!("Schlicht", key_plain),
                    state!("Hauptaktion", key_primary),
                    state!("Leise", key_quiet),
                    state!("Endgültig", key_grave),
                    state!("Nur Zeichen", key_icon),
                    state!("Gesperrt", key_disabled),
                ],
            },
            Entry {
                title: "Schalter",
                about: "An oder aus, sofort wirksam.",
                states: vec![
                    state!("Bedienbar", switch),
                    state!("Gesperrt", switch_disabled),
                ],
            },
            Entry {
                title: "Häkchen und Optionen",
                about: "Ein Häkchen für ja oder nein, eine Gruppe von Optionen für eine aus wenigen.",
                states: vec![state!("Häkchen", check), state!("Optionen", radios)],
            },
            Entry {
                title: "Wahl",
                about: "Zwei bis fünf Werte nebeneinander; die Markierung gleitet zum gewählten.",
                states: vec![
                    state!("Bedienbar", choice),
                    state!("Gesperrt", choice_disabled),
                ],
            },
            Entry {
                title: "Reiter",
                about: "Seiten eines Bereichs, als Linie oder als Pillen, auf Wunsch mit einer Zahl.",
                states: vec![state!("Linie", tabs_line), state!("Pillen", tabs_pills)],
            },
            Entry {
                title: "Regler",
                about: "Ein Wert auf einer Spur, mit der Maus oder den Pfeiltasten; mit zwei Griffen eine Spanne, \
                        jeder Griff ein Halt für die Tab-Taste.",
                states: vec![state!("Regler", slider), state!("Spanne", price)],
            },
            Entry {
                title: "Bewertung",
                about: "Sterne: ← → nehmen und geben einen, eine Ziffer setzt so viele, ein Klick auf die \
                        Bewertung, die schon steht, nimmt sie zurück. Nur zum Zeigen auch mit einem Teil eines \
                        Sterns.",
                states: vec![state!("Setzen", rating), state!("Anzeigen", rating_shown)],
            },
            Entry {
                title: "Auswahlliste",
                about: "Eine Wahl unter vielen, in einem Blatt unter der Pille.",
                states: vec![state!("Bedienbar", picker), state!("Leer", picker_empty)],
            },
        ],
    }
}

fn key_plain(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("key-plain", "Abbrechen")
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn key_primary(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("key-primary", "Speichern")
        .primary()
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn key_quiet(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("key-quiet", "Mehr")
        .quiet()
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn key_grave(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("key-grave", "Löschen")
        .grave()
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn key_icon(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::icon_only("key-icon", IconName::Settings, "Einstellungen")
        .on_click(|_, _, _| {})
        .into_any_element()
}

fn key_disabled(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Key::new("key-disabled", "Gesperrt")
        .disabled(true)
        .into_any_element()
}

fn switch(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, on| store.switch = on);
    Switch::new("switch", "Mitschnitt")
        .on(ctx.store.switch)
        .on_click(move |on, _, cx| set(*on, cx))
        .into_any_element()
}

fn switch_disabled(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Switch::new("switch-disabled", "Mitschnitt")
        .on(true)
        .disabled(true)
        .into_any_element()
}

fn check(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, on| store.check = on);
    Check::new("check", "Untertitel")
        .ticked(ctx.store.check)
        .on_click(move |on, _, cx| set(*on, cx))
        .into_any_element()
}

fn radios(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, chosen| store.radio = chosen);
    Radios::new(
        "loudness",
        "Lautstärke",
        [
            Radio::new("Leise"),
            Radio::new("Normal"),
            Radio::new("Laut"),
        ],
    )
    .chosen(ctx.store.radio)
    .on_pick(move |chosen, _, cx| set(chosen, cx))
    .into_any_element()
}

fn choice(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, chosen| store.choice = chosen);
    Choice::new("period", ["Tag", "Woche", "Monat"])
        .chosen(ctx.store.choice)
        .on_pick(move |chosen, _, cx| set(chosen, cx))
        .into_any_element()
}

fn choice_disabled(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Choice::new("period-disabled", ["Tag", "Woche", "Monat"])
        .chosen(1)
        .disabled(true)
        .into_any_element()
}

fn tabs_line(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, tab| store.tab = tab);
    Tabs::new("tabs-line", ["Übersicht", "Entwürfe", "Verlauf"])
        .count(1, "3")
        .chosen(ctx.store.tab)
        .on_pick(move |tab, _, cx| set(tab, cx))
        .into_any_element()
}

fn tabs_pills(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, tab| store.tab = tab);
    Tabs::new("tabs-pills", ["Alle", "Stimmen", "Aufnahmen"])
        .look(TabsLook::Pills)
        .chosen(ctx.store.tab)
        .on_pick(move |tab, _, cx| set(tab, cx))
        .into_any_element()
}

fn slider(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .w(px(260.))
        .child(Slider::new("volume", &ctx.store.volume, "Lautstärke"))
        .into_any_element()
}

fn price(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    h_flex()
        .w(px(260.))
        .child(Slider::new("price", &ctx.store.price, "Preis").ends("von", "bis"))
        .into_any_element()
}

fn rating(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, stars| store.stars = stars);
    Rating::new("rating", "Bewertung", f32::from(ctx.store.stars))
        .spoken(format!("{} von 5 Sternen", ctx.store.stars))
        .on_rate(move |stars, _, cx| set(stars, cx))
        .into_any_element()
}

fn rating_shown(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Rating::new("rating-shown", "Bewertung im Mittel", 4.3)
        .spoken("4,3 von 5 Sternen")
        .side(16.)
        .into_any_element()
}

fn picker(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, picked| store.picked = Some(picked));
    Picker::new("voice", "Stimme", ["Aurora", "Ben", "Clara", "David"])
        .chosen(ctx.store.picked)
        .on_pick(move |picked, _, cx| set(picked, cx))
        .into_any_element()
}

fn picker_empty(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Picker::new("voice-empty", "Stimme", ["Aurora", "Ben"])
        .placeholder("Stimme wählen")
        .on_pick(|_, _, _| {})
        .into_any_element()
}
