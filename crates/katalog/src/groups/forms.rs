//! Fields and forms: words to write, a form round them, and more input — suggestions, chips, a password, a code,
//! files, a shortcut.

use gpui_kit::assets::IconName;
use gpui_kit::*;
use schimmer::parts::{
    Combobox, DropTakes, DropZone, Form, FormField, Link, OtpField, PasswordField, SearchField,
    SettingRow, ShortcutField, Switch, Tags, TextField,
};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Eingabe",
        icon: IconName::Search,
        lead: "Felder, Formulare und was man sonst eingibt.",
        source: include_str!("forms.rs"),
        entries: vec![
            Entry {
                title: "Textfeld",
                about: "Eine Mulde für Worte; ein Fehler zeigt sich an ihrem Rand.",
                states: vec![
                    state!("Bedienbar", text_field),
                    state!("Mit Fehler", text_field_invalid),
                    state!("Suche", search_field),
                    state!("Passwort", password),
                ],
            },
            Entry {
                title: "Formular",
                about: "Felder mit Beschriftung, Hilfe und Fehler; die Beschriftung daneben, wo Platz ist.",
                states: vec![state!("Formular", form)],
            },
            Entry {
                title: "Einstellung",
                about: "Was sie einstellt, ein Satz dazu, das Steuerelement am Ende; der Rest der Erklärung \
                        hinter „i“.",
                states: vec![state!("Zeile", setting_row)],
            },
            Entry {
                title: "Link",
                about: "Ein Weg zu einer Adresse oder einer Seite der App.",
                states: vec![state!("Link", link)],
            },
            Entry {
                title: "Feld mit Vorschlägen",
                about: "Tippen grenzt die Vorschläge ein; ↓ ↑ und Enter wählen.",
                states: vec![state!("Vorschläge", combobox)],
            },
            Entry {
                title: "Chips im Feld",
                about: "Enter oder Komma macht ein Wort zum Chip; ⌫ im leeren Feld nimmt den letzten.",
                states: vec![state!("Chips", tags)],
            },
            Entry {
                title: "Einmal-Code",
                about: "Ein Code in Kästchen, Ziffer für Ziffer.",
                states: vec![state!("Code", code)],
            },
            Entry {
                title: "Ablage für Dateien",
                about: "Dateien hierher ziehen oder im Dialog des Systems wählen.",
                states: vec![state!("Ablage", drop_zone)],
            },
            Entry {
                title: "Tastenkürzel",
                about: "Wartet auf die nächste Kombination und nimmt sie.",
                states: vec![state!("Kürzel", shortcut)],
            },
        ],
    }
}

fn text_field(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(260.))
        .child(TextField::new(&ctx.store.name).name("Name der Stimme"))
        .into_any_element()
}

fn text_field_invalid(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(260.))
        .child(TextField::new(&ctx.store.mail).name("E-Mail").invalid(true))
        .into_any_element()
}

fn search_field(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(260.))
        .child(SearchField::new(&ctx.store.search, "Stimmen suchen"))
        .into_any_element()
}

fn password(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(260.))
        .child(PasswordField::new(
            "password",
            &ctx.store.password,
            "Passwort",
            "Passwort zeigen",
            "Passwort verbergen",
        ))
        .into_any_element()
}

fn form(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(480.))
        .child(
            Form::new("form").labels_beside(None).fields([
                FormField::new("Name", TextField::new(&ctx.store.form_name).name("Name"))
                    .required(true),
                FormField::new(
                    "E-Mail",
                    TextField::new(&ctx.store.form_mail)
                        .name("E-Mail")
                        .invalid(true),
                )
                .fault("Der Adresse fehlt die Endung, etwa „.de“.")
                .help("Wir schreiben nur, wenn eine Stimme fertig ist."),
            ]),
        )
        .into_any_element()
}

fn link(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Link::new("link", "Zur Anleitung")
        .href("https://example.org")
        .into_any_element()
}

fn combobox(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(260.))
        .child(
            Combobox::new(
                "city",
                &ctx.store.city,
                "Stadt",
                ["Hamburg", "Berlin", "Bern", "Bremen", "Bonn"],
            )
            .on_pick(|_, _, _| {}),
        )
        .into_any_element()
}

fn tags(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let (add, remove) = (
        ctx.set(|store, word: SharedString| {
            if !store.tags.contains(&word) {
                store.tags.push(word);
            }
        }),
        ctx.set(|store, index: usize| {
            if index < store.tags.len() {
                store.tags.remove(index);
            }
        }),
    );
    div()
        .w(px(360.))
        .child(
            Tags::new(
                "tags",
                &ctx.store.tag,
                "Schlagwörter",
                "Entfernen",
                ctx.store.tags.clone(),
            )
            .on_add(move |word, _, cx| add(word, cx))
            .on_remove(move |index, _, cx| remove(index, cx)),
        )
        .into_any_element()
}

fn code(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    OtpField::new("code", &ctx.store.code, "Code").into_any_element()
}

fn drop_zone(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(px(360.))
        .child(
            DropZone::new("drop", "Dateien hierher ziehen", "Dateien wählen")
                .takes(DropTakes::Files)
                .on_files(|_, _, _| {}),
        )
        .into_any_element()
}

fn shortcut(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, keys| store.shortcut = keys);
    ShortcutField::new(
        "shortcut",
        "Kurzbefehl",
        ctx.store.shortcut.clone(),
        "Kein Kurzbefehl",
        "Tasten drücken …",
    )
    .on_change(move |keys, _, cx| set(keys, cx))
    .into_any_element()
}

fn setting_row(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, on| store.switch = on);
    div()
        .w(px(560.))
        .child(
            SettingRow::new("Mitschnitt")
                .detail("Hält fest, was im Gespräch gesagt wird.")
                .more(
                    "capture-more",
                    "Mehr",
                    "Der Mitschnitt bleibt auf diesem Rechner. Nach 30 Tagen wird er gelöscht, \
                     es sei denn, du hebst ihn auf.",
                )
                .control(
                    Switch::new("capture", "Mitschnitt")
                        .on(ctx.store.switch)
                        .on_click(move |on, _, cx| set(*on, cx)),
                ),
        )
        .into_any_element()
}
