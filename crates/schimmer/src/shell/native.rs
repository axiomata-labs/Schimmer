//! What the floating look needs of the system that GPUI does not offer (`docs/slabs-spike.md`): no shadow round the
//! window's rectangle, the system's blur only behind the slabs, and a grip to resize the window by — without its
//! shadow, macOS gives the window no edge to take hold of. On macOS through the window's AppKit view; on other systems
//! the slabs are solid and the window is resized by the system ([`Window::start_window_resize`]).

use gpui_kit::{App, Bounds, Pixels, ResizeEdge, Window};

/// A frame on the screen: `x`, `y` from the screen's bottom left as the system counts, and the size, px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Where a resize took hold: the window's frame and the pointer on the screen then.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grip {
    pub frame: Frame,
    pub pointer: (f64, f64),
}

/// The frame `grip`'s window takes once the pointer moved by `moved` (screen points, up positive) at `edge`: the
/// edges held stay put, and the window is never smaller than `least` along what is resized.
#[cfg(any(target_os = "macos", test))]
pub fn resized(grip: Grip, edge: ResizeEdge, moved: (f64, f64), least: (f64, f64)) -> Frame {
    let Frame {
        x,
        y,
        width,
        height,
    } = grip.frame;
    let (dx, dy) = moved;
    let left = matches!(
        edge,
        ResizeEdge::Left | ResizeEdge::TopLeft | ResizeEdge::BottomLeft
    );
    let right = matches!(
        edge,
        ResizeEdge::Right | ResizeEdge::TopRight | ResizeEdge::BottomRight
    );
    let top = matches!(
        edge,
        ResizeEdge::Top | ResizeEdge::TopLeft | ResizeEdge::TopRight
    );
    let bottom = matches!(
        edge,
        ResizeEdge::Bottom | ResizeEdge::BottomLeft | ResizeEdge::BottomRight
    );
    // Only what is resized is held to the least: a side edge leaves the height as it is, however small.
    let new_width = if left {
        (width - dx).max(least.0)
    } else if right {
        (width + dx).max(least.0)
    } else {
        width
    };
    // The screen counts up: the top edge follows the pointer up, the bottom edge down.
    let new_height = if top {
        (height + dy).max(least.1)
    } else if bottom {
        (height - dy).max(least.1)
    } else {
        height
    };
    Frame {
        // Taken at the left or bottom, the opposite edge stays where it was.
        x: if left { x + width - new_width } else { x },
        y: if bottom { y + height - new_height } else { y },
        width: new_width,
        height: new_height,
    }
}

/// The window's frame and the pointer now, for a resize that starts here; `None` where the system resizes by itself,
/// or the window is not to be resized (built so, or filling the screen).
pub fn grip(window: &Window) -> Option<Grip> {
    #[cfg(target_os = "macos")]
    return mac::grip(window);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window;
        None
    }
}

/// How wide the window's three buttons stand together, from the first's left to the last's right; `None` where the
/// window has none. Measured, since the system's buttons are not as wide in every version.
pub fn lights_width(window: &Window) -> Option<f32> {
    #[cfg(target_os = "macos")]
    return mac::lights_width(window);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window;
        None
    }
}

/// Resizes `window` for the pointer where it is now, from `grip` at `edge`; done after this event, outside GPUI's own
/// handling, since the new frame calls back into it.
pub fn resize(window: &Window, grip: Grip, edge: ResizeEdge, least: (f64, f64), cx: &mut App) {
    #[cfg(target_os = "macos")]
    mac::resize(window, grip, edge, least, cx);
    #[cfg(not(target_os = "macos"))]
    let _ = (window, grip, edge, least, cx);
}

/// Takes the system's shadow (and with it the hairline round the window's rectangle) away: the slabs draw their own.
pub fn drop_system_shadow(window: &Window) {
    #[cfg(target_os = "macos")]
    mac::drop_system_shadow(window);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// Lets the system's blur show only behind `slabs` (rounded by `radius` each), measured in a window `height` high;
/// `false` while the window has no blur to mask yet — it gets one some frames after it opens.
pub fn mask_blur(window: &Window, slabs: &[(Bounds<Pixels>, f32)], height: f32) -> bool {
    #[cfg(target_os = "macos")]
    return mac::mask_blur(window, slabs, height);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, slabs, height);
        true
    }
}

