# The glass look — what it is made of, and how an app takes it on

The look of the family's windows: glass, and parts that move like something alive. It was made for Lirvel's window
(2026-11-13) and lives here as `schimmer::glass`, so Hauch, Lirvel, Glut's window and the Studio wear it the same way.
This paper says what the look is (§1–§3), what an app has to do to wear it (§4), and what cost time to find out (§5).

Everything is Rust on GPUI through `gpui-kit` (pinned in this repository's `Cargo.toml`). No web view, no CSS.

## 1. What GPUI gives, and what it does not

- **Blur only behind the whole window.** `WindowBackgroundAppearance::Blurred` puts macOS's `NSVisualEffectView`
  (material "under window background") behind the window. Nothing can be blurred behind one element. macOS also greys
  and desaturates what shines through; a colourful desktop arrives as a calm grey with a hint of colour.
- **So depth is drawn, not computed.** Each surface is a two-stop gradient of light (brighter at the top), a one-pixel
  edge that catches it, a line of light inside its upper edge (an inset shadow) and a soft shadow under it. Layered —
  ground, pane, card, well, nub — that reads as glass.
- There are linear gradients with two stops, drop and inset box shadows, springs, and a canvas to paint on. There are
  no radial gradients and no noise; a "pool of light" is an element that is nothing but a very blurred box shadow.

## 2. The recipes (`glass/surface.rs`)

`Tone::of(cx)` gives the colours of one frame from the theme and the owner's glass (`Pane`, set by `glass::dress`).
A `Surface` is `top`, `bottom`, `edge`, `shadows`; `surface.on(element)` dresses an element, `surface.paint(..)` a
canvas. "Light" is white at an alpha, "shade" is black on Graphit and the warm ink on Papier.

| Surface | For | Graphit (dark) | Papier (light) |
|---|---|---|---|
| ground | the window | theme ground → 35 % towards black, at the glass's alpha with a floor (0.35 + 0.65·α) | ground +35 % light → ground, floor 0.25 |
| `pane()` | the navigation; radius 20 | light 0.11 → 0.05, edge 0.12, inner light 0.17, shadows 0/18/44 @0.32 and 0/2/6 @0.20 | light 0.72 → 0.46, edge 0.85, inner 0.95, shadows @0.10 / @0.08 |
| `card()` | a group of rows; radius 16 | light 0.10 → 0.05, edge 0.11, inner 0.16, shadow 0/10/28 @0.26 | light 0.66 → 0.42, edge 0.8, inner 0.9 |
| `well()` | track of a switch/choice/slider, a field | shade 0.30 → 0.20, edge light 0.06, inset shade 0/1/3 @0.45 | shade 0.10 → 0.06, inset @0.12 |
| `nub()` | the marker of a chosen option | light 0.22 → 0.12, edge 0.16, inner 0.20, shadow 0/3/10 @0.35 | white 1.0 → 0.88 |
| `key(lift)` | a button | light 0.15 → 0.08 (+0.07/+0.05 under the pointer) | white 0.96 → 0.80 |
| `living(lift)` | the one primary action | accent, lightened 16 % at the top, glow 0/4/12 accent @0.38 | accent deepened 10–20 %, glow @0.28 |
| `thumb(on)` | thumb of a switch, nub of a slider | white 0.80 (off) → 1.0 (on) | white |
| `sheet()` | a menu | the theme's popover colour, **solid**, edge light 0.13, shadow 0/18/40 @0.45 | white → popover, edge shade 0.10 |

Rules that hold everywhere:

- **One height for every control**: `CONTROL_HEIGHT` = 30 px (key, field, choice, menu pill, slider's track). Only
  the primary key is taller (34 px).
- **Orange only where something lives or for the one primary action.** A selection (navigation, choice, menu light)
  is neutral glass. A switch that is on fills with the accent; a slider's bar does not.
- **Quiet text is the ink thinned** (0.72 on Graphit — 0.80 where the glass is set below 55 % —, 0.70 on Papier),
  not the theme's grey: the grey was mixed for a
  solid ground and gets lost on glass. The focus ring is the ink at 0.6.
- **What floats over a page is solid** (a menu's sheet): nothing blurs behind it, so anything under a see-through
  sheet reads through its words.
- **Corners**: pane 20, card 16, a row that can be pointed at 10, controls are pills. gpui-kit's own parts get
  `radius` 13 and `radius_lg` 18 through the theme.
- **The ground has two pools of light** (cool above, warm below). While something lives (Lirvel: a conversation) the
  warm pool becomes the accent, lies along the window's lower edge and breathes (`ground(tone, alive, breath)`).

## 3. The parts

| Part | File | What it is | Built on |
|---|---|---|---|
| `dress(appearance, glass, window, cx)` | `glass/dress.rs` | `theme::apply` plus the theme dressed for glass (see-through fills and edges, softer corners, quiet text, ring, neutral slider bar) | gpui-kit `Theme::update` |
| `ground`, `Tone`, `Surface`, `fade_line`, `mix` | `glass/surface.rs` | the recipes of §2 | — |
| `Spots` / marker | `glass/marker.rs` | the nub that glides to a chosen option like a drop: the edge ahead on a quick spring, the edge behind on a slow one, its stretch capped at 1.8× | canvas, `SpringConfig::step` |
| `Rail`, `RailItem` | `glass/rail.rs` | the navigation: a pane with the app's name, its pages, one page apart at the bottom; `.lead(px)` leaves room for the window's three buttons, `.waiting(index, count, named)` shows what waits on a page — the one accent in the rail | gpui-base `Button` |
| `Switch` | `glass/toggle.rs` | a well that fills with the accent, a capsule thumb that stretches on its way and widens when pressed | gpui-base `Switch`, `spring` |
| `segmented(id, labels, chosen, pick)` | `glass/choice.rs` | a few options in a well, a nub gliding to the chosen one | gpui-base `Button`, marker |
| `picker(id, options, chosen, placeholder, pick)` | `glass/menu.rs` | one choice among many: a pill, and a sheet that unrolls from it; arrow keys, Enter, Escape, a light that glides | `deferred(anchored())`, marker |
| `Button` | `glass/button.rs` | plain key, `.quiet()` (only its word until pointed at), `.primary()`; `.grave()` (it takes something away: the colour of danger), `.icon()`, `.tooltip()`, `.selected()`, `.disabled()` | gpui-base `Button` |
| `TextField`, `TextArea` | `glass/field.rs` | gpui-kit's `Input` and `Textarea` without their own frame, in a well — a pill for one line, corners for several | gpui-kit `Input`, `Textarea` |
| `Slider` | `glass/slider.rs` | a well with a bright nub, a neutral bar | gpui-base slider parts |
| `page`, `card`, `group`, `stack`, `head`, `nest`, `setting_row`, `entry`, `key_bar`, `PickRow` | `glass/sheet.rs` | what a page is made of: cards of rows; a line with its keys at the right (`entry`); a row that is picked to open what hangs under it or to show the keys of what can be done with it (`PickRow`, `key_bar`) | gpui-base `Button` |
| `held_page`, `split`, `PickRow::lit` | `glass/sheet.rs` | a page with a list: the list a card as tall as the page, what is picked in it as cards beside it, each scrolling by itself; the picked row of such a list wears the nub (`.lit()`) | — |
| `look::desk`, `look::shoot` | `look.rs` | a painted desktop to lie behind the glass, and the window drawn into a PNG without a screen (feature `shots`) | gpui `test-support` |

Motion: everything reads `cx.reduce_motion()` (gpui-base sets it from macOS) and is then there at once. Durations
worth keeping: a page comes in 240 ms (opacity and 10 px rise, `ease_out_quint`), a menu comes 170 ms and goes
110 ms, the marker's springs are (stiffness 420, damping 32) ahead and (190, 25) behind, a switch's are 260 ms at
damping 0.72 and 420 ms at 0.95.

## 4. What an app has to do

In this order; each step leaves the app working.

1. **Depend on Schimmer.** `schimmer = { path = "../Schimmer/crates/schimmer" }` in the app's workspace, and
   `gpui-kit` pinned to the version this repository pins. A worktree of the app needs `Schimmer` linked beside it, as
   its other sibling repositories are.
2. **Dress the theme.** Wherever the app calls `schimmer::theme::apply(appearance, glass, window, cx)` — at start, when
   a setting changes, and in the observer of the system's appearance — call `glass::dress(..)` with the same
   arguments instead. It also keeps the glass where every part finds it.
3. **The window's bar.** Open the window with the three buttons inside the navigation's head instead of
   `TitleBar::title_bar_options()`:
   `TitlebarOptions { title: None, appears_transparent: true, traffic_light_position: Some(point(px(28.), px(30.))) }`.
   The position is the top-left of the close button: the rail's edge (12) + its padding (8) + 8, and the head row's
   middle (12 + 8 + 36/2) less half the buttons' height (8).
4. **The shell.** The window's root is `relative`, with these children in this order (Lirvel: `window.rs`,
   `impl Render for LirvelWindow`):
   1. `glass::ground(&tone, alive, breath)` — absolute, fills the window;
   2. a row filling the window: `div().p(12).child(Rail …)` and the page's scroller
      (`div().id(("page", n)).flex_1().h_full().overflow_y_scroll().track_scroll(&scrolls[n])`), which runs from the
      window's top to its bottom. Its child is as tall as the page itself — never `size_full`, or nothing overflows
      and the wheel does nothing;
   3. last, `TitleBar::new()` with transparent `bg` and `border_color` in an absolute div at the top: the bar the
      window is moved by lies over everything, see-through.
   Take the old ground away as before (`schimmer::theme::clear_ground`), and no longer paint
   `glass.surface(theme.background)` yourself.
5. **Pages.** Replace, import by import:

   | Was | Is |
   |---|---|
   | `schimmer::shell::{page, setting_row, segmented}` | `glass::{page, setting_row, segmented}` (same signatures) |
   | `gpui_kit::component::switch::Switch` | `glass::Switch` (`.checked`, `.on_click`, `.disabled`, `.named(label)`) |
   | `gpui_kit::component::button::Button` | `glass::Button`: drop `.small()` and `.outline()`, `.ghost()` → `.quiet()` |
   | `Input::new(&state)` | `glass::TextField::new(&state)` |
   | `Slider::new(&state)` | `glass::Slider::new(&state)` |
   | `Select` | `glass::picker(..)` over the app's own `Vec` of options |
   | a frame with `border_1` round a page's view | cards on the ground: `glass::card(..)` / `group(..)` |
   | text links at a row's end ("edit", "delete", …) | one or two plain keys through `glass::entry(main, keys)`; more than two: a `PickRow` that shows them in a `key_bar` when picked, the grave one apart |
   | rows with a line under each | `glass::group(title, rows, cx)`, or `card(stack().child(row)…, cx)` |
   | a list hanging under a row (`pl_4`) | `glass::nest(cx)` |

   A page of rows is as tall as its cards and lets the window scroll it (no `size_full`, no scroller of its own,
   `max_w` 820); only a page whose head must stay (tabs over a list) is held to the window's height by the shell
   (Lirvel: `held` in `window.rs`) and scrolls its lists in a scroller of its own.
   A page with a list and what is picked in it (Hauch's voices, workshop, lab, edit bay) is such a held page:
   `glass::held_page(title, lead, view, cx)` in the shell, and the view renders `glass::split(id, list, detail)`.
   The list's rows are `PickRow::new(id).lit().picked(..)`; what is picked is a column of cards (`max_w` about 780
   for text, none for an editor). Such a window needs room for three columns: Hauch's smallest is 940 px wide.
   Give every switch and slider `.named(..)`: they show no text of their own.
6. **Look at it.** `lirvel look --page … [--light] [--solid | --glass 40]` and `hauch look --page …` show the window
   with samples and read nothing of the owner's; with `--features shots` and `--desk --shot FILE.png` they draw a
   page into a picture without a screen. Every app wants the same three things: a sample mode behind one
   `sample::on()` switch; its home named as a fresh folder of its own before anything reads it (Hauch:
   `cli::keep_samples_apart`, which sets `HAUCH_HOME` and `VOICE_HOME`); and a feature `shots = ["schimmer/shots"]`
   for `schimmer::look::shoot(window, path, cx)`, with `schimmer::look::desk(dark)` as the first child of the
   window's root. They are what made this look checkable page by page, light and dark, at 40 % and 100 % glass,
   at the smallest window. Set the sight before the first frame (inside the window's `cx.new`), or the
   navigation's mark is caught gliding in the picture.

## 5. What cost time (pitfalls)

- **`Hsla::blend` keeps the alpha of the colour it is called on.** Blending a living colour onto a transparent one
  gives a transparent one. To go from one translucent colour to another, mix all four channels (`glass::mix`). This
  hid the "living" ground for a whole round.
- **A window out of sight gets no frames.** macOS stops GPUI's display link for a covered or locked window, so an
  animation started there stays at its first frame. Never start from invisible (opacity 0) in a way that only a later
  frame repairs: draw the rest state plainly (`.when(arrived < 1.0, …)`), and take pictures of a page as it stands.
- **Real screenshots need an unlocked screen** (`screencapture -l <window id>` fails with "could not create image
  from window" while it is locked); the headless picture (`Window::render_to_image`, gpui's `test-support`) does not,
  but shows neither the system's blur nor the three buttons. Check those two on a real capture.
- **A control must keep its click.** gpui-kit's own button stops a click from going on; a part built on gpui-base's
  button does not. The glass's key, switch, choice, row, rail and menu therefore each call `cx.stop_propagation()` in
  their click — without it the key to the details on Lirvel's stage also clicked her face under it and began a
  conversation (`a_click_on_a_key_of_her_stage_is_no_click_on_her`). A new part needs the same line.
- **A click reaches every element under the pointer**, not only the topmost: an overlay that closes on a click
  beside its content must `cx.stop_propagation()` in each of its own keys, or the key closes it too.
  `on_mouse_down_out` of a menu fires for a click on its own trigger as well — leave that one to the trigger.
- **`overflow_hidden` does not clip to rounded corners.** Round the image itself (`img(..).rounded(..)`).
- **An `img` needs both sides given** to keep a picture's shape in a box of one's own choosing; with only maxima it
  takes the picture's own size. For a JPEG the size is read from its frame header (Lirvel's `photo::jpeg_size`).
- **`use super::*` in a test module of a file that has `use gpui_kit::*`** pulls gpui-kit's `test` macro over
  `#[test]` ("recursion limit reached while expanding `#[test]`"). Import by name in tests.
- **No fade where a page scrolls under the bar.** A gradient of the ground's colour laid over the page area tints
  that area a second time: on real blur it showed as a box beside the navigation. Content simply leaves at the
  window's edge.
- **Text in gpui-kit's own parts follows the theme**: making `muted_foreground` the thinned ink also brightens the
  placeholders of fields. There is no separate colour for them yet.
- **A scroller scrolls only what is taller than itself.** A wrapper of the window's height round a page (added for
  the page's fade-in) left nothing to scroll, and pictures taken in tall windows did not show it. Keep a test that
  asks the page's `ScrollHandle` for its `max_offset()` (`a_page_longer_than_its_window_scrolls`).
- **The marker is painted, not laid out**: options note where they stand in `prepaint` (`Spots::note`), the marker
  paints after that in the same frame, so it never lags a layout that moved. At rest it follows the layout at once;
  only a change of the chosen option sets it gliding.
