//! What the system's settings for access ask of the look: less motion, more contrast, slabs that are not
//! see-through. Read when the shell is dressed and again every few seconds, so a change in the system's settings shows
//! without the app starting anew. On macOS from the settings of Accessibility → Display; on Linux from GNOME's
//! settings (`gsettings`), where they are there; elsewhere nothing is asked yet.
//!
//! Less motion goes to GPUI (`App::set_reduce_motion`), which every part already asks; more contrast and solid slabs
//! go to the palette ([`super::Palette::of`]). An app that offers its own settings for them says so with [`set_needs`];
//! one that only sets GPUI's reduced motion itself keeps that until the system's setting changes.

use std::time::Duration;

use gpui_kit::{App, Global};

/// How often the system's settings are read again.
const LOOK_AGAIN: Duration = Duration::from_secs(3);
/// Whether they are read on the main thread: on macOS three messages to NSWorkspace, at home there; elsewhere a
/// process (`gsettings`), which must not hold up a frame.
const READ_ON_MAIN: bool = cfg!(target_os = "macos");
/// How far the words may be scaled down and up: smaller is unreadable; twice their size is what WCAG asks a page to
/// bear (1.4.4), and every part grows with them ([`crate::parts::grown`]); beyond, a window of usual size holds
/// little more than a part (`docs/accessibility.md`).
const LEAST_SCALE: f32 = 0.75;
const MOST_SCALE: f32 = 2.;

/// What an app chose for itself, over the system's settings.
struct OwnNeeds;

impl Global for OwnNeeds {}

/// Takes `needs` instead of the system's settings — for an app's own settings of motion, contrast and solid slabs —,
/// or, with `None`, the system's again.
pub fn set_needs(needs: Option<Needs>, cx: &mut App) {
    match needs {
        Some(needs) => {
            cx.set_global(OwnNeeds);
            take(needs, cx);
        }
        None => {
            forget::<OwnNeeds>(cx);
            take(read(), cx);
        }
    }
}

/// Takes away what an app chose for itself, if it ever did: GPUI panics where there is nothing to take away.
fn forget<G: Global>(cx: &mut App) {
    if cx.has_global::<G>() {
        cx.remove_global::<G>();
    }
}

/// The scale of the words an app chose for itself, over the system's.
struct OwnTextScale(f32);

impl Global for OwnTextScale {}

/// Scales every word in the app's windows by `scale` (1 is the look's own size), or, with `None`, by what the system
/// asks (GNOME's text scaling; macOS asks nothing of an app's words). For an app's own setting of the text's size.
pub fn set_text_scale(scale: Option<f32>, cx: &mut App) {
    match scale {
        Some(scale) => cx.set_global(OwnTextScale(scale)),
        None => {
            forget::<OwnTextScale>(cx);
        }
    }
    cx.refresh_windows();
}

/// The scale of the words now: the app's, else the system's, within what the look has room for.
pub fn text_scale(cx: &App) -> f32 {
    let scale = cx
        .try_global::<OwnTextScale>()
        .map_or_else(|| cx.text_scale_factor(), |own| own.0);
    readable_scale(scale)
}

/// `scale` within what the look has room for; 1 for one that is no number.
pub(crate) fn readable_scale(scale: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(LEAST_SCALE, MOST_SCALE)
    } else {
        1.
    }
}

/// What the system's settings for access ask of the look.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Needs {
    /// Motion spared: what moves is there at once.
    pub less_motion: bool,
    /// Edges, quiet words and wells stronger, so what is there stands out from what it lies on.
    pub more_contrast: bool,
    /// Slabs solid, the desktop not shining through.
    pub solid: bool,
}

impl Global for Needs {}

/// Marks that the settings are being watched: dressing the shell again starts no second watch.
struct Watched;

impl Global for Watched {}

/// What the system's settings ask of the look now — all off until the shell is dressed, and where nothing is asked.
pub fn needs(cx: &App) -> Needs {
    cx.try_global::<Needs>().copied().unwrap_or_default()
}

/// Reads the system's settings, takes them on, and keeps watching them.
pub(crate) fn follow(cx: &mut App) {
    if !cx.has_global::<OwnNeeds>() {
        take(read(), cx);
    }
    if cx.has_global::<Watched>() {
        return;
    }
    cx.set_global(Watched);
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(LOOK_AGAIN).await;
            let read = if READ_ON_MAIN {
                cx.update(|_| read())
            } else {
                cx.background_executor().spawn(async { read() }).await
            };
            // The watch ends with the app, which drops it.
            cx.update(|cx| {
                if !cx.has_global::<OwnNeeds>() {
                    take(read, cx);
                }
            });
        }
    })
    .detach();
}

/// Takes on `read` where it differs from what was taken before; less motion goes to GPUI only when it changed, so
/// an app's own choice stands until the system's setting changes. At the first reading only a wish for less motion
/// is passed on: an app that spared motion before the shell was dressed keeps that.
fn take(read: Needs, cx: &mut App) {
    let before = cx.try_global::<Needs>().copied();
    if before == Some(read) {
        return;
    }
    let changed = match before {
        Some(before) => before.less_motion != read.less_motion,
        None => read.less_motion,
    };
    if changed {
        cx.set_reduce_motion(read.less_motion);
    }
    cx.set_global(read);
    cx.refresh_windows();
}

