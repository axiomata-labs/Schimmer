//! Looking at a window without a screen: a painted desktop to lie behind the glass, and the window drawn into a
//! picture. An app's sample mode uses both to check its pages one by one (`docs/pitfalls.md` §2).
//!
//! A picture needs the feature `shots` (GPUI's `test-support`, which draws a window off-screen); without it
//! [`shoot`] says so and ends the app. [`shoot`] draws a window the app opened on the screen; `render` opens none — no
//! window shows, none takes the focus, and the picture is the same on every run: the catalog's pictures, which CI
//! compares with the README's (`tools/pictures/take.sh --check`). What a screen reader is told of the window — its
//! tree of roles and names — [`listen`] writes down, with or without the feature.

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::*;

/// How many frames a picture, or the tree a screen reader hears, waits for: what a page reads in the background comes
/// in over the first ones.
const SHOT_FRAMES: u32 = 6;
/// How many of the picture's pixels a pixel of the window takes, across, where the app does not say: one, as on a
/// screen of normal density.
#[cfg(feature = "shots")]
const PICTURE_SCALE: f32 = 1.;
/// How far apart those frames are.
const SHOT_FRAME: Duration = Duration::from_millis(120);

/// A desktop painted behind the glass: pools of colour, about as soft as macOS blurs what lies behind a window.
/// A picture taken without a screen has nothing to shine through; this stands in for it. Absolute, fills its parent
/// — the first child of the window's root.
pub fn desk(dark: bool) -> Div {
    /// How far a pool's colour runs, px: about the blur macOS lays over a desktop.
    const BLUR: f32 = 110.;
    let pool = |left: f32, top: f32, side: f32, hue: f32| {
        div()
            .absolute()
            .left(relative(left))
            .top(relative(top))
            .size(px(side))
            .rounded_full()
            .shadow(vec![
                BoxShadow::new(px(0.), px(0.), hsla(hue, 0.85, 0.55, 0.9))
                    .blur_radius(px(BLUR))
                    .spread_radius(px(side * 0.2)),
            ])
    };
    div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .bg(if dark {
            hsla(0.64, 0.35, 0.10, 1.)
        } else {
            hsla(0.10, 0.30, 0.86, 1.)
        })
        .child(pool(0.02, 0.05, 300., 0.60))
        .child(pool(0.62, -0.05, 260., 0.93))
        .child(pool(0.40, 0.55, 320., 0.08))
        .child(pool(0.05, 0.75, 220., 0.45))
        .child(pool(0.85, 0.65, 240., 0.75))
}

