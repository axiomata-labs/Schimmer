# What GPUI gives, how a page is looked at, and what cost time

What was found out while building the family's look on GPUI through `gpui-kit` (pinned in this repository's
`Cargo.toml`) — first for the whole-window glass of 2026-11-13, then for the slabs (`docs/slabs-spike.md`). The look
itself and its order of work: [`docs/plans/library.md`](plans/library.md). Everything is Rust; no web view, no CSS.

## 1. What GPUI gives, and what it does not

- **Blur only behind the whole window.** `WindowBackgroundAppearance::Blurred` puts macOS's `NSVisualEffectView`
  (material "under window background") behind the window; GPUI blurs nothing behind one element. The shell masks
  that view to the slabs itself (`shell/native.rs`, spike finding 3). macOS also greys and desaturates what shines
  through; a colourful desktop arrives as a calm grey with a hint of colour.
- **Depth is drawn, not computed.** A surface is a two-stop gradient of light, a one-pixel edge, an inset line of
  light and a soft shadow under it.
- There are linear gradients with two stops, drop and inset box shadows, springs, and a canvas to paint on. There are
  no radial gradients and no noise; a "pool of light" is an element that is nothing but a very blurred box shadow.
- **A field of several lines that sends on Enter** is gpui-base's own: `TextareaState::submit_on_enter(true)` (hidden
  from its docs in 0.12, but public) lets Enter send and ⇧Enter break the line, and `auto_grow(min, max)` grows it
  with its words; `ChatInput::state` makes such a state. GPUI marks nothing live by itself: gpui-component's
  `LiveRegion` writes AccessKit's `live` on its own node, so a screen reader hears it (`ChatLog::announce`).
  `Role::Alert` alone is said by nobody on macOS, where only what is live is announced: a toast's words are such a
  region, in the window at hand only — each window shows the toasts, and they would be said once for each.
- **A list lit from a field beside it is said, not marked.** GPUI honours `aria_active_descendant` only inside the
  element that has the focus; the field's suggestions hang beside it, so what is lit goes through a `LiveRegion`.
- **What an app finds is always for something asked a moment ago**: it is told after the field has changed, answers for
  the next frame, or after a search. A key pressed meanwhile must not take a row of the old list, so the app says what
  its rows were found for (`ChatInput::suggestions`), and Enter and ⇥ take only what was found for the word as it
  stands.
- **A scroll area follows its end** with `ScrollHandle::scroll_to_bottom`, applied in the same frame's layout. Whether
  the reader stands at the end is read at render from the offset as the reader left it and the end as last laid out,
  so a reader who scrolled away is never pulled back (`ScrollArea::follow_end`).
- **A screen reader hears no plain string.** GPUI tells AccessKit only of an element with an id *and* a role; a
  `&str` or `SharedString` given as a child is drawn, never read. A key named only by the word on it is "button" to
  VoiceOver. A part names itself (`accessibility_label`, `aria_label`) or draws its words with `parts::words(id,
  text)`, GPUI's `Text`, read as a label; a key, a cell or an option is then named by the words under it. An app does
  the same for its own words in a table's cell or a list's row (`docs/accessibility.md`).
- **The tree is built only while something asks for it**: in a window once an assistive technology has asked it, in a
  test once `VisualTestContext::simulate_accessibility_activation` has; `Window::debug_a11y_tree_json` then gives the
  last frame's. `look::listen` asks the window as VoiceOver does (`accessibilityChildren` on the content view) and
  writes the tree as JSON; `tools/a11y/` runs it over every state of the catalog.
- **A text with links is read as drawn, and its links not at all.** GPUI's `InteractiveText` is a label that says the
  very letters it draws — with the signs without a width that say where a line may break (`parts/breaks.rs`) — and
  tells nothing of its links. `LinkedWords` says the words as they were written, and `heard_links`
  (`parts/markdown.rs`) lays a link's node over each, unseen, once the text beside it is laid out. Since 2026-12-26.
- **Two nodes with one id end a debug build.** GPUI panics on a duplicate accessibility id in a debug build ("Duplicate
  a11y node id"), and only while the tree is built — with VoiceOver on. An id is scoped by the ids above it: words
  under an element without an id need an id of their own that differs from their siblings' (a form's fields side by
  side, two setting rows), e.g. `(field_id, "label")`.
