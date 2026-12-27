"""Cuts the catalog's windows that `take.sh` took into the README's pictures.

Usage: python3 -I tools/pictures/cut.py RAW_DIR OUT_DIR

A whole window is kept as it is. A gallery picture is an entry's card with its code. An everyday part's picture is
its card without the state tabs and the code: the card's top down to its samples, closed by the card's own foot.
"""

import sys
from pathlib import Path

from PIL import Image

# Where an entry's card begins, px: in a 1440 x 900 window with the rail open, and in a narrow one with it folded.
WIDE_CARD = (273, 117)
NARROW_CARD = (149, 117)
# Where a gallery picture ends at the latest, px from the window's top.
WIDE_FOOT = 837
EDITOR_FOOT = 705
# Room kept round a card, px.
MARGIN = 12
# How far colours may lie apart and still be one ground (sum over red, green and blue).
SAME = 12
# From a code block's top up to the state tabs' middle: an entry with more than one state has its chosen tab there,
# a pill that stands out of the card's ground wherever along the row it is.
TABS_MIDDLE_ABOVE_CODE = 30
# How far the chosen tab's pill lies from the card's ground, at the least (sum over red, green and blue), and how wide
# it is at the least, px: wider than a chosen row's mark or a line of a sample.
PILL = 200
PILL_WIDE = 30
# How far above the tabs' middle the pill is looked at, px: over its word, which would break it up.
OVER_WORDS = 9
# The room kept below the samples, px.
BELOW_SAMPLES = 14
# How far in from the card's edges its code block is measured, past the corners' round, px; and where the code
# block's own padding lies, left of its first letter.
INSIDE = 60
CODE_PADDING = 26
# How many points across a row are looked at to tell the code block's ground from a line of words.
CODE_SAMPLES = 16
# The code block's last rows, softened into the card's ground, px.
EDGE = 2

WHOLE = [
    "hero-dark",
    "hero-light",
    "rail-folded-light",
    "rail-top-light",
    "dock-dark",
    "words-twice",
    "head-light",
    "slab-fold-light",
    "light-box",
    "markup",
]
GALLERY = [
    "editor",
    "language-server",
    "terminal",
    "diff",
    "charts",
    "data-grid",
    "calendar",
    "colour",
    "chat",
    "chat-at-work",
    "chat-suggestions",
    "chat-search",
    "chat-long",
    "diff-long",
    "diff-files",
    "code-picture",
    "code-picture-under-way",
    "steps",
    "graph",
    "network",
    "board",
    "panes",
    "reading",
    "shelf",
    "shelf-settings",
    "shelf-beside",
    "shelf-searched",
    "pictures",
    "file",
    "file-searched",
]


def apart(one: tuple, other: tuple) -> bool:
    """Whether two colours are not one ground."""
    return sum(abs(a - b) for a, b in zip(one, other)) > SAME


def card_right(image: Image.Image, left: int, top: int) -> int:
    """Where the card's ground gives way to the slab's, a little below its top."""
    row = top + 12
    ground = image.getpixel((left + 4, row))
    return next(x for x in range(left + 400, image.width) if apart(image.getpixel((x, row)), ground))


def code_top(image: Image.Image, left: int, top: int, right: int) -> int:
    """The top of the card's code block: the first row whose both ends differ from the card's ground."""
    ground = image.getpixel((left + 4, top + 12))

    def code_at(y: int) -> bool:
        near = image.getpixel((left + INSIDE, y))
        if not apart(near, ground):
            return False
        # The block's top padding is one ground across; a line of words that crosses both ends is not.
        across = range(left + INSIDE, right - INSIDE, max(1, (right - left - 2 * INSIDE) // CODE_SAMPLES))
        return all(not apart(image.getpixel((x, y)), near) for x in [*across, right - INSIDE])

    for y in range(top + 60, image.height):
        if code_at(y):
            return y
    raise ValueError("no code block under the card")


def longest_run(flags: list[bool]) -> int:
    """The most flags on end that are set."""
    longest = run = 0
    for flag in flags:
        run = run + 1 if flag else 0
        longest = max(longest, run)
    return longest


def samples_bottom(image: Image.Image, left: int, right: int, code: int) -> int:
    """Where the samples end: above the state tabs where there are some, else above the code."""
    ground = image.getpixel((left + 4, code - 1))

    def empty(y: int) -> bool:
        return not any(apart(image.getpixel((x, y)), ground) for x in range(left + 4, right - 4))

    # The chosen tab, the first or another, stands out of the ground somewhere along the tabs' middle.
    tabs = code - TABS_MIDDLE_ABOVE_CODE - OVER_WORDS
    stands_out = [
        sum(abs(a - b) for a, b in zip(image.getpixel((x, tabs)), ground)) > PILL for x in range(left + 4, right - 4)
    ]
    y = code
    if longest_run(stands_out) >= PILL_WIDE:
        y = code - TABS_MIDDLE_ABOVE_CODE
        while not empty(y - 1):
            y -= 1
    above = y
    while y > 0 and empty(y - 1):
        y -= 1
    return min(y + BELOW_SAMPLES, above)


def card_foot(image: Image.Image, left: int, right: int, code: int) -> tuple[int, int]:
    """Where the code block ends and where the card ends under it: its padding and rounded corners lie between.

    The code's end is the first row where the card's ground shows across it, in its padding at the left and in its
    lines further in, so that a grey letter is not taken for the end.
    """
    ground = image.getpixel((left + 4, code - 1))
    columns = (left + CODE_PADDING, left + INSIDE, right - INSIDE)
    code_end = EDGE + next(
        y for y in range(code, image.height) if not any(apart(image.getpixel((x, y)), ground) for x in columns)
    )
    card_end = next(y for y in range(code_end, image.height) if apart(image.getpixel((left + INSIDE, y)), ground))
    return code_end, card_end


def gallery(image: Image.Image, name: str) -> Image.Image:
    """An entry's card with its code."""
    left, top = WIDE_CARD
    bottom = EDITOR_FOOT if name == "editor" else WIDE_FOOT
    return image.crop((left - MARGIN, top - MARGIN, card_right(image, left, top) + MARGIN, bottom))


def part(image: Image.Image) -> Image.Image:
    """A card's samples without its tabs and code, closed by the card's own foot."""
    left, top = NARROW_CARD
    right = card_right(image, left, top)
    code = code_top(image, left, top, right)
    code_end, card_end = card_foot(image, left, right, code)
    samples = samples_bottom(image, left, right, code)
    head = image.crop((left - MARGIN, top - MARGIN, right + MARGIN, samples))
    foot = image.crop((left - MARGIN, code_end, right + MARGIN, card_end + MARGIN))
    whole = Image.new("RGB", (head.width, head.height + foot.height))
    whole.paste(head, (0, 0))
    whole.paste(foot, (0, head.height))
    return whole


def main() -> None:
    """Cuts every window in RAW_DIR into OUT_DIR."""
    raw, out = Path(sys.argv[1]), Path(sys.argv[2])
    for path in sorted(raw.glob("*.png")):
        name = path.stem
        image = Image.open(path).convert("RGB")
        if name in WHOLE:
            cut = image
        elif name in GALLERY:
            cut = gallery(image, name)
        elif name.startswith("part-"):
            cut = part(image)
        else:
            raise ValueError(f"no cut for {name}")
        cut.save(out / f"{name}.png", optimize=True)


if __name__ == "__main__":
    main()
