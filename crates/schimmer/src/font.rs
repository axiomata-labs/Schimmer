//! The library's typeface (`docs/plans/library.md` Q12): Inter, shipped with Schimmer in four fixed weights so it looks
//! the same on every system — fixed, because a variable font gives GPUI only its default weight. Its licence, the SIL
//! Open Font License 1.1, lies beside the files (`fonts/inter/OFL.txt`) and is also kept inside each file (its name
//! table). An app that ships Schimmer ships `OFL.txt` with it — in its bundle's resources — since the code's licence
//! (MIT or Apache-2.0) does not cover the font.
//!
//! Code — the editor, a diff, the code view, a terminal — is set in JetBrains Mono, shipped the same way in three
//! files (regular, bold, italic) under the same licence (`fonts/jetbrains-mono/OFL.txt`, which an app ships too). An
//! app with a monospaced face of its own, shipped or installed, says so with [`choose_mono`].
//!
//! A terminal (feature `terminal`) draws the symbols of a prompt or a file list from one more file, JetBrains Mono as
//! Nerd Fonts patches it, whichever face its text is set in. An app with that feature ships the texts beside it too
//! (`fonts/jetbrains-mono-nerd/*.txt`): `SYMBOLS.txt` names the symbols' authors, as their licences ask.
//!
//! The shell dresses an app in Inter ([`crate::shell::dress`]). An app with a typeface of its own says so once at the
//! start with [`choose`], after `gpui_kit::init` and before or after dressing: its choice is kept, dressing does not
//! undo it.
//!
//! Which typefaces an owner can choose from, [`families`] says; [`crate::parts::FontPicker`] lets them choose.

use std::borrow::Cow;
use std::sync::Arc;

use gpui_kit::component::Theme;
use gpui_kit::{App, Global, Pixels, SharedString, TextSystem, font, px};

/// The family the library's typeface is known by.
pub const INTER: &str = "Inter";

/// Inter's semibold on its own: what is written on a picture (`parts::ImageMarkup`).
pub(crate) const INTER_SEMIBOLD: &[u8] = include_bytes!("../fonts/inter/Inter-SemiBold.ttf");

/// Inter's weights: regular, medium, semibold, bold — what the parts use.
const INTER_FILES: [&[u8]; 4] = [
    include_bytes!("../fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../fonts/inter/Inter-Medium.ttf"),
    INTER_SEMIBOLD,
    include_bytes!("../fonts/inter/Inter-Bold.ttf"),
];

/// The family the library's monospaced typeface is known by.
pub const JETBRAINS_MONO: &str = "JetBrains Mono";

/// JetBrains Mono's styles: regular, bold, italic — what code uses.
const MONO_FILES: [&[u8]; 3] = [
    include_bytes!("../fonts/jetbrains-mono/JetBrainsMono-Regular.ttf"),
    include_bytes!("../fonts/jetbrains-mono/JetBrainsMono-Bold.ttf"),
    include_bytes!("../fonts/jetbrains-mono/JetBrainsMono-Italic.ttf"),
];

/// The family a terminal's symbols are drawn from: JetBrains Mono as Nerd Fonts patches it, each symbol a cell wide.
/// Not Nerd Fonts' file of symbols alone: GPUI loads no font without an "m".
#[cfg(feature = "terminal")]
pub(crate) const SYMBOLS: &str = "JetBrainsMono Nerd Font Mono";

/// The symbols' one file: they have neither weight nor slant.
#[cfg(feature = "terminal")]
const SYMBOLS_FILE: &[u8] =
    include_bytes!("../fonts/jetbrains-mono-nerd/JetBrainsMonoNerdFontMono-Regular.ttf");

/// The symbols are loaded.
#[cfg(feature = "terminal")]
struct SymbolsLoaded;

#[cfg(feature = "terminal")]
impl Global for SymbolsLoaded {}

/// The monospaced typeface code is set in: the library's, or one the app chose.
struct ChosenMono {
    family: SharedString,
}

impl Global for ChosenMono {}

/// The typeface an app runs in: the library's, or one the app chose.
struct Chosen {
    family: SharedString,
    /// Whether the app chose it ([`choose`]): then dressing in Inter leaves it.
    by_app: bool,
}

impl Global for Chosen {}

/// Puts the app in the library's typeface, unless the app chose its own. Loads Inter once.
pub fn install(cx: &mut App) {
    install_mono(cx);
    #[cfg(feature = "terminal")]
    install_symbols(cx);
    if cx.has_global::<Chosen>() {
        let family = cx.global::<Chosen>().family.clone();
        Theme::update(cx, |theme| theme.font_family = family);
        return;
    }
    let fonts = INTER_FILES
        .iter()
        .map(|file| Cow::Borrowed(*file))
        .collect();
    // The files are the library's own and checked by its tests: a failure here is a broken build, and the app goes
    // on in the system's typeface rather than fail.
    if cx.text_system().add_fonts(fonts).is_err() {
        return;
    }
    cx.set_global(Chosen {
        family: INTER.into(),
        by_app: false,
    });
    Theme::update(cx, |theme| theme.font_family = INTER.into());
}