- **The framework's focus ring is not seen on a ground that is dark in both looks.** It wears the look's own ink,
  which in Papier is dark: over the light box it was gone (2026-12-26). `KeyedRing::keyed_ring_on_dark` draws one in
  the rail's ink there. The rail in Papier still wears the framework's, faint on its dark ground.
- **GPUI reads none of the system's settings for access.** `App::reduce_motion` stays `false` unless someone sets it;
  macOS's reduced motion, more contrast and less transparency, GNOME's animations and high contrast reach no app by
  themselves. The shell reads them (`shell/needs.rs`) when it is dressed and every three seconds after. GNOME's text
  scaling comes as `App::text_scale_factor` and is applied to nothing: the shell sets the window's rem by it.
- **Words in a row break only in a box that may shrink.** A flex item is at least as wide as its longest line, so a
  sentence beside a sign or a label runs out of the room: the words need `div().min_w_0()` round them.
- **Nothing fades a row at its edge.** GPUI has no mask with a gradient, and a part does not know its ground — over
  glass a shade would show. `parts/edge.rs` dims each item by where it stands, one frame after the row was laid out.
- **The rem is set anew in every frame.** gpui-component's root sets each window's rem from the theme's font size as it
  draws, so a rem set once is gone in the next frame: the shell sets it in its own render, after the root. A test
  window without the shell draws at GPUI's 16 px, not the look's 14, and every `grown` length 8/7 as large; a test
  that measures one sets the theme's size first (`parts::words_at_own_size`). Pixels a part counts with — a long
  list's rows, a drag's steps — are `grown_px`, measured from the rem now, never the constant alone.
