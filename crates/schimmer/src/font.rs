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

use std::borrow::Cow;

use gpui_kit::component::Theme;
use gpui_kit::{App, Global, SharedString};

/// The family the library's typeface is known by.
pub const INTER: &str = "Inter";

/// Inter's weights: regular, medium, semibold, bold — what the parts use.
const INTER_FILES: [&[u8]; 4] = [
    include_bytes!("../fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../fonts/inter/Inter-Medium.ttf"),
    include_bytes!("../fonts/inter/Inter-SemiBold.ttf"),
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