/// The system's settings, as they are now; in this crate's tests none, so a test sees the same on every machine.
fn read() -> Needs {
    #[cfg(test)]
    return Needs::default();
    #[cfg(all(not(test), target_os = "macos"))]
    return mac::read();
    #[cfg(all(not(test), target_os = "linux"))]
    return gnome::read();
    #[cfg(all(not(test), not(any(target_os = "macos", target_os = "linux"))))]
    Needs::default()
}

#[cfg(all(not(test), target_os = "macos"))]
mod mac {
    use objc2::msg_send;
    use objc2::runtime::{AnyObject, Bool};

    use super::Needs;

    pub fn read() -> Needs {
        // SAFETY: `sharedWorkspace` and the three `accessibilityDisplayShould…` getters are plain NSWorkspace messages
        // without arguments, sent on the main thread (`READ_ON_MAIN`), whose run loop drains what they autorelease;
        // the shared workspace lives as long as the app.
        unsafe {
            let workspace: *mut AnyObject = msg_send![objc2::class!(NSWorkspace), sharedWorkspace];
            if workspace.is_null() {
                return Needs::default();
            }
            let motion: Bool = msg_send![workspace, accessibilityDisplayShouldReduceMotion];
            let contrast: Bool = msg_send![workspace, accessibilityDisplayShouldIncreaseContrast];
            let solid: Bool = msg_send![workspace, accessibilityDisplayShouldReduceTransparency];
            Needs {
                less_motion: motion.as_bool(),
                more_contrast: contrast.as_bool(),
                // More contrast takes the see-through away too, as the system's own windows do.
                solid: solid.as_bool() || contrast.as_bool(),
            }
        }
    }
}

#[cfg(all(not(test), target_os = "linux"))]
mod gnome {
    use std::process::Command;

    use super::Needs;

    /// One of GNOME's settings, `true` or `false`; `None` where there is no `gsettings` or no such key.
    fn flag(schema: &str, key: &str) -> Option<bool> {
        let out = Command::new("gsettings")
            .args(["get", schema, key])
            .output()
            .ok()?;
        match String::from_utf8_lossy(&out.stdout).trim() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    }

    pub fn read() -> Needs {
        let less_motion =
            flag("org.gnome.desktop.interface", "enable-animations").is_some_and(|on| !on);
        let more_contrast =
            flag("org.gnome.desktop.a11y.interface", "high-contrast").unwrap_or(false);
        Needs {
            less_motion,
            more_contrast,
            solid: more_contrast,
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::{
        LEAST_SCALE, MOST_SCALE, Needs, OwnNeeds, forget, needs, set_text_scale, take, text_scale,
    };

    #[gpui_kit::test]
    fn less_motion_reaches_gpui_and_an_apps_own_choice_stands_until_the_system_changes(
        cx: &mut TestAppContext,
    ) {
        let asked = Needs {
            less_motion: true,
            ..Needs::default()
        };
        cx.update(|cx| take(asked, cx));
        assert!(
            cx.update(|cx| cx.reduce_motion()),
            "the system's wish reaches every part"
        );
        assert_eq!(cx.update(|cx| needs(cx)), asked);

        // The app lets its user have motion after all; the same reading again leaves that be.
        cx.update(|cx| cx.set_reduce_motion(false));
        cx.update(|cx| take(asked, cx));
        assert!(
            !cx.update(|cx| cx.reduce_motion()),
            "the app's choice stands"
        );

        // The system's setting changes: it is taken again.
        cx.update(|cx| take(Needs::default(), cx));
        cx.update(|cx| take(asked, cx));
        assert!(cx.update(|cx| cx.reduce_motion()));
    }

    #[gpui_kit::test]
    fn an_app_that_spared_motion_before_the_first_reading_keeps_it(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        cx.update(|cx| take(Needs::default(), cx));
        assert!(
            cx.update(|cx| cx.reduce_motion()),
            "the system asks nothing: the app's choice stands"
        );
    }

    #[gpui_kit::test]
    fn the_words_scale_as_an_app_asks_within_what_the_look_bears(cx: &mut TestAppContext) {
        let asked = |scale: f32, cx: &mut TestAppContext| {
            cx.update(|cx| {
                set_text_scale(Some(scale), cx);
                text_scale(cx)
            })
        };
        assert_eq!(asked(1.5, cx), 1.5);
        assert_eq!(
            asked(2., cx),
            2.,
            "twice the words, as WCAG asks a page to bear"
        );
        assert_eq!(asked(3., cx), MOST_SCALE);
        assert_eq!(asked(0.5, cx), LEAST_SCALE);
        assert_eq!(asked(f32::NAN, cx), 1., "what is no number asks nothing");
    }

    /// An app hands its settings on as they are, also where the owner never set one.
    #[gpui_kit::test]
    fn nothing_of_ones_own_can_be_said_before_anything_was(cx: &mut TestAppContext) {
        cx.update(|cx| {
            set_text_scale(None, cx);
            assert_eq!(text_scale(cx), 1.);
            set_text_scale(Some(1.5), cx);
            set_text_scale(None, cx);
            set_text_scale(None, cx);
            assert_eq!(text_scale(cx), 1.);

            // `set_needs(None)` forgets the same way; it would read this machine's own settings here.
            forget::<OwnNeeds>(cx);
        });
    }
}