- **A number field keeps the point unless told.** gpui-base's `NumberInput` reads its text with Rust's `parse::<f64>`
  and writes a step with `format!`, and has no place to write it otherwise: Schimmer's `NumberField` shows "1.5" in
  German too. With `regional` it steps the text itself and takes the state's mask off; two things stay with gpui-base
  and are lost there: − is not dimmed at the least, and a screen reader is told the text, not a number. An app reading
  what someone typed reads it with `formats::current().parse_number`. gpui-component's
  own words (a field's menu: Cut, Copy, Paste) have no German yet; `lang::set` sets its locale, so they follow once it
  has.

## 2. Looking at a page without a screen

`lirvel look --page … [--light] [--solid | --glass 40]` and `hauch look --page …` show the window with samples and
read nothing of the owner's; with `--features shots` and `--desk --shot FILE.png` they draw a page into a picture
without a screen. Every app wants the same three things: a sample mode behind one `sample::on()` switch; its home
named as a fresh folder of its own before anything reads it (Hauch: `cli::keep_samples_apart`, which sets
`HAUCH_HOME` and `VOICE_HOME`); and a feature `shots = ["schimmer/shots"]` for `schimmer::look::shoot(window, path,
cx)`, with `schimmer::look::desk(dark)` as the first child of the window's root. Set the sight before the first frame
(inside the window's `cx.new`), or a gliding marker is caught on its way in the picture.

`schimmer::look::render(assets, open, path)` draws a picture without opening a window at all (the catalog's
`--shot`): GPUI's `HeadlessAppContext` on its test platform, with the system's text and its off-screen renderer —
Metal on macOS, wgpu on Linux, none on Windows. Nothing shows and nothing takes the focus; the clock is the test
clock and what moves is there at once (less motion), so the same page gives the same picture on every run. An app's
`open` does what its start does — dresses, sets its state — and gives back the task of `window::open`, which `render`
waits for: since gpui 0.3.16 a window opens on the app's next turn, never at once. `render_scaled` also takes
how many pixels of the picture go to one of the window: 2 for a page on the web, sharp on a dense screen. CI takes the
README's pictures so on macOS and compares them with `docs/images` (`tools/pictures/take.sh --check`, the job
"Pictures"): a part that changed its look fails there until its pictures are taken anew; the differences, drawn in
red, are kept as the run's artifact.

## 3. What cost time

- **`Hsla::blend` keeps the alpha of the colour it is called on.** Blending a living colour onto a transparent one
  gives a transparent one. To go from one translucent colour to another, mix all four channels (`mix` in
  `parts/mod.rs`).
- **A window out of sight gets no frames.** macOS stops GPUI's display link for a covered or locked window, so an
  animation started there stays at its first frame. Never start from invisible (opacity 0) in a way that only a later
  frame repairs: draw the rest state plainly, and take pictures of a page as it stands.
- **Real screenshots need an unlocked screen** (`screencapture -l <window id>` fails with "could not create image
  from window" while it is locked); the headless picture (`Window::render_to_image`, gpui's `test-support`) does not,
  but shows neither the system's blur nor the three buttons. Check those two on a real capture.
- **A control must keep its click.** A part built on gpui-base's button does not stop a click from going on, so every
  part calls `cx.stop_propagation()` in its click — without it a key on Lirvel's stage also clicked her face under it
  and began a conversation (Lirvel: `a_click_on_a_key_of_her_stage_is_no_click_on_her`). A new part needs that line.
- **A click reaches every element under the pointer**, not only the topmost: an overlay that closes on a click
  beside its content must `cx.stop_propagation()` in each of its own keys, or the key closes it too.
  `on_mouse_down_out` of a menu fires for a click on its own trigger as well — leave that one to the trigger.
- **`overflow_hidden` does not clip to rounded corners.** Round the image itself (`img(..).rounded(..)`). An app's
  element of its own (a video frame) cannot be rounded so: the media player's surface is square.
- **An `img` needs both sides given** to keep a picture's shape in a box of one's own choosing; with only maxima it
  takes the picture's own size. For a JPEG the size is read from its frame header (Lirvel's `photo::jpeg_size`).
- **`use super::*` in a test module of a file that has `use gpui_kit::*`** pulls gpui-kit's `test` macro over
  `#[test]` ("recursion limit reached while expanding `#[test]`"). Import by name in tests.
- **No fade where a page scrolls under a bar.** A gradient of the ground's colour laid over the page tints that area
  a second time; on real blur it showed as a box. Content simply leaves at the edge.
- **Text in gpui-kit's own parts follows the theme**: making `muted_foreground` the thinned ink also brightens the
  placeholders of fields (`shell/dress.rs`). There is no separate colour for them yet.
- **A scroller scrolls only what is taller than itself.** A wrapper of the window's height round a page left nothing
  to scroll, and pictures taken in tall windows did not show it. Keep a test that asks the page's `ScrollHandle` for
  its `max_offset()` (Lirvel: `a_page_longer_than_its_window_scrolls`).
- **A marker is painted, not laid out**: options note where they stand in `prepaint` (`Spots::note`), the marker
  paints after that in the same frame, so it never lags a layout that moved. At rest it follows the layout at once;
  only a change of the chosen option sets it gliding (`parts/marker.rs`).
- **gpui-kit embeds only its default icons** (`gpui-kit-assets/default-icons.txt`, about a hundred). Any other
  `IconName` — `Bold`, `Italic`, `Command`, `Image` — draws nothing until the app embeds it:
  `gpui_kit::assets::icon_assets!(ExtraIcons, [Bold, ...])` and an `AssetSource` that asks it before `Assets` (the
  gallery's `GalleryAssets`). A part of Schimmer uses default icons only, or says which one an app must add — the
  media player's mute key needs `Volume2` and `VolumeX`, a shelf's signs for what waits and what rests (`ShelfMark`)
  `CircleQuestionMark` and `Repeat`.
- **Bound actions run before key listeners.** gpui-kit's input takes Enter and Escape as actions — and sends them on
  to a form or a dialog around it — before a part's `on_key_down` sees them. A part that must answer them first takes
  them in a keystroke interceptor (`parts/intercept.rs`).
- **A terminal takes text as text.** Its keys (Enter, Tab, Esc, ⌃C) are taken in the interceptor, but a key that
  types a character is left to the system's input (`EntityInputHandler`): only so does a dead key (´ then e) give é
  and an input method compose. Taking every key in the interceptor would break both. A test window hands a key it
  did not dispatch to the input handler as its `key_char` (`simulate_input`).
- **A key or a link answers when the key comes up.** In a test window `simulate_keystrokes("enter")` reaches a
  gpui-base button only half; send the key down and up (`press` in `parts/keys.rs`).
- **`uniform_list` lays each row out on its own**, as a root. A row's `w_full()` works (the list hands it the width),
  but a measurement taken by a canvas in the same frame comes after the rows are made: read it when the row is made,
  not when the list is set up (`parts/structure.rs`).
- **`on_mouse_move` only reaches an element under the pointer.** A drag on a thin track ends when the pointer slips
  off it. Follow it window-wide while the button is held: `window.on_mouse_event` in a canvas's paint, in the
  capture phase (`parts/color.rs`, `shell/mod.rs`).
- **A `FocusHandle` from `cx.focus_handle()` is no stop for the Tab key** until `.tab_stop(true)`: a part that is
  meant to be reached by Tab says so where it tracks the focus.
- **Highlights of a `StyledText` must not overlap**: one look per stretch of words, the looks of the stretches around
  it merged in (`parts/markdown.rs`).
- **macOS hands a click on a fully clear part of a window to the window under it.** The margin round the slabs is
  clear; where a slab's shadow reaches into it, it takes clicks, elsewhere not — with the drawers' key at the right,
  the slabs move left and their shadow no longer reaches the right edge, which then could not be taken hold of. The
  grips have a ground that is not seen but not clear either (`Palette::grip_ground`).
- **`self_start()` keeps a part from stretching across a column, and lifts it to the top of a row.** A part that is
  as wide as itself wraps itself instead (`parts::own_width`): the wrapper stretches, the part does not, and in a row
  it stays centred with its neighbours.
- **A key goes on to the parents of what has the focus.** A button answers Enter when the key comes up, but its
  key-down still bubbles; a field's typed keys too. A part with a key listener round focusable children — a grid
  round its heads and its cell's field — answers only while it has the focus itself (`parts/datagrid.rs`).
- **A key binding without a context counts as the deepest.** GPUI ranks bindings by the depth of their context and,
  at the same depth, the later one first — and one without a context stands with the deepest. The app's ⌘Z bound so
  would win over a text field's own. It is bound in the shell's context instead — on the way only where the focus
  is inside the shell, so an app gives the shell its focus (`Shell::track_focus`) (`undo.rs`).
- **`use super::*` in a test module brings gpui-kit's `test` along.** A module that glob-imports `gpui_kit::*` has
  its attribute macro `test` in scope; a test module that glob-imports that module and writes `#[test]` gets
  gpui-kit's, which then recurses until the compiler gives up. Name what the tests use instead (`window.rs`).
- **The system's file dialogs answer later, and the test platform answers when told.** `prompt_for_paths` and
  `prompt_for_new_path` give a channel; a test answers with `simulate_path_prompt_response` or
  `simulate_new_path_selection` and then runs until parked (`files.rs`).
- **`KeyBinding::new` does not read `secondary`.** Only `KeyBinding::load` does (it parses for the system it runs
  on); a binding made with `new` and "secondary-0" fails at start. Bind with `load` (`menus.rs`), or choose `cmd`
  or `ctrl` by `cfg!(target_os = "macos")` (`shell::bind_keys`, `undo.rs`).
- **What the focus answers can be asked only once a frame has been shown.** `Window::is_action_available` and
  `available_actions` read the frame shown last; before the window's first, there is none and GPUI panics. The
  drawn menu bar counts every entry as usable until then and draws again after the first frame (`menus.rs`).
- **A key clicks as its key comes up.** gpui-base's button answers Enter and Space on key-up; `simulate_keystrokes`
  sends only key-down. A test that presses a key sends `KeyDownEvent` and `KeyUpEvent` itself (`menus.rs`).
- **On Linux, gpui-kit frames every window whose frame is the app's.** With client-side decorations (asked for by
  `window::Opening` on Linux, and the only kind GNOME gives), gpui-component's root wraps the window in its own
  frame: a 20 px band for a shadow and for resizing, told to the compositor as the client inset every frame, and a
  1 px line inside it, coloured by the theme's `window_border` since 0.12 (the shell makes it see-through,
  `shell/dress.rs`; its room is still kept). The shell and every overlay stand inside it (`shell::room`); a client
  inset of the shell's own would fight it each frame.
