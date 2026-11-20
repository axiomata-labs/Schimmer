//! The library's typeface (`docs/plans/library.md` Q12): Inter, shipped with Schimmer in four fixed weights so it looks
//! the same on every system — fixed, because a variable font gives GPUI only its default weight. Its licence, the SIL
//! Open Font License 1.1, lies beside the files (`fonts/inter/OFL.txt`) and is also kept inside each file (its name
//! table). An app that ships Schimmer ships `OFL.txt` with it — in its bundle's resources — since the code's licence
//! (MIT or Apache-2.0) does not cover the font.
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

/// The typeface an app runs in: the library's, or one the app chose.
struct Chosen {
    family: SharedString,
    /// Whether the app chose it ([`choose`]): then dressing in Inter leaves it.
    by_app: bool,
}

impl Global for Chosen {}

/// Puts the app in the library's typeface, unless the app chose its own. Loads Inter once.
pub fn install(cx: &mut App) {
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
    use super::{INTER, INTER_FILES};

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
}