/// Sets code in the library's monospaced typeface, unless the app chose its own. Loads JetBrains Mono once.
fn install_mono(cx: &mut App) {
    if let Some(chosen) = cx.try_global::<ChosenMono>() {
        let family = chosen.family.clone();
        Theme::update(cx, |theme| theme.mono_font_family = family);
        return;
    }
    let fonts = MONO_FILES.iter().map(|file| Cow::Borrowed(*file)).collect();
    // As with Inter: a failure is a broken build, and code goes on in the system's monospaced face.
    if cx.text_system().add_fonts(fonts).is_err() {
        return;
    }
    cx.set_global(ChosenMono {
        family: JETBRAINS_MONO.into(),
    });
    Theme::update(cx, |theme| theme.mono_font_family = JETBRAINS_MONO.into());
}

/// Loads the symbols a terminal draws beside its typeface, whichever that is. Once.
#[cfg(feature = "terminal")]
fn install_symbols(cx: &mut App) {
    if cx.has_global::<SymbolsLoaded>() {
        return;
    }
    // As with Inter: a failure is a broken build, and the symbols stay the boxes they were.
    if cx
        .text_system()
        .add_fonts(vec![Cow::Borrowed(SYMBOLS_FILE)])
        .is_ok()
    {
        cx.set_global(SymbolsLoaded);
    }
}

/// Sets code in `family` instead of JetBrains Mono: its `files` are loaded first; none where the family is one the
/// system has. Kept from then on, whenever the app is dressed again.
///
/// # Errors
///
/// When a file is no font the system can load.
pub fn choose_mono(
    family: impl Into<SharedString>,
    files: Vec<Cow<'static, [u8]>>,
    cx: &mut App,
) -> gpui_kit::Result<()> {
    if !files.is_empty() {
        cx.text_system().add_fonts(files)?;
    }
    let family = family.into();
    cx.set_global(ChosenMono {
        family: family.clone(),
    });
    Theme::update(cx, |theme| theme.mono_font_family = family);
    Ok(())
}

/// Runs the app in `family` instead of Inter: its `files` (a file per weight, TrueType or OpenType) are loaded first;
/// none where the family is one the system has. Kept from then on, whenever the app is dressed again.
pub fn choose(
    family: impl Into<SharedString>,
    files: Vec<Cow<'static, [u8]>>,
    cx: &mut App,
) -> gpui_kit::Result<()> {
    if !files.is_empty() {
        cx.text_system().add_fonts(files)?;
    }
    let family = family.into();
    cx.set_global(Chosen {
        family: family.clone(),
        by_app: true,
    });
    Theme::update(cx, |theme| theme.font_family = family);
    Ok(())
}

/// The family the app runs in, and whether the app chose it.
pub fn chosen(cx: &App) -> Option<(SharedString, bool)> {
    cx.try_global::<Chosen>()
        .map(|chosen| (chosen.family.clone(), chosen.by_app))
}

/// A typeface words can be set in ([`families`]).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Family {
    /// The name it is known by: what [`choose`], [`choose_mono`] and [`crate::parts::Reading::family`] take.
    pub name: SharedString,
    /// Whether its letters are all as wide as each other, as code wants them.
    pub monospaced: bool,
}

/// The typefaces there are, as far as they were looked for.
enum Families {
    Looking,
    Found(Arc<[Family]>),
}

impl Global for Families {}

/// Typefaces of signs that stand where letters do: a name set in one cannot be read, and nor could anything else.
const SIGNS: [&str; 5] = [
    "Webdings",
    "Wingdings",
    "Wingdings 2",
    "Wingdings 3",
    "Bodoni Ornaments",
];
/// What GPUI sets words in whose typeface it cannot load (`TextSystem::new`). Where none of these is there it panics
/// instead, so there no typeface is tried but the library's own.
const FALLBACKS: [&str; 8] = [
    "Helvetica",
    "Segoe UI",
    "Ubuntu",
    "Adwaita Sans",
    "Cantarell",
    "Noto Sans",
    "DejaVu Sans",
    "Arial",
];
/// Letters as wide as each other where a typeface is monospaced, and nowhere else: narrow, wide and a point.
const EVEN: [char; 3] = ['i', 'W', '.'];
/// The size they are measured at, px: any would do.
const MEASURED_AT: Pixels = px(100.);

/// The typefaces words can be set in, by name: the system's, and those the app loaded, without what the system names
/// but GPUI cannot load — a typeface without Latin letters — and without those of mere signs.
///
/// `None` while they are looked for, once in the app's life and beside it (some hundred files are opened): the windows
/// are drawn anew when they are found. Typefaces installed later are there at the app's next start.
pub fn families(cx: &mut App) -> Option<Arc<[Family]>> {
    match cx.try_global::<Families>() {
        Some(Families::Found(found)) => return Some(Arc::clone(found)),
        Some(Families::Looking) => return None,
        None => {}
    }
    cx.set_global(Families::Looking);
    let text = Arc::clone(cx.text_system());
    let looking = cx
        .background_executor()
        .spawn(async move { look_for(&text) });
    cx.spawn(async move |cx| {
        let found = looking.await;
        cx.update(|cx| {
            cx.set_global(Families::Found(found));
            cx.refresh_windows();
        });
    })
    .detach();
    None
}

