//! What the floating look needs of the system that GPUI does not offer (`docs/slabs-spike.md`): no shadow round the
//! window's rectangle, and the system's blur only behind the slabs. On macOS through the window's AppKit view; on other
//! systems nothing, and the slabs are solid.

use gpui_kit::{Bounds, Pixels, Window};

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

#[cfg(target_os = "macos")]
mod mac {
    use gpui_kit::{Bounds, Pixels, Window};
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
