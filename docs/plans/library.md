# Schimmer as a UI library — slabs floating over the desktop

Grilled with the owner on 2026-11-19, after the spike (`docs/slabs-spike.md`) and GEO
Monitor's draft. Schimmer becomes a real library: one look the family's apps share, every visible part its own.

## Decided

- **Q1 For whom:** the family's apps first (Hauch, Lirvel, the Studio, Glut's window), built from the start so it can
  be published. **Changed 2026-12-10 (owner):** Schimmer goes to crates.io as `schimmer` 0.1, because Glut's window
  (`glut-gui`) needs it — at the latest with its first release, earlier once the API is calm (after Lohe's boards,
  L4c3). Before then: gpui-kit's newest version, the crate's metadata and licence files, a README for crates.io
  (pictures by absolute URL), `cargo publish --dry-run`. Published only on the owner's word. **Ready 2026-12-13**
  (owner): gpui-kit 0.13, `license = "(MIT OR Apache-2.0) AND OFL-1.1"` for the typefaces it carries, a description
  for strangers, the README's links absolute, the dry run green; `Switch`, `Check` and `Chip` keep `on_click(&bool)`
  as gpui-kit does. At the publish: the README's getting started says `schimmer = "0.1"` instead of the git source.
- **Q2 Own parts:** Schimmer draws every visible part itself on GPUI's elements; gpui-kit stays only for what is not
  seen — text input, focus, the window, the icon set. No more dressing gpui-kit's parts.
- **Q3 One look:** slabs floating over the desktop. Glass is an option of the slabs — macOS's blur masked to them, the
  gaps clear (spike finding 3) — and replaces today's whole-window glass.
- **Q4 Colours:** Graphit (dark) and Papier (light) stay; the rail is dark in both. Each app picks its one accent
  (Hauch orange, GEO red …); the library holds the greys and the rule: the accent only for what lives and the one
  primary action.