/// The typefaces `text` can set words in, by name.
fn look_for(text: &TextSystem) -> Arc<[Family]> {
    let mut names = text.all_font_names();
    names.sort_by_cached_key(|name| name.to_lowercase());
    let falls_back = names.iter().any(|name| FALLBACKS.contains(&name.as_str()));
    names
        .into_iter()
        // Hidden ones, the system's own for its interface, begin with a point.
        .filter(|name| !name.starts_with('.') && !SIGNS.contains(&name.as_str()))
        .filter(|name| falls_back || [INTER, JETBRAINS_MONO].contains(&name.as_str()))
        .filter_map(|name| {
            let name = SharedString::from(name);
            let id = text.resolve_font(&font(name.clone()));
            // One that cannot be loaded is another by now.
            if text.get_font_for_id(id)?.family != name {
                return None;
            }
            let wide: Vec<Pixels> = EVEN
                .iter()
                .filter_map(|letter| Some(text.advance(id, MEASURED_AT, *letter).ok()?.width))
                .collect();
            let monospaced =
                wide.len() == EVEN.len() && wide.windows(2).all(|pair| pair[0] == pair[1]);
            Some(Family { name, monospaced })
        })
        .collect()
}

/// The typefaces are still looked for, until others are posed.
#[cfg(test)]
pub(crate) fn pose_looking(cx: &mut App) {
    cx.set_global(Families::Looking);
}

/// Stands `names` in for the typefaces there are, each with whether it is monospaced: a test's text system has none.
#[cfg(test)]
pub(crate) fn pose_families(names: &[(&'static str, bool)], cx: &mut App) {
    let posed = names
        .iter()
        .map(|&(name, monospaced)| Family {
            name: name.into(),
            monospaced,
        })
        .collect();
    cx.set_global(Families::Found(posed));
}

#[cfg(test)]
mod tests {
    use super::{INTER, INTER_FILES, JETBRAINS_MONO, MONO_FILES};
    #[cfg(feature = "terminal")]
    use super::{SYMBOLS, SYMBOLS_FILE};

    #[test]
    fn every_weight_is_a_truetype_file_of_inter() {
        for file in INTER_FILES {
            assert_eq!(&file[..4], &[0, 1, 0, 0], "a TrueType file");
            // Names are kept in UTF-16, big-endian.
            let wide: Vec<u8> = INTER.bytes().flat_map(|byte| [0, byte]).collect();
            let named = file
                .windows(wide.len())
                .any(|window| window == wide.as_slice());
            assert!(named, "named Inter");
        }
    }

    #[test]
    fn every_style_is_a_truetype_file_of_jetbrains_mono() {
        for file in MONO_FILES {
            assert_eq!(&file[..4], &[0, 1, 0, 0], "a TrueType file");
            let wide: Vec<u8> = JETBRAINS_MONO.bytes().flat_map(|byte| [0, byte]).collect();
            let named = file
                .windows(wide.len())
                .any(|window| window == wide.as_slice());
            assert!(named, "named JetBrains Mono");
        }
    }

    #[cfg(feature = "terminal")]
    #[test]
    fn the_symbols_are_a_truetype_file_of_their_family() {
        assert_eq!(&SYMBOLS_FILE[..4], &[0, 1, 0, 0], "a TrueType file");
        let wide: Vec<u8> = SYMBOLS.bytes().flat_map(|byte| [0, byte]).collect();
        let named = SYMBOLS_FILE
            .windows(wide.len())
            .any(|window| window == wide.as_slice());
        assert!(named, "named {SYMBOLS}");
    }

    /// With the system's own text, not the tests': it is what refuses a font it cannot use. Only Linux gives it to a
    /// test: macOS wants the main thread — there the catalog's picture of the terminal shows the symbols —, and Windows
    /// without a window has a stand-in that knows every character.
    #[cfg(all(feature = "terminal", target_os = "linux"))]
    #[test]
    fn the_system_draws_a_prompts_symbols_from_their_file() {
        let text = gpui_kit::platform::current_platform(true).text_system();
        text.add_fonts(vec![std::borrow::Cow::Borrowed(SYMBOLS_FILE)])
            .expect("it is a font");
        let font = text
            .font_id(&gpui_kit::font(SYMBOLS))
            .expect("it is loaded");
        // Apple, a folder, Git, a branch, a clock, and one of the plane above the first.
        for ch in [
            '\u{f179}',
            '\u{f07c}',
            '\u{f1d3}',
            '\u{f126}',
            '\u{f017}',
            '\u{f0633}',
        ] {
            assert!(text.glyph_for_char(font, ch).is_some(), "{ch:?}");
        }
    }
}
