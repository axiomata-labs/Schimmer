"""Compares the pictures `take.sh --check` took with the README's, and draws where they differ.

Usage: python3 -I tools/pictures/compare.py EXPECTED_DIR TAKEN_DIR DIFF_DIR

A picture passes when its size is the same and few of its pixels differ by more than a little: the GPU and its
rounding may shade an edge a step apart, a changed part moves far more than that. For each picture that fails, a
picture of the differences goes to DIFF_DIR: the taken one, faint, with the differing pixels in red. Ends with 1 when
any picture fails.
"""

import sys
from pathlib import Path

from PIL import Image, ImageChops

# How far a pixel may lie from the expected one before it counts as different: the largest step over red, green,
# blue and alpha, of 255.
STEP = 24
# The share of a picture's pixels that may differ, of 1: a few edges' shading, not a moved word.
SHARE = 0.001
# How strongly the taken picture shows under the red marks, of 1.
FAINT = 0.3
RED = (255, 0, 0)


def differing(expected: Image.Image, taken: Image.Image) -> Image.Image:
    """A mask of the pixels that differ by more than `STEP` in any channel."""
    channels = ImageChops.difference(expected, taken).split()
    widest = channels[0]
    for channel in channels[1:]:
        widest = ImageChops.lighter(widest, channel)
    return widest.point(lambda step: 255 if step > STEP else 0, mode="1")


def drawn(taken: Image.Image, mask: Image.Image) -> Image.Image:
    """The taken picture, faint, with the masked pixels in red."""
    faint = Image.blend(Image.new("RGB", taken.size, (255, 255, 255)), taken.convert("RGB"), FAINT)
    faint.paste(Image.new("RGB", taken.size, RED), mask=mask)
    return faint


def main() -> int:
    """Compares every picture in EXPECTED_DIR with the one of its name in TAKEN_DIR."""
    expected_dir, taken_dir, diff_dir = (Path(arg) for arg in sys.argv[1:4])
    diff_dir.mkdir(parents=True, exist_ok=True)
    failed = []
    for path in sorted(expected_dir.glob("*.png")):
        taken_path = taken_dir / path.name
        if not taken_path.exists():
            failed.append(f"{path.name}: not taken")
            continue
        # With their alpha: a change in how see-through a picture is counts too.
        expected = Image.open(path).convert("RGBA")
        taken = Image.open(taken_path).convert("RGBA")
        if expected.size != taken.size:
            failed.append(f"{path.name}: {taken.size[0]}x{taken.size[1]}, not {expected.size[0]}x{expected.size[1]}")
            taken.save(diff_dir / path.name)
            continue
        mask = differing(expected, taken)
        # A mask's histogram counts its set pixels in its last bin.
        share = mask.histogram()[-1] / (taken.width * taken.height)
        if share > SHARE:
            failed.append(f"{path.name}: {share:.2%} of its pixels differ")
            drawn(taken, mask).save(diff_dir / path.name)
    new = sorted({path.name for path in taken_dir.glob("*.png")} - {path.name for path in expected_dir.glob("*.png")})
    failed.extend(f"{name}: taken, but not in {expected_dir}" for name in new)
    for line in failed:
        print(line)
    if failed:
        print(f"{len(failed)} pictures differ; where, is drawn in {diff_dir}")
        return 1
    print("every picture is as it was")
    return 0


if __name__ == "__main__":
    sys.exit(main())
