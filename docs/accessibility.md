# Accessibility

What a screen reader is told of Schimmer's parts, how the system's settings for access reach them, and the protocol
of the first pass over the whole catalog (card F14, 2026-12-05). What an app must still do itself is at the end.

## How it is checked

GPUI builds an accessibility tree (AccessKit) only once an assistive technology asks a window for it, or a test does
(`VisualTestContext::simulate_accessibility_activation`). `look::listen` asks the window as VoiceOver asks it — `accessibilityChildren` on its content view, from inside
the process, so no permission for the Accessibility API is needed — draws a few frames and writes the tree as JSON.
The catalog does that with `--a11y FILE.json`; [`tools/a11y/`](../tools/a11y/README.md) runs it over every state of
every entry and lists what has no name, by the line of code that made it.

A part counts as named when it has a label of its own, or words a screen reader reads under it: VoiceOver names a
key, a cell or an option by the words it holds.

## The pass of 2026-12-05 (macOS, VoiceOver's view of the tree)

148 states of 72 entries, in Graphit.

**Before**: 68 places in the code made parts without a name — 1,683 nodes over all states. Among them every worded
key (its word was drawn, not said), every option and group of a `Choice`, every tab list, the chips, the toolbar's
toggles, the disclosure, the combo box, the split key's group, the dock's tabs, a table's cells. Words that are only
read: **one** label in all 148 trees — titles, notes, a notice's text, a form's labels and errors, a setting's title
were drawn and never said. Markdown's headings, lists, tables and quotes were plain boxes.

**Fixed**:

- `parts::words(id, text)`: words a screen reader reads where they stand (GPUI's `Text`, a label). Used by the parts
  for their own words — a notice, a setting row, a statement, a section's note, an empty state, a form's label, help
  and error, a drop zone, an attachment, a badge, a chip — and by an app in a table's cell or a list's row. A part
  that takes no id names its words by where the app made it (`#[track_caller]`) and what they say.
- A key is named by its label, else by its tooltip when it has no word; a chip, a toolbar toggle, a disclosure and a
  `Choice`'s options by their words. `Choice::name` and `Tabs::name` name the group; the combo box, the split key and
  the dock's tabs and areas carry their names.
- A card's title is a heading (level 3); a row of a figure list says its title and detail.
- Markdown: paragraphs (with links too), headings with their level, lists and their items (position and count), a
  task's mark as a check box, quotes, tables with row and column counts, headers and cells.
- The data grid counted its rows and columns from 1, as ARIA does; AccessKit counts from 0.
- Code (`CodeView`, and so every code sample of the catalog): each line is read.
- The catalog names its own choices (appearance, slabs, navigation), each entry's state tabs, its texts and labels.
- Two nodes with one id ended a debug build as soon as VoiceOver was on (a form's fields side by side, a board's lanes,
  two setting rows): ids are scoped to their part now (`docs/pitfalls.md`).

**After**: one part without a name — gpui-base's `TimeField` takes no name; Schimmer's `TimeField` names the group
around it, so the time is heard inside a group with the field's name. The audit finds parts without a name, not
words drawn as a plain string: those were looked for in the code, part by part.

## Links in words (2026-12-26)

Until 0.5 a paragraph with links was read, twice even, and nothing said that there were links in it. Now it is a
paragraph whose words are read once, as they are written, with each link beside them as a link of its own, called by
its words: to be gone to, and pressed, by a screen reader alone. Where the keys are in the paragraph, the link lit by
← → is told as the one with the focus. Code that leads somewhere (`Markdown::on_code`) is such a link, too. Read in the
tree, not yet heard with VoiceOver.

## A picture to draw on (2026-12-27)

`ImageMarkup` is a dialog whose first stop is the picture itself, a canvas with the picture's name. The arrows move a
crosshair over it, Space sets where a mark begins and where it ends, and the canvas' description says where the
crosshair stands: per cent of the picture from its left, and from its top. The tools and the colours are two groups of
radio buttons; what was drawn, taken back or cleared is said once, with how many marks there are now (`LiveRegion`).
Tested by keys in a window, not yet heard with VoiceOver. A file's name in a diff (`DiffRow::File`) is a heading of
level 2 that says the whole path, also where the folder is cut.

## A picture for a block of code (2026-12-27)

A picture that takes a block of code's place (`Markdown::code_pictures`) is a button with the name the app gives it;
pressed, the app opens it large. After it come the key that copies its code and the key that shows it, called by where
it leads ("Quelltext (mermaid)", with the language the picture was made from, then "Bild"); it keeps the focus as it
turns. While something in the code is looked for, that key is disabled. The sign of a picture still being drawn is a
progress indicator with a name, and why there is none is read as words. The code itself is read line by line, as in
every block, once it is shown. Read in the tree, not yet heard with VoiceOver.

## The system's settings

GPUI reads none of the settings for motion, contrast and transparency; the shell does (`shell/needs.rs`) when it is
dressed and every three seconds after, so a change shows without the app starting anew. The text size GPUI does read
(GNOME's `text-scaling-factor`, through the desktop portal), as `App::text_scale_factor`, and applies to nothing: the
shell sets the window's rem by it.

| Setting | macOS | GNOME | What changes |
|---|---|---|---|
| Reduce motion | Accessibility → Display | `enable-animations` off | `App::reduce_motion`: every part shows at once |
| Increase contrast | Accessibility → Display | `high-contrast` | Quiet words, edges, wells, rims stronger; solid |
| Reduce transparency | Accessibility → Display | (with high contrast) | Slabs solid |
| Text size | — (macOS asks nothing of an app) | `text-scaling-factor` (by GPUI) | The rem: every word scales |

An app with its own settings for these says so with `shell::set_needs` and `shell::set_text_scale`; the catalog
shows both with `--contrast` and `--text-scale 1.25`. Windows' settings are read with F8 (Windows).

### Contrast, measured (WCAG ratio, solid slabs)

| | Papier | Graphit | Papier, more contrast | Graphit, more contrast |
|---|---|---|---|---|
| Quiet words on a slab | 4.14 → **4.71** | 5.69 | 11.1 | 9.8 |
| Quiet words on a card | 4.28 → **4.90** | 5.04 | 12.2 | 8.4 |
| A page's name in the rail | 5.08 | 6.08 | 7.2 | 11.7 |
| Edge of an empty check, radio, switch | 2.09 → **3.12** | 2.53 → **3.63** | 7.0 | 6.2 |
| Words on the primary action (white on orange) | 3.73 → **4.67** (deeper orange) | 7.28 | 4.67 | 7.28 |
| Danger's words on a card | 5.90 | 4.16 → **4.60** (brighter red) | 5.90 | 4.60 |
| Edge of a field, over its well, on a card (#257) | 1.41 → **3.47** | 1.60 → **3.26** | 8.1 | 5.7 |
| Edge of a key | 1.41 | 1.60 | 3.52 | 4.01 |

Bold is what the passes changed (#239, then #257). The test
`words_marks_and_fields_read_on_every_ground_and_more_so_under_more_contrast` (`shell/paint.rs`) keeps quiet words,
the primary action's words and danger's words at 4.5 : 1 and an empty mark's edge and a field's bounds at 3 : 1 on a
slab and a card, in both looks, with and without more contrast. Papier's orange is one, deeper, everywhere — the
primary action, the caret, progress, a link —, and so is Graphit's red.

A field — a well written in, or one that opens a list, a calendar or colours (`parts::bounds`) — wears an edge as
strong as an empty check's: nothing else tells the well from its ground (WCAG 1.4.11). A key keeps its faint edge: its
words tell it, and so does an editor's surface, which is a pane of its own. A table's row lines and a chart's grid stay faint under more contrast too: they guide the eye and mark
no state. An app that gives its own accent (Q22) is given the ink that reads best on it; that this ink reaches 4.5 : 1
is the app's choice of colour.

### Text size

Every length of a part grows with the words (`parts::grown`: `n` px at their own size, a rem length), and so does the
rail: at twice the size a key, a field, a table's row, a calendar's day and the rail's pages hold their words as at
once. The scale is held between 0.75 and 2 — WCAG asks a page to bear twice its words (1.4.4) —, also where the system
asks for more. What stays in pixels: the window's margins and the slabs' room, a split's seam, strokes and points drawn
on a canvas, and a plane's content, which zooms of its own (the graph); the grid's widths for medium and wide slabs are
measured in them too. An app lays out its own pages with `grown` too; the catalog does. A row of a table or the grid
whose width the app fixes still cuts a long word short.

![The catalog at twice the words' size, the rail folded](images/words-twice.png)

## Open, as cards

- **A listening pass with VoiceOver, later Orca and Narrator** (#256): this pass read the tree VoiceOver is given,
  not what it says aloud, in which order, and how focus moves through it. That takes a person at the machine.
- **gpui-base's `TimeField` takes no name** (#259): to be asked of gpui-kit.

## What an app does

- Name what has no words: an icon-only key's `tooltip`, `Choice::name`, `Tabs::name`, a field's `name`, a
  picture's name.
- Its own words in a table's cell, a long list's row or any text it draws itself: `parts::words(id, text)`, with an
  id unique among its siblings.
- Its own settings for motion, contrast or text size: `shell::set_needs`, `shell::set_text_scale`.
- Its own lengths with `parts::grown`, so its pages grow with the words as the parts do.
- Check its pages: `look::listen(window, path, cx)` in its sample mode writes the tree of a page.