/// Wakes the system's side of the window's accessibility, as a screen reader does when it first asks the window what
/// it holds: from then on GPUI builds the tree each frame ([`Window::debug_a11y_tree_json`]). On macOS only; elsewhere
/// the tree is built once an assistive technology asks.
pub fn wake_accessibility(window: &Window) {
    #[cfg(target_os = "macos")]
    mac::wake_accessibility(window);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// How numbers, days and times are written here, as macOS says with the owner's own settings — the 24-hour switch, the
/// first day of the week, the separators, the order of a day —; `None` where it cannot say.
#[cfg(target_os = "macos")]
pub(crate) fn formats() -> Option<crate::formats::Formats> {
    use crate::formats::{Formats, Hours};
    use objc2_core_foundation::{
        CFCalendar, CFDateFormatter, CFDateFormatterStyle, CFLocale, CFString,
        kCFLocaleDecimalSeparator, kCFLocaleGroupingSeparator,
    };

    /// Sunday, as CoreFoundation counts the weekdays from 1.
    const SUNDAY: isize = 1;
    let locale = CFLocale::current()?;
    let mut formats = Formats::of_locale(&locale.identifier()?.to_string());
    // SAFETY: the keys are CoreFoundation's own constants, there for as long as the process lives.
    let (decimal, grouping) = unsafe { (kCFLocaleDecimalSeparator, kCFLocaleGroupingSeparator) };
    let mark = |key| {
        locale
            .value(key)
            .and_then(|value| value.downcast::<CFString>().ok())
            .and_then(|text| text.to_string().chars().next())
    };
    if let Some(decimal) = mark(decimal) {
        formats.decimal = decimal;
    }
    if let Some(group) = mark(grouping) {
        formats.group = group;
    }
    if let Some(calendar) = CFCalendar::current() {
        formats.sunday_first = calendar.first_weekday() == SUNDAY;
    }
    // A formatter's pattern for the current locale holds the owner's own choices: "HH:mm" or "h:mm a", "dd.MM.yy".
    let pattern = |date, time| {
        // SAFETY: no allocator means the default one; the locale is a live CFLocale.
        unsafe { CFDateFormatter::new(None, Some(&locale), date, time) }
            .and_then(|formatter| formatter.format())
            .map(|pattern| pattern.to_string())
    };
    let (none, short) = (
        CFDateFormatterStyle::NoStyle,
        CFDateFormatterStyle::ShortStyle,
    );
    if let Some(time) = pattern(none, short) {
        // An hour of twelve is `h` or `K` outside quotes ("h:mm a"); fr-CA's "HH 'h' mm" counts to 24.
        let mut quoted = false;
        let twelve = time.chars().any(|c| {
            if c == '\'' {
                quoted = !quoted;
            }
            !quoted && matches!(c, 'h' | 'K')
        });
        formats.hours = if twelve {
            Hours::Twelve
        } else {
            Hours::TwentyFour
        };
    }
    if let Some((order, mark)) = pattern(short, none)
        .as_deref()
        .and_then(Formats::order_of_pattern)
    {
        formats.order = order;
        formats.date_mark = mark;
    }
    Some(formats)
}

#[cfg(target_os = "macos")]
mod mac {
    use gpui_kit::{App, Bounds, Pixels, ResizeEdge, Window};
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool};
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_core_graphics::CGColor;
    use objc2_quartz_core::{CALayer, CATransaction};
    use raw_window_handle::RawWindowHandle;

    /// The window's NSView: GPUI's own, inside the window's content view.
    fn ns_view(window: &Window) -> Option<*mut AnyObject> {
        let handle = raw_window_handle::HasWindowHandle::window_handle(window).ok()?;
        match handle.as_raw() {
            RawWindowHandle::AppKit(appkit) => Some(appkit.ns_view.as_ptr().cast()),
            _ => None,
        }
    }

    /// `NSWindowButton`'s close and zoom: the first and the last of the three.
    const CLOSE_BUTTON: usize = 0;
    const ZOOM_BUTTON: usize = 2;
    /// `NSWindowStyleMask`'s resizable and full screen.
    const RESIZABLE: usize = 1 << 3;
    const FULL_SCREEN: usize = 1 << 14;

    /// The window's NSWindow, or null.
    fn ns_window(window: &Window) -> *mut AnyObject {
        let Some(view) = ns_view(window) else {
            return std::ptr::null_mut();
        };
        // SAFETY: the view is the window's own, alive while the window is; `window` is a plain NSView message.
        unsafe { msg_send![view, window] }
    }

    fn pointer() -> (f64, f64) {
        // SAFETY: a class message of NSEvent, the pointer on the screen in the screen's own points.
        let at: CGPoint = unsafe { msg_send![objc2::class!(NSEvent), mouseLocation] };
        (at.x, at.y)
    }

    pub fn lights_width(window: &Window) -> Option<f32> {
        let native = ns_window(window);
        if native.is_null() {
            return None;
        }
        // SAFETY: `standardWindowButton:` of the window's own NSWindow and their frames, on the main
        // thread; a missing button is null and checked.
        unsafe {
            let close: *mut AnyObject = msg_send![native, standardWindowButton: CLOSE_BUTTON];
            let zoom: *mut AnyObject = msg_send![native, standardWindowButton: ZOOM_BUTTON];
            if close.is_null() || zoom.is_null() {
                return None;
            }
            let close: CGRect = msg_send![close, frame];
            let zoom: CGRect = msg_send![zoom, frame];
            Some((zoom.origin.x + zoom.size.width - close.origin.x) as f32)
        }
    }

    pub fn grip(window: &Window) -> Option<super::Grip> {
        let native = ns_window(window);
        if native.is_null() {
            return None;
        }
        // SAFETY: `styleMask` and `frame` of the window's own NSWindow, on the main thread.
        let (style, frame): (usize, CGRect) =
            unsafe { (msg_send![native, styleMask], msg_send![native, frame]) };
        // A window that is not to be resized, or fills the screen, is left as it is.
        if style & RESIZABLE == 0 || style & FULL_SCREEN != 0 {
            return None;
        }
        Some(super::Grip {
            frame: super::Frame {
                x: frame.origin.x,
                y: frame.origin.y,
                width: frame.size.width,
                height: frame.size.height,
            },
            pointer: pointer(),
        })
    }

    pub fn resize(
        window: &Window,
        grip: super::Grip,
        edge: ResizeEdge,
        least: (f64, f64),
        cx: &mut App,
    ) {
        let native = ns_window(window);
        if native.is_null() {
            return;
        }
        // SAFETY: the window's own NSWindow, retained so it outlives the task below even if the window closes first.
        let Some(native) = (unsafe { Retained::retain(native) }) else {
            return;
        };
        let now = pointer();
        let to = super::resized(
            grip,
            edge,
            (now.0 - grip.pointer.0, now.1 - grip.pointer.1),
            least,
        );
        cx.foreground_executor()
            .spawn(async move {
                let frame = CGRect::new(CGPoint::new(to.x, to.y), CGSize::new(to.width, to.height));
                // SAFETY: `setFrame:display:` on the main thread, where foreground tasks run, outside GPUI's handling
                // of the event that asked for it.
                unsafe {
                    let _: () = msg_send![&*native, setFrame: frame, display: Bool::YES];
                }
            })
            .detach();
    }

    pub fn wake_accessibility(window: &Window) {
        let Some(view) = ns_view(window) else {
            return;
        };
        // SAFETY: the view is the window's own, alive while the window is; `window`, `contentView` and
        // `accessibilityChildren` are plain NSView, NSWindow and NSAccessibility messages, sent on the main thread.
        // AccessKit's adapter answers for the content view, and activates as it is first asked.
        unsafe {
            let native: *mut AnyObject = msg_send![view, window];
            if native.is_null() {
                return;
            }
            let content: *mut AnyObject = msg_send![native, contentView];
            if !content.is_null() {
                let _: *mut AnyObject = msg_send![content, accessibilityChildren];
            }
        }
    }

    pub fn drop_system_shadow(window: &Window) {
        let Some(view) = ns_view(window) else {
            return;
        };
        // SAFETY: the view is the window's own, alive while the window is; `window` and `setHasShadow:` are plain
        // NSView and NSWindow messages, sent on the main thread where GPUI draws.
        unsafe {
            let native: *mut AnyObject = msg_send![view, window];
            if !native.is_null() {
                let _: () = msg_send![native, setHasShadow: Bool::NO];
            }
        }
    }

    pub fn mask_blur(window: &Window, slabs: &[(Bounds<Pixels>, f32)], height: f32) -> bool {
        let Some(view) = ns_view(window) else {
            return false;
        };
        // SAFETY: AppKit and Core Animation messages on the main thread, to views and layers the window owns. The blur
        // is the `NSVisualEffectView` GPUI lays beside its own view in the window's content view.
        unsafe {
            let native: *mut AnyObject = msg_send![view, window];
            if native.is_null() {
                return false;
            }
            let content: *mut AnyObject = msg_send![native, contentView];
            let subviews: *mut AnyObject = msg_send![content, subviews];
            let count: usize = msg_send![subviews, count];
            let mut blur: *mut AnyObject = std::ptr::null_mut();
            for index in 0..count {
                let candidate: *mut AnyObject = msg_send![subviews, objectAtIndex: index];
                let is_blur: Bool =
                    msg_send![candidate, isKindOfClass: objc2::class!(NSVisualEffectView)];
                if is_blur.as_bool() {
                    blur = candidate;
                }
            }
            if blur.is_null() {
                return false;
            }
            let layer: *mut CALayer = msg_send![blur, layer];
            let Some(layer) = layer.as_ref() else {
                return false;
            };
            // The height the slabs were measured in, not the layer's, which may lag a live resize.
            let height = f64::from(height);
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            let mask: Retained<CALayer> = CALayer::new();
            mask.setFrame(layer.bounds());
            let opaque = CGColor::new_generic_gray(0., 1.);
            for (spot, radius) in slabs {
                let piece: Retained<CALayer> = CALayer::new();
                let x = f64::from(f32::from(spot.origin.x));
                let y = f64::from(f32::from(spot.origin.y));
                let w = f64::from(f32::from(spot.size.width));
                let h = f64::from(f32::from(spot.size.height));
                // Core Animation counts from the bottom, the window from the top.
                piece.setFrame(CGRect::new(
                    CGPoint::new(x, height - y - h),
                    CGSize::new(w, h),
                ));
                piece.setCornerRadius(f64::from(*radius).min(h / 2.).min(w / 2.));
                piece.setBackgroundColor(Some(&opaque));
                mask.addSublayer(&piece);
            }
            layer.setMask(Some(&mask));
            CATransaction::commit();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRIP: Grip = Grip {
        frame: Frame {
            x: 100.,
            y: 200.,
            width: 800.,
            height: 600.,
        },
        pointer: (0., 0.),
    };
    const LEAST: (f64, f64) = (480., 360.);

    #[test]
    fn the_right_and_top_edges_follow_the_pointer_and_the_window_stays_where_it_stood() {
        let to = resized(GRIP, ResizeEdge::TopRight, (50., 30.), LEAST);
        assert_eq!(
            to,
            Frame {
                x: 100.,
                y: 200.,
                width: 850.,
                height: 630.
            }
        );
    }

    #[test]
    fn taken_at_the_left_or_bottom_the_opposite_edges_stay_put() {
        let to = resized(GRIP, ResizeEdge::BottomLeft, (-40., -20.), LEAST);
        assert_eq!(to.width, 840.);
        assert_eq!(to.height, 620.);
        assert_eq!(to.x + to.width, 900., "the right edge stays");
        assert_eq!(to.y + to.height, 800., "the top edge stays");
    }

    #[test]
    fn the_window_never_gets_smaller_than_the_least_and_does_not_slide_when_it_stops() {
        let to = resized(GRIP, ResizeEdge::Left, (700., 0.), LEAST);
        assert_eq!(to.width, 480.);
        assert_eq!(
            to.x + to.width,
            900.,
            "the right edge stays where the least stops it"
        );
        let to = resized(GRIP, ResizeEdge::Bottom, (0., 500.), LEAST);
        assert_eq!(to.height, 360.);
        assert_eq!(to.y + to.height, 800.);
    }

    #[test]
    fn a_side_edge_leaves_the_other_direction_alone() {
        let to = resized(GRIP, ResizeEdge::Right, (10., 99.), LEAST);
        assert_eq!(to.height, 600.);
        assert_eq!(to.y, 200.);
    }
}