- **Q5 Glass or solid:** the app sets the default, the user may switch (a control, as every setting has).
- **Q6 Systems:** macOS first. The native parts (no system shadow, the blur's mask) live in a module per system;
  without them an app shows solid slabs over a transparent window. Windows and Linux are tested once it is public.
- **Q7 Gallery:** an app of its own (`examples/gallery.rs`) shows every part in every state, light and dark, glass
  and solid, and takes pictures of it.
- **Q8 The shell:** an app describes its window, the shell does the rest — margin, gaps, shadows, the glass's mask,
  moving the window, its three buttons:
  ```rust
  Shell::new()
      .rail(Rail::new(pages).side(Side::Left))
      .slab(Slab::new(list).min(280.).grow(1.))
      .slab(Slab::new(content).min(420.).grow(3.))
      .slab(Slab::new(inspector).min(300.).yields(Yield::Drawer))
      .float(Float::new(menu).anchor(Anchor::TopRight))
  ```
- **Q9 Little room:** one order for every app — the rail folds to icons (also by hand, its arrow), then slabs that
  yield become drawers slid over the others by a key, last a slab narrower than its minimum scrolls sideways; never
  cut. An app sets the thresholds per slab, not the order.
- **Q10 Floats:** a small slab with an anchor (a corner or an edge of the window), as many as wanted — a pill of keys
  and filters most often, a palette or a small player as well. Its empty part moves the window.
- **Q11 Inside a slab:** a 12-column grid measured by the slab's own width, not the window's; a card says its span per
  size (`span(12).at(Wide, 6).at(Huge, 4)`). `Statement`: the one sentence at a page's top ("48 % sichtbar.").
- **Q12 Type:** a free font (OFL) shipped with the library, the same on every system; chosen from pictures in the
  gallery.
- **Q13 Parts of version 1:** keys (plain, primary, quiet, grave, icon only); switch, check, radio group, segmented
  choice, picker; slider, range slider; text field, text area, search field; filter chip with ×, badge, tooltip,
  progress bar, spinner, figure tile (GEO's round tiles), list row, table; dialog, drawer, toast, context menu; and a
  picture (Q16). Charts are a step of their own afterwards. Added (owner, 2026-11-20): tabs (a line or pills, with a
  count), a disclosure and a stack of them (accordion), a number field with − and +, a popover at a key, an empty
  state (icon, a sentence, a key on), a divider and a section heading, an avatar (picture or initials). Later, when an
  app needs them: a date picker and calendar, a tree, a breadcrumb path, pages of a long table, a colour picker —
  built now instead (owner, 2026-11-21: Schimmer is the base of every GUI app; see the Order).
- **Q14 Their language:** pills everywhere; what is chosen wears the ink (black on Papier, white on Graphit), not
  glass; the accent only for the primary action and what lives; fields are wells a shade darker than their slab. The
  gliding marker stays as motion, in ink.
- **Q15 Moving over:** the new modules beside today's `glass`; Hauch moves first, then Lirvel, then `glass` goes. The
  Studio starts on the new.
- **Q16 Picture:** from a file, bytes or an address; `cover` or `contain`; rounded corners that really cut (on the
  image itself); a caption; a quiet placeholder while it loads and a kind failure; a click opens it large in a light
  box over the window; several as a row or a grid. GIFs and video later.
- **Q17 Gaps:** belong to the window — a click there does nothing, a drag moves the window. Whether macOS hands such a
  click to the window by itself is still to be tried (spike finding 8); if not, the shell makes it so.
  Since 2026-11-23 (owner) every gap between two slabs is a seam instead: its drag and keys give one slab what the
  other gives up. Drawing the window by its left or right edge changes only the slab at that edge. An app that keeps
  its own sharing turns the seams off (`Shell::seams(false)`); then every gap moves the window again.
- **Q18 Names:** the unused `shell` goes and its name passes to the new shell; parts in `schimmer::parts`, the grid in
  `schimmer::grid`; `glass` stays until Lirvel has moved.
- **Q19 Keys and access:** every part is whole as before (focus, Enter and Space, a name for a screen reader, reduced
  motion, keeps its click); F6 goes from slab to slab, ⌘0 folds the rail, Esc closes a drawer, light box or dialog;
  focus is always seen.
- **Q20 Pictures of parts:** the gallery takes both — headless (fast, no glass) and from the screen (with glass, needs
  an unlocked Mac); a board of every part's states, light and dark, kept to compare before and after a change.

- **Q22 Colours an app chooses (owner, 2026-11-20):** Graphit and Papier are the defaults, not a limit. An app may
  give any role of the palette its own colour, per appearance — the rail, the slabs, the cards, the wells, the
  chosen, the accent — and leave the rest to the library. Where it gives a ground (rail, slab, card) and no ink, the
  ink and the quiet ink are taken from that ground's lightness, so words stay readable on any colour. Every part
  reads its colours from the palette's roles only, never a grey of its own, so one change reaches all of them.
- **A slab's ground (owner, 2026-11-21, for Lirvel's V19):** a slab may ask for a deeper ground,
  `Slab::ground(Ground::Deep)` — a step darker than a slab, in both appearances, read from the palette as it is
  drawn — where one dark figure would be lost on a slab's grey. Edge, corners and shadow stay a slab's.
- **Q23 The catalog (owner, 2026-11-20):** once the parts are done, the gallery grows into an app of its own that shows
  everything there is: every part in every state, its code beside it, light and dark, glass and solid — and a corner
  to try an app's own colours (Q22) on all of it at once.
- **Q24 Design reviews (owner, 2026-11-20):** after its move, each app gets a review of its design: pictures of every
  page (Graphit and Papier, glass and solid, a narrow window), and per page its one `Statement`, which slabs, what
  belongs in a float, what GEO's ideas (figure tiles, filter chips, the width used) would add. The result is a list
  of proposals for the owner to choose from.

## Order (Q21)

1. The shell: slabs, the rail (three sides, folding), floats, the glass's mask, the native module — and the gallery.
2. The grid and `Statement`; the font chosen.
3. The parts, in groups: keys, choices and tabs → values and input → showing → picture → overlays.
4. Hauch moves over (its shell first, 2026-11-20; its parts after step 3), then its design review (Q24).
5. Lirvel moves over, then its design review (Q24).
6. `glass` and the old frames go. (Done 2026-11-21: no app used it any more; the marker went to `parts`, the theme's
   dressing to `shell`.)
7. Charts; the catalog (Q23); the Studio.

Between 6 and 7 (owner, 2026-11-21: Schimmer is the base of every GUI app of the family) the parts a full GUI
framework needs, in groups on board #6: hints and room (#209), forms (#210), more input (#208), commands and tools
(#211), days and times (#205), structure and ways (#207), room (#213), colour (#206), text and content (#212).

**Markdown, the first step** (#212): `parts::Markdown` draws GFM from the `markdown` crate's tree in the palette's
roles. What follows, for the family's one reader of Markdown (board #8, card #84), once it is known what GPUI allows:
style rules in layers over the roles — a reader's wishes are settings, not a theme —; a model of the document a
browser can write into (as `dom_smoothie` gives), within limits; lines broken as Knuth and Plass break them, with
hyphens, and a PDF. Known limits now: no italic face of Inter is loaded, so emphasis stays upright; inline code keeps
the text's typeface on a well; a code view's long lines scroll across by the pointer only; headings, lists and
tables carry no roles of their own for a screen reader yet.
