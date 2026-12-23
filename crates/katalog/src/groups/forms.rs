//! Fields and forms: words to write, a form round them, and more input — suggestions, chips, a password, a code,
//! files, a shortcut.

use gpui_kit::assets::IconName;
use gpui_kit::*;
use schimmer::parts::{
    Combobox, DropTakes, DropZone, DropdownKey, Form, FormField, Link, MenuItem, NumberField,
    OtpField, PasswordField, SearchField, SettingRow, ShortcutField, Switch, Tags, TextField,
    grown,
};

use super::{Ctx, Entry, Group};
use crate::state;

pub fn group() -> Group {
    Group {
        title: "Input",
        icon: IconName::Search,
        lead: "Fields, forms and whatever else is entered.",
        source: include_str!("forms.rs"),
        entries: vec![
            Entry {
                title: "Text field",
                about: "A hollow for words; an error shows on its edge.",
                states: vec![
                    state!("Enabled", text_field),
                    state!("With error", text_field_invalid),
                    state!("Search", search_field),
                    state!("Password", password),
                ],
            },
            Entry {
                title: "Number",
                about: "A number with its steps, − and + or ↓ and ↑. Its fraction stands after the mark the region \
                        uses: 1,5 in Germany, 1.5 in the United States.",
                states: vec![state!("As the region writes it", number)],
            },
            Entry {
                title: "Form",
                about: "Fields with a label, help and error; the label beside it where there is room.",
                states: vec![state!("Form", form)],
            },
            Entry {
                title: "Setting",
                about: "What it sets, a sentence on it, the control at the end; the rest of the explanation \
                        behind “i”.",
                states: vec![state!("Row", setting_row)],
            },
            Entry {
                title: "Link",
                about: "A way to an address or a page of the app.",
                states: vec![state!("Link", link)],
            },
            Entry {
                title: "Field with suggestions",
                about: "Typing narrows the suggestions; ↓ ↑ and Enter choose.",
                states: vec![state!("Suggestions", combobox)],
            },
            Entry {
                title: "Chips in a field",
                about: "Enter or comma makes a word a chip; ⌫ in the empty field takes the last.",
                states: vec![state!("Chips", tags)],
            },
            Entry {
                title: "One-time code",
                about: "A code in boxes, digit by digit.",
                states: vec![state!("Code", code)],
            },
            Entry {
                title: "File drop",
                about: "Drag files here or choose them in the system's dialog.",
                states: vec![state!("Drop", drop_zone)],
            },
            Entry {
                title: "Shortcut",
                about: "Waits for the next combination and takes it.",
                states: vec![state!("Shortcut", shortcut)],
            },
        ],
    }
}

fn text_field(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(260.))
        .child(TextField::new(&ctx.store.name).name("Voice name"))
        .into_any_element()
}

fn text_field_invalid(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(260.))
        .child(TextField::new(&ctx.store.mail).name("Email").invalid(true))
        .into_any_element()
}

fn search_field(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(260.))
        .child(SearchField::new(&ctx.store.search, "Search voices"))
        .into_any_element()
}

fn password(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(260.))
        .child(PasswordField::new(
            "password",
            &ctx.store.password,
            "Password",
            "Show password",
            "Hide password",
        ))
        .into_any_element()
}

fn number(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let weight = NumberField::new(&ctx.store.weight, "Weight");
    div()
        .w(grown(180.))
        // Half a kilogram a step, between nothing and twenty.
        .child(weight.regional(0.5, Some(0.), Some(20.)))
        .into_any_element()
}

fn form(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(480.))
        .child(
            Form::new("form").labels_beside(None).fields([
                FormField::new("Name", TextField::new(&ctx.store.form_name).name("Name"))
                    .required(true),
                FormField::new(
                    "Email",
                    TextField::new(&ctx.store.form_mail)
                        .name("Email")
                        .invalid(true),
                )
                .fault("The address is missing its ending, such as “.com”.")
                .help("We only write when a voice is ready."),
                FormField::new(
                    "Voice",
                    DropdownKey::new(
                        "voice",
                        "Calm",
                        [MenuItem::new("Calm"), MenuItem::new("Bright")],
                    )
                    .on_take(|_, _, _| {}),
                ),
            ]),
        )
        .into_any_element()
}

fn link(_: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    Link::new("link", "To the guide")
        .href("https://example.org")
        .into_any_element()
}

fn combobox(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    div()
        .w(grown(260.))
        .child(
            Combobox::new(
                "city",
                &ctx.store.city,
                "City",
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
        .w(grown(360.))
        .child(
            Tags::new(
                "tags",
                &ctx.store.tag,
                "Keywords",
                "Remove",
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
        .w(grown(360.))
        .child(
            DropZone::new("drop", "Drag files here", "Choose files")
                .takes(DropTakes::Files)
                .on_files(|_, _, _| {}),
        )
        .into_any_element()
}

fn shortcut(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, keys| store.shortcut = keys);
    ShortcutField::new(
        "shortcut",
        "Shortcut",
        ctx.store.shortcut.clone(),
        "No shortcut",
        "Press keys …",
    )
    .on_change(move |keys, _, cx| set(keys, cx))
    .into_any_element()
}

fn setting_row(ctx: &Ctx, _: &mut Window, _: &mut App) -> AnyElement {
    let set = ctx.set(|store, on| store.switch = on);
    div()
        .w(grown(560.))
        .child(
            SettingRow::new("Recording")
                .detail("Keeps what is said in the conversation.")
                .more(
                    "capture-more",
                    "More",
                    "The recording stays on this computer. After 30 days it is deleted, \
                     unless you keep it.",
                )
                .control(
                    Switch::new("capture", "Recording")
                        .on(ctx.store.switch)
                        .on_click(move |on, _, cx| set(*on, cx)),
                ),
        )
        .into_any_element()
}