/// Draws `window` into the picture `path` (PNG) and ends the app. The frames are drawn by hand: without a screen
/// to show them on (it is locked, or the window is out of sight) the system asks for none. What moves is there at
/// once from here on (less motion): the few frames drawn would catch it on its way.
#[cfg(feature = "shots")]
pub fn shoot(window: AnyWindowHandle, path: PathBuf, cx: &mut App) {
    crate::shell::set_needs(
        Some(crate::shell::Needs {
            less_motion: true,
            ..crate::shell::needs(cx)
        }),
        cx,
    );
    cx.spawn(async move |cx| {
        for _ in 0..SHOT_FRAMES {
            cx.background_executor().timer(SHOT_FRAME).await;
            let _ = window.update(cx, |_, window, cx| {
                window.refresh();
                let drawn = window.draw(cx);
                drawn.clear(cx);
            });
        }
        let saved = window
            .update(cx, |_, window, _| window.render_to_image())
            .map_err(|err| err.to_string())
            .and_then(|image| image.map_err(|err| err.to_string()))
            .and_then(|image| image.save(&path).map_err(|err| err.to_string()));
        if let Err(err) = saved {
            eprintln!("no picture was taken: {err}");
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

/// Draws a window into the picture `path` (PNG) without a window on the screen: nothing opens, nothing takes the
/// focus, and the picture is the same on every run — the clock is GPUI's test clock, and what moves is there at once
/// (less motion). `assets` are the app's; `open` does what the app does when it starts — dresses, sets its state —
/// and opens its window with [`crate::window::open`], whose task it gives back with the window's handle. The language
/// and how numbers and days are written stay the app's to set before (`lang::set`, `formats::set`): left alone, the
/// formats are the machine's, and a picture taken on another machine may differ.
///
/// # Errors
/// Where the system draws nothing off-screen (Windows, a Linux without a GPU), where `open` fails, or where the
/// picture cannot be written.
#[cfg(feature = "shots")]
pub fn render(
    assets: impl AssetSource,
    open: impl FnOnce(&mut App) -> Task<Result<AnyWindowHandle>>,
    path: &std::path::Path,
) -> Result<()> {
    render_scaled(assets, open, path, PICTURE_SCALE)
}

/// Draws a window into a picture as [`render`] does, with `scale` pixels of the picture to one of the window, across:
/// 2 is what a screen of double density shows, for a page on the web that stays sharp there. The window is laid out
/// the same at every scale; the picture is `scale` times as wide and as high, and no larger than the GPU can draw.
///
/// # Errors
/// As [`render`], and where `scale` is not a number above 0.
#[cfg(feature = "shots")]
pub fn render_scaled(
    assets: impl AssetSource,
    open: impl FnOnce(&mut App) -> Task<Result<AnyWindowHandle>>,
    path: &std::path::Path,
    scale: f32,
) -> Result<()> {
    use std::sync::Arc;

    if !scale.is_finite() || scale <= 0. {
        anyhow::bail!("a picture's scale is a number above 0, not {scale}");
    }
    let text = gpui_kit::platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text,
        Arc::new(assets),
        gpui_kit::platform::current_headless_renderer,
    );
    let window = cx.update(|cx| {
        // What moves is there at once: a picture of what comes and goes would depend on the moment it is taken.
        crate::shell::set_needs(
            Some(crate::shell::Needs {
                less_motion: true,
                ..crate::shell::needs(cx)
            }),
            cx,
        );
        open(cx)
    });
    // The window opens on the app's next turn: run it until the window stands.
    let window = cx.foreground_executor().block_test(window)?;
    // GPUI's own window without a screen stands on one of double density: the scale is said in every case.
    cx.simulate_window_scale_factor_change(window, scale);
    for _ in 0..SHOT_FRAMES {
        cx.advance_clock(SHOT_FRAME);
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            window.refresh();
            let drawn = window.draw(cx);
            drawn.clear(cx);
        })?;
    }
    let image = cx.capture_screenshot(window)?;
    image.save(path)?;
    Ok(())
}

/// Without the feature `shots` no picture can be taken: says so and ends the app.
#[cfg(not(feature = "shots"))]
pub fn shoot(_: AnyWindowHandle, _: PathBuf, cx: &mut App) {
    eprintln!("a picture needs a build with `--features shots`");
    cx.quit();
}

/// Writes what a screen reader is told of `window` into `path` as JSON — each node's role, name, value, state and
/// children, and in a debug build the element and the line of code that made it — then ends the app. The window is
/// asked as a screen reader asks it, so GPUI builds the tree; on macOS only, elsewhere an assistive technology must be
/// running. An app's sample mode uses it to check that every part on a page has a name and the right role.
pub fn listen(window: AnyWindowHandle, path: PathBuf, cx: &mut App) {
    cx.spawn(async move |cx| {
        let _ = window.update(cx, |_, window, _| {
            crate::shell::native::wake_accessibility(window)
        });
        for _ in 0..SHOT_FRAMES {
            cx.background_executor().timer(SHOT_FRAME).await;
            let _ = window.update(cx, |_, window, cx| {
                window.refresh();
                let drawn = window.draw(cx);
                drawn.clear(cx);
            });
        }
        let written = window
            .update(cx, |_, window, _| window.debug_a11y_tree_json())
            .map_err(|err| err.to_string())
            .and_then(|tree| {
                tree.ok_or_else(|| "no assistive technology woke the tree".to_string())
            })
            .and_then(|tree| std::fs::write(&path, tree).map_err(|err| err.to_string()));
        if let Err(err) = written {
            eprintln!("the tree was not written: {err}");
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

#[cfg(all(test, feature = "shots"))]
mod tests {
    use std::cell::Cell;

    use gpui_kit::Task;

    use super::render_scaled;

    #[test]
    fn a_scale_no_picture_can_have_is_refused_before_a_window_opens() {
        let file = std::env::temp_dir().join("schimmer-look-refused.png");
        for scale in [0., -2., f32::NAN, f32::INFINITY] {
            let opened = Cell::new(false);
            let open = |_: &mut gpui_kit::App| {
                opened.set(true);
                Task::ready(Err(anyhow::anyhow!("no window")))
            };
            let refused = render_scaled((), open, &file, scale).expect_err("no such scale");
            assert!(
                refused.to_string().contains("above 0"),
                "{scale}: {refused}"
            );
            assert!(!opened.get(), "{scale}: no window opens");
        }
    }
}
