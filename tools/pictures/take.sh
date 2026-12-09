#!/bin/sh
# Takes the README's pictures with the catalog, without a screen, and cuts them to docs/images.
#
# Usage: tools/pictures/take.sh [OUT_DIR]   (default: docs/images)
set -eu
cd "$(dirname "$0")/../.."
OUT=${1:-docs/images}
RAW=$(mktemp -d)
cargo build -q -p schimmer-katalog --features shots
K=./target/debug/katalog
WIDE="--window 1440x900"
# A part's own card: the rail folded to its icons, a narrow window, so the card holds the part and little else.
NARROW="--fold --window 1100x1100"

shot() { # NAME ARGS...: one window into RAW/NAME.png
    name=$1
    shift
    "$K" "$@" --shot "$RAW/$name.png" >/dev/null 2>&1
}

# Whole windows.
shot hero-dark --glass --page 0 $WIDE
shot hero-light --light --glass --page 0 $WIDE
shot rail-folded-light --light --glass --fold --page 0 $WIDE
shot rail-top-light --light --rail top --entry Calendar $WIDE
shot words-twice --text-scale 2 --fold --page 0 $WIDE
shot head-light --light --second --window 1100x300

# The gallery: a part's card with its code.
shot editor --entry Editor $WIDE
shot language-server --entry "Language server" --state Problem $WIDE
shot terminal --entry Terminal $WIDE
shot diff --entry Diff $WIDE
shot charts --entry Charts $WIDE
shot data-grid --light --entry "Data grid" $WIDE
shot calendar --entry Calendar $WIDE
shot colour --entry "Colour picker" $WIDE
shot chat --entry Chat $WIDE
shot graph --entry Graph $WIDE

# The everyday parts: a card without its code, the rows of the README's table alternating Graphit and Papier.
shot part-key --entry Key $NARROW
shot part-choice --entry Choice $NARROW
shot part-check --light --entry "Checkbox and radios" $NARROW
shot part-switch --light --entry Switch $NARROW
shot part-field --entry "Text field" $NARROW
shot part-select --entry Select $NARROW
shot part-tabs --light --entry Tabs $NARROW
shot part-slider --light --entry Slider $NARROW
shot part-form --entry Form $NARROW
shot part-setting --entry Setting $NARROW
shot part-notice --light --entry Notice $NARROW
shot part-chips --light --entry "Chip and badge" $NARROW
shot part-table --entry Table $NARROW
shot part-progress --entry Progress $NARROW
shot part-toolbar --light --entry Toolbar --state Tools $NARROW
shot part-toolbar-narrow --light --entry Toolbar --state Narrow $NARROW
shot part-toolbar-labels --entry Toolbar --state Labels $NARROW
shot part-palette --entry Toolbar --state Palette --fold --window 1100x1300

uv run -q --no-project --with pillow python -I tools/pictures/cut.py "$RAW" "$OUT"
rm -rf "${RAW:?}"