- **gpui-base's groups answer the keyboard themselves since gpui-kit 0.12.** Its `Tabs` gives each `Tab` a focus of
  its own and moves it with the arrows without choosing; its `RadioGroup` wraps round at the ends and takes the cross
  arrows too. Schimmer's groups keep their own roving stop and choose with the arrows, stopping at the ends: the tabs
  stand in a plain tab list (`Role::TabList`), the radios stop every plain arrow (`parts::plain_arrow`). Tests in
  `parts/keys.rs`.
- **`render_to_image` is not there on Linux.** A picture of a page (`look::shoot`) is taken on macOS; on Linux the
  compositor takes it (`tools/linux/look.sh`, Weston's screenshooter).
- **Looking at Linux without a screen: Weston nested in Xvfb.** Vulkan on the CPU (llvmpipe) shows nothing in Xvfb
  — not GPUI, not `vkcube` —, Weston headless offers no seat and GPUI stops ("does not provide wl_seat"), Weston's
  Xwayland frames an X11 window itself and shows it empty too. Weston with its X11 backend inside Xvfb shows a
  Wayland client as it is (`tools/linux/`). X11 itself is not looked at that way.
- **Tests that press ⌘ press Super on Linux.** A test writes `secondary-…` where a part answers the system's own
  modifier (`Modifiers::secondary`), and expects the binding of the system it runs on (`parts/keys.rs`).
- **On Windows the system asks where the window's parts are.** `start_window_move` and `start_window_resize` do
  nothing there: Windows asks, for every pointer position, whether it is the title bar or a key of the window
  (`WindowControlArea`). The shell lays a ground under everything that says "title bar" — the gaps —, and every
  surface over it (slab, rail, float, the window's keys) keeps the pointer from it (`occlude`): GPUI answers with
  the first area under the pointer in the order they were drawn, not the topmost. So Windows moves the window by a
  gap, maximises on a double click, opens its menu on a right click and shows its snap layouts over the maximise
  key itself; the shell must not answer those presses too, or the system's answer is skipped (a press GPUI handles
  is no press of the system's). A seam keeps the pointer too: in a title bar its drag would end where the pointer
  leaves the window. The rail's head is a title bar as well; the rest of the rail and a slab that `moves_window` do
  not move a window on Windows. The window's keys answer a screen reader's and the keyboard's press themselves,
  where the system never sees one: closed so, the window asks `Shell::on_close_request`, not the system's
  `on_window_should_close` — an app tells both. Maximise from the keyboard cannot restore there (GPUI's `zoom`
  only maximises).
- **Windows resizes the window at its own edge.** Without the system's title bar GPUI answers the few pixels of
  the top edge itself (as `HTTOP`) and Windows keeps the others; the shell lays no grips there (`shell/mod.rs`).
- **Checking Windows from a Mac:** `rustup target add x86_64-pc-windows-msvc` and `rustup component add clippy`
  for the stable toolchain, then `cargo clippy --target x86_64-pc-windows-msvc` with rustup's toolchain first on
  the `PATH` and `llvm-rc` (Homebrew's `llvm`) on it: GPUI's build script embeds a manifest. Nothing runs that way;
  how a window looks and answers on Windows is seen only on Windows (2026-12-02).
- **A dead key never reaches `on_key` on macOS.** It has no `key_char`, so GPUI hands it to the system's input
  context first, which marks it (`replace_and_mark_text_in_range`); there is no public way to make AppKit drop it.
  The editor's `compose(false)` tells it at once as text and lets the next printable key go to the system too, which
  ends the dead key and gives that key back as text (`parts/editor/input.rs`). Read from GPUI's sources
  (gpui-fast-macos 0.1.20, `window.rs`), not yet typed on a German keyboard (2026-12-03).
- **A label cut short inside a key loses Ü's dots.** gpui-kit's `base::Button` sets `line_height(relative(1.))` so a
  key's height is its padding alone; a child that is cut with an ellipsis (`truncate`, which clips) inherits that,
  and Inter's ascent and descent need 1.21 of the font size: the dots over a capital and the tail of a "g" are cut
  off. Such a label takes `line_height(relative(LABEL_LINE))` (`parts/mod.rs`); the test
  `a_rail_page_keeps_room_for_the_dots_over_its_capital` measures a rail page "Überblick" (seen in Lohe's rail,
  2026-12-05).
- **A window kept in its zoomed size must not open as `WindowBounds::Maximized` on macOS.** GPUI calls `zoom()`, which
  only toggles: a window that already has the zoomed size shrinks (measured in Lohe, 2026-12-16: 5120 × 2069 →
  5100 × 2049). And macOS never reports a zoomed window as `Maximized`. `Windowed` with the kept size stays the same
  over several starts (`window/place.rs`).
- **On macOS a window's place counts from the corner of its own screen**, and `PlatformDisplay::bounds` starts at zero
  for every screen. With two screens a place is ambiguous without the screen's UUID; `WindowOptions::display_id` says
  which one `window_bounds` is meant for.
- **A dialog's dimming left the floats bright where they reach into the window's margin.** Every scrim dims the
  window inside its 16 px margin, since over the margin it would draw the window's frame onto the desktop. But a
  float over a slab stands across the slab's edge, half in the margin: there it stayed white over a dimmed page, and
  looked as if it lay over the dimming (seen in Lohe, 2026-12-18; measured, the part inside was dimmed all along).
  The shell notes where its floats stand each frame, and every scrim dims what of them lies outside its room as well
  (`shell/veil.rs`). Look at such a picture by its pixels (`magick … -format "%[pixel:p{x,y}]"`), not by eye.
- **An element laid out as a root of its own (`layout_as_root`) cut off a card's last line.** Given more room than the
  card's `max_w`, GPUI measured its wrapped words at the room, not at the card's width, and the card came out a line
  too short. Laid out in its parent's node — absolute, its right and bottom `Edges::auto()` (not `Edges::default()`,
  whose zero pins all four sides) —, it measures right (`parts/editor/beside.rs`, 2026-12-18).
- **A tooltip GPUI was waiting to show comes over a menu opened meanwhile.** A press takes away only a tooltip that is
  shown; for one still waited for, GPUI asks at the end of its wait whether the pointer is within the element's
  bounds, not what lies on top. So `Tip` draws nothing while a menu is open in its window (`menu::menu_open`; seen in
  Glut, 2026-12-22). A tooltip an app draws itself, without `Tip`, still comes.
- **What is kept by an id is lost where another part draws it.** A `RenderOnce` part puts its type's name into the
  path GPUI keeps state under, so a key drawn once by `CodeView` and once by the part round it has two focuses, though
  its id is the same: pressed, it lost the focus as the code gave way to a picture. The outer part calls the inner
  one's `RenderOnce::render` itself instead of holding it as a child (`parts/code_picture.rs`).
- **Words in a flex row do not wrap in a tooltip without `min_w_0`.** GPUI lays a tooltip out at its least width, and
  the least width of words is their whole line: past the sheet's `max_w` they ran out of it (`parts/tip.rs`).
- **A scroller counts an absolute child too, and adds its padding to it.** The marker under a menu's light filled the
  list (`inset_0`), so a list that fit could be scrolled by twice its padding, and GPUI had no reason to take an offset
  back. Brought into view in the first frame, while the sheet had hardly a height, the first item was set to the very
  edge and stayed there: no room above, twice the room below (seen in Lohe, 2026-12-22). The marker takes no room now
  (`parts/marker.rs`), and a menu's list has its whole height from the first frame, the sheet unrolling over it.
- **`scroll_to_item` shows a row, not the room beside it.** GPUI brings a child's own bounds into view, and a scroller's
  padding lies outside them: the light back on the first row of a long list left it at the very edge, 5 px short of the
  top, and the last one short of the end. The list's first and last child carry that room inside them now
  (`overlay::roomed`), and the scroller pads only its sides.
- **A font given to GPUI from memory is no fallback on macOS, and a font without an "m" is not loaded at all.** A
  prompt's symbols (powerlevel10k, Nerd Fonts) showed as boxes in the terminal. `Font::fallbacks` names a family that
  Core Text looks up among the installed fonts only (`gpui-pre-apple` 0.3.16, `open_type.rs`; `gpui-fast` finds the
  app's own), and "Symbols Nerd Font Mono" has no letters, so macOS and Linux skip it ("has no 'm' character"). The
  terminal sets each symbol alone at its column anyway: it names the symbols' face itself, a patched JetBrains Mono,
  scaled to the cell (`parts/terminal/draw.rs`). A Mac with a Nerd Font installed hides the fault: rename the family
  in a copy of the file to see which one is drawn.
- **A size of the words set below an element (`Window::with_rem_size`) holds only while that element is drawn.** Three
  things stand outside it (`parts/reading.rs`). A handler runs between frames and sees the window's own size: what it
  measures by is measured while drawing and taken along. What is `deferred` keeps the size of the place it was asked
  for, so a menu out of larger content came out larger too, but nothing else that stood round it: `Reading` finds what
  holds as it is laid out, and keeps it for painting. And while GPUI paints what was deferred it knows no typeface at
  all — read `text_style` in `prepaint`.
- **What is dragged is drawn beside the window's root, as a tooltip is**: the root's typeface does not reach it, and it
  came out in the system's (2026-12-24, tabs, a tree's rows and cards on a board too). `parts::beside_root` gives it.
- **The system names more typefaces than GPUI can load.** On a Mac 49 of 205 families have no "m" — Arabic, Hebrew,
  signs —, and choosing one silently gives Helvetica. `TextSystem::resolve_font` does not say so; the font its id
  belongs to (`get_font_for_id`) does. It panics where none of GPUI's own fallbacks is installed. Trying all of them
  takes 0.1 to 0.4 s and 5 MB, so it is done once, beside the app (`font::families`, 2026-12-23). GPUI writes a warning
  to the log for each it cannot load.
- **A `cx.notify()` made while the window is drawn is dropped.** GPUI marks the view but asks for no new frame, except
  in the first one, where the state is still new to the window — so a test that opens a window at the size it checks
  sees nothing wrong. A part that measures itself in a `canvas` and is laid out by it asks with `parts::draw_again`,
  which waits until the frame is done; its test changes the size after the first frame.
- **Two highlights over the same letters: which one wins is chance.** `combine_highlights` merges what overlaps in the
  order of a hash set, so a mark over coloured code had now the code's colour, now its own. `parts/sought.rs` lays its
  marks over the other looks itself (`Hits::over`), and every stretch of text has one look when GPUI gets it.
- **After a key press nothing is hovered until the pointer moves, and a file dragged in does not count as moving.**
  `Hitbox::is_hovered` answers no after a key, so a file dropped on a field just typed in went nowhere.
  `drop.rs::sees_files_after_keys` sends the pointer's place again once a drag comes in. A test that drops a file
  without a key press before it sees nothing wrong.
- **Where a line breaks is the text's to say, with signs of no width.** GPUI breaks after a hyphen and does not break
  before a slash, so `--flag` was torn in two. `parts/breaks.rs` puts U+2060 where no break may be and U+200B where one
  may; both take three bytes, so every range into the text is moved along (`Breaks::range`). In the test text system
  every sign has a letter's width, these two as well: a test's widths must leave room for them.
- **GPUI's `list` forgets every height when its width changes, the first frame included.** Hints given before are gone
  too, so its scrollbar counts only what was laid out since. After it was laid out, `with_uniform_item_height` on a
  clone (the state is shared) gives every other item a height again; it also turns the measured ones into guessed ones,
  so ask `bounds_for_item` first. The state is on loan while items are laid out: a closure that draws one must not touch
  it — `window.defer`, or a canvas after the list.
- **A `list` aligned to the bottom follows its end as long as it has no anchor.** `logical_scroll_top().item_ix` is
  then the count of its items, `bounds_for_item` gives nothing, and `scroll_by` counts from the wrong place: use
  `set_offset`. Heights of entries out of sight are kept and may be stale, `remeasure_items` names those that changed.
- **`scroll_to_reveal_item` goes by the heights known, and those of a row never drawn are guesses.** A row that carries
  something new stands half out of sight. `parts/diff.rs` looks again after each frame until the row is in sight, a few
  frames at most (`Held::reaches`).
- **Letters times the width of one is not how wide a line of code is.** A Chinese letter or an emoji comes from another
  typeface and is wider, and in tests every letter is as wide as every other, so no test shows it. A place in a line
  is asked of its layout once it is drawn (`TextLayout::position_for_index`, `Held::reaches_within`), and the widest
  line grows with what was laid out (`Held::widens`). Look at a picture with such letters.
- **gpui-base's text selection ends when a part that holds one of its ends is drawn no more.** In a list that draws only
  what is in sight, the beginning of a choice is gone after a few turns of the wheel. `parts/selecting.rs` hands a whole
  conversation in as one participant and keeps the places itself: the entry, the piece of text and the letter in one
  number (`key_of`). ⌘C goes where the focus is, so the area takes the focus once something is chosen in it.
  What a choice jumps over was never drawn: its entries are asked for their layout once (`request_layout`), not laid
  out, and say their words. ⌘A over 5,000 messages of Markdown took 0.23 s once (2026-12-23, release), a frame after
  that 0.4 ms, as without a choice.
- **A slab keeps every press, so what listens at the window's root never hears one.** gpui-base's text selection begins
  there: in a test without a shell text was chosen, in an app nothing was. An area whose text can be chosen says so while
  the press is on its way (`shell::press_on_text`), and every surface with an app's content on it — a slab, a float, a
  dialog, a sheet — asks before it keeps one (`shell::keeps_press`). Test a part that listens above itself inside a
  `Shell`.
- **A press gives the focus to the innermost part first.** A row that asks for the focus to stay where it is
  (`window.prevent_default()` in its own `on_mouse_down`) is heard after the key in it, which has taken the focus by
  then. Ask while the press is on its way down: `capture_any_mouse_down` on what holds both (`parts/shelf.rs`). Any
  button gives the focus, the right one too.
- **Enter clicks as it is let go.** `simulate_keystrokes("enter")` only presses it: a part with `on_click` alone needs a
  `KeyUpEvent` after it in a test, one with `on_key_down` does not.
- **A live region says the same words only once.** Platforms announce a change: "Undo" twice in a row is heard once. Say
  something with it that differs — how many are left (`parts/markup/hand.rs`).
- **What lies over the page hands the focus to something that is gone.** A dialog that asks over a sheet had the focus
  from the sheet; closing with it, it would give it back into what is going. A room to draw in that opens as a light
  box closes, a finder over a popover that closes once the focus has left it: each would remember a focus that is gone
  by the time it closes — `window.focused()` still names it, and no key reaches anything (found by Glut in 0.6.0).
  Whatever takes the focus over the page keeps where it was in a `Back` (`parts/back.rs`): what closes leads every way
  back that ends in it on to its own. Its tests open every kind over and in place of every other: a new one joins them.
- **`contains_focused` asks the frame drawn last.** Under reduced motion an overlay is gone from the very frame it
  closes in, so asked after it, it holds nothing any more, and the focus stays where nothing is. Ask while the frame
  is being made, when the one before still counts (`parts/popover.rs`).
- **`grid_cols_max_content` makes columns as wide as their content and no wider.** It is `minmax(0, max-content)`: where
  room is short, the columns grow evenly until each has what it needs, so the short ones keep theirs and the long ones
  share the rest — but nothing takes up what is left over, and a line on the cells' edges ends with the last column. A
  line across the whole grid is a child of its own, `absolute` with a `row_start` and no column (`parts/markdown.rs`).
- **GPUI fills a path by the even-odd rule unless told otherwise.** A line that crosses itself, stroked to an outline,
  then has holes where it crosses: `PathBuilder::fill()` with `FillRule::NonZero` (`parts/markup/sight.rs`).
- **What is to look the same in a window and in a picture is one outline painted twice.** GPUI's strokes and letters
  and those of another painter differ. `parts/markup/outline.rs` makes the outlines of lines and letters once, with
  tiny-skia and usvg — in the build already, through GPUI's drawings —, and both fill them. Compared at one pixel to a
  pixel (2026-12-27, macOS): only the smoothed edges differ, 0.5 of 255 on average. A line of 3,000 places costs a
  frame about 1 ms while it is drawn (release), nothing once it stands.
