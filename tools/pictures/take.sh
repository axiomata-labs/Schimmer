#!/bin/sh
# Takes the README's pictures with the catalog, without a window on the screen, and cuts them to docs/images. With
# --check it leaves docs/images as they are and compares what it took with them instead: it fails where a picture
# differs, and draws the differences into target/picture-diffs.
#
# Usage: tools/pictures/take.sh [--check] [OUT_DIR]   (default: docs/images)
set -eu
cd "$(dirname "$0")/../.."
CHECK=false
if [ "${1:-}" = "--check" ]; then
    CHECK=true
    shift
fi
OUT=${1:-docs/images}
RAW=$(mktemp -d)
trap 'rm -rf "${RAW:?}"' EXIT
cargo build -q -p schimmer-katalog --features shots
K=./target/debug/katalog
WIDE="--window 1440x900"
# A part's own card: the rail folded to its icons, a narrow window, so the card holds the part and little else.
NARROW="--fold --window 1100x1100"

shot() { # NAME ARGS...: one window into RAW/NAME.png; what went wrong is told with the picture's name
    name=$1
    shift
    if ! "$K" "$@" --shot "$RAW/$name.png" >"$RAW/$name.log" 2>&1; then
        echo "the picture $name was not taken:" >&2
        cat "$RAW/$name.log" >&2
        exit 1
    fi
}

# Whole windows.
shot hero-dark --glass --page 0 $WIDE
shot hero-light --light --glass --page 0 $WIDE
shot rail-folded-light --light --glass --fold --page 0 $WIDE
shot rail-top-light --light --rail top --entry Calendar $WIDE
shot dock-dark --glass --rail dock --page 0 $WIDE
shot words-twice --text-scale 2 --fold --page 0 $WIDE
shot head-light --light --second --window 1100x300
shot slab-fold-light --light --folding --detail "Card details in a sidebar" --window 1440x640

# The gallery: a part's card with its code.
shot editor --entry Editor $WIDE
shot language-server --entry "Language server" --state Problem $WIDE
shot terminal --entry Terminal $WIDE
shot diff --entry Diff $WIDE
shot charts --entry Charts $WIDE
shot data-grid --light --entry "Data grid" $WIDE
shot calendar --entry Calendar $WIDE
shot colour --entry "Colour picker" $WIDE
shot chat --entry Chat --state History $WIDE
shot chat-at-work --entry Chat --state "At work" $WIDE
shot chat-suggestions --light --entry Chat --state Suggestions --typed / $WIDE
shot chat-search --light --entry Chat --state Search $WIDE
shot chat-long --entry Chat --state Long --drag 644,412,424,658 $WIDE
shot diff-long --light --entry Diff --state "Long lines" $WIDE
shot steps --entry "Steps of work" $WIDE
shot graph --entry Graph --state Plan $WIDE
shot network --light --entry Network --state Known --window 1440x1000
shot board --entry "Drag and drop" --state "Wide board" $WIDE
shot panes --entry Panes --state "Dragged to an edge" $WIDE
shot reading --light --entry Reading $WIDE
shot shelf --entry Shelf --state Conversations $WIDE
shot shelf-settings --light --entry Shelf --state Settings $WIDE
shot shelf-beside --entry Shelf --state "Side by side" $WIDE
shot shelf-searched --light --entry Shelf --state Searched $WIDE
shot light-box --entry Pictures --state "Light box" --drag 360,243,360,243 --keys "+ +" $WIDE
shot markup --entry "Draw on a picture" --drag 320,264,320,264 --keys "+ +" $WIDE
shot diff-files --light --entry Diff --state "Several files" --drag 700,330,700,330 \
    --keys "pagedown down down down down down down down down" $WIDE
shot pictures --light --entry Pictures --state "A set" $WIDE
shot code-picture --light --entry Markdown --state "Code as a picture" $WIDE
shot code-picture-under-way --entry Markdown --state "Pictures under way" $WIDE
shot file --entry File --state Marked $WIDE
shot file-searched --light --entry File --state Searched $WIDE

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

if $CHECK; then
    TAKEN=$(mktemp -d)
    DIFFS=target/picture-diffs
    rm -rf "${DIFFS:?}"
    status=0
    # A part whose look changed so far that it cannot be cut fails the check too: its uncut pictures are kept.
    if uv run -q --no-project --with pillow python -I tools/pictures/cut.py "$RAW" "$TAKEN"; then
        uv run -q --no-project --with pillow python -I tools/pictures/compare.py "$OUT" "$TAKEN" "$DIFFS" || status=$?
    else
        status=1
        mkdir -p "$DIFFS"
        cp "$RAW"/*.png "$DIFFS"/
        echo "the pictures could not be cut; as taken, they are in $DIFFS" >&2
    fi
    rm -rf "${TAKEN:?}"
    exit $status
fi
uv run -q --no-project --with pillow python -I tools/pictures/cut.py "$RAW" "$OUT"
