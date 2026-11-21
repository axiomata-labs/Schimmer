# Spike: slabs floating over the desktop (2026-11-19)

The owner's wish after GEO Monitor's draft: a window that is nothing but slabs floating over the desktop — a dark
rail apart from the content, as many slabs as an app needs, a menu as an object of its own that may float above them,
and the window's width used. Schimmer is to become a real UI library; this spike asks what the platform allows before
the design is grilled. `crates/schimmer/examples/slabs.rs` (removed 2026-11-21 with the old `glass`; in git history up
to `7cc57b6`):

```sh
cargo run -p schimmer --example slabs -- [--light] [--blur] [--slabs N] [--menu] [--no-shadow]
```

Captured on the real desktop (`screencapture -R`), macOS 27, GPUI through gpui-kit 0.9.0 (gpui-pre 0.3.11).

## What was found

1. **A transparent window shows the desktop between the slabs.** `WindowBackgroundAppearance::Transparent`; GPUI
   paints the window's own background at alpha 0.0001 ("to avoid a broken shadow"), which is not seen.
2. **macOS still draws its shadow and a hairline round the whole rectangle** — the window reads as a box again.
   `setHasShadow: NO` on the NSWindow (reached through `raw-window-handle`'s AppKit view, `objc2`) takes both away;
   the slabs' own drop shadows then carry the depth. GPUI has no option for it: it is a macOS-only extra the library
   would do itself (Windows and Linux to be looked at).
3. **Blur is the whole window — unless it is masked.** `Blurred` lays one `NSVisualEffectView` under the whole content view: the
   gaps are frosted too, and the floating is gone. So the floating look and today's glass exclude each other. The
   slabs must be (nearly) opaque — GEO's are: a dark rail, a light grey page, white cards — since text on a
   see-through slab without blur reads against whatever the desktop shows.
   **Glass simulated (`--glass`):** the `NSVisualEffectView` GPUI lays beside its own view in the window's content
   view gets a Core Animation mask — one rounded `CALayer` per slab, from the slabs' bounds noted in prepaint, made
   again only when they move — so macOS blurs only behind the slabs and the gaps stay clear. The view has no layer in
   the first frames; the mask waits for it (`request_animation_frame`). **Seen working**: frosted glass behind each
   slab, the desktop sharp in the gaps. Pitfall: an absolute child without `top_0().left_0()` starts inside its
   parent's padding — the first masks sat 24 px off.
4. **Slabs need rules for little room.** Four slabs of at least 260 px in a 1280 px window overflow it: the last is
   cut at the window's edge. A library needs each slab's minimum and its way out — the rail folds to icons (GEO's
   second picture), a side slab hides or becomes a sheet, slabs wrap.
5. **GEO's colours** (`--geo`): a graphite rail, light grey slabs, white cards, red for what lives and the primary
   action, the picked icon a white circle — they work over a busy desktop as they do in GEO.
6. **The rail lies where the app wants it** (`--rail left|top|bottom`): standing at the left, or lying at the top
   (the window's three buttons at its start) or at the bottom (the buttons then in the first slab's head).
7. **The menu as an object works**: a pill slab placed absolutely above the others, moving the window when dragged
   (`start_window_move`), as does the rail's head; it may float higher than the slabs' top (8 px from the window's).
8. **Not yet known — a click in a gap.** Clicks posted by a script do not arrive here (no accessibility permission
   for the shell). The spike prints `gap click at x,y` when the window gets one; whether macOS hands a click on the
   nearly invisible background to the window or to the app beneath is to be tried by hand. Same for resizing: the
   window's edge is the invisible margin, 24 px outside the slabs.

## Questions for the design (to grill)

- The appearance setting "Glas": gone, or kept only as a different, non-floating look?
- The layout: what a slab says about itself (minimum, preferred, may fold, may hide, may wrap) and who decides the
  order when room runs out.
- The menu object: where it may stand (above the slabs, inside one, at the window's edge), and what it holds.
- The parts: keys, switches, choices, sliders, fields on light grey slabs and white cards (GEO: white pills on grey,
  black for the selected) — every one designed again, in both appearances, the accent kept for what lives.
- Margin and edge: how much invisible room round the slabs for their shadows, and how the window is resized.
