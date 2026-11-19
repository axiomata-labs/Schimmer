# Schimmer as a UI library — slabs floating over the desktop

Grilled with the owner on 2026-11-19, after the spike (`docs/slabs-spike.md`, `examples/slabs.rs`) and GEO
Monitor's draft. Schimmer becomes a real library: one look the family's apps share, every visible part its own.

## Decided

- **Q1 For whom:** the family's apps first (Hauch, Lirvel, the Studio, Glut's window), built from the start so it can
  be published once Hauch, Lirvel and the Studio run on it; until then its API may change freely.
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
  picture (Q16). Charts are a step of their own afterwards.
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
- **Q18 Names:** the unused `shell` goes and its name passes to the new shell; parts in `schimmer::parts`, the grid in
  `schimmer::grid`; `glass` stays until Lirvel has moved.
- **Q19 Keys and access:** every part is whole as before (focus, Enter and Space, a name for a screen reader, reduced
  motion, keeps its click); F6 goes from slab to slab, ⌘0 folds the rail, Esc closes a drawer, light box or dialog;
  focus is always seen.
- **Q20 Pictures of parts:** the gallery takes both — headless (fast, no glass) and from the screen (with glass, needs
  an unlocked Mac); a board of every part's states, light and dark, kept to compare before and after a change.

## Order (Q21)

1. The shell: slabs, the rail (three sides, folding), floats, the glass's mask, the native module — and the gallery.
2. The grid and `Statement`; the font chosen.
3. The parts, in groups: keys and choices → values and input → showing → picture → overlays.
4. Hauch moves over.
5. Lirvel moves over.
6. `glass` and the old frames go.
7. Charts; the Studio.
