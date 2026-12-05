"""Writes what a screen reader is told of every state of every catalog entry, one JSON file each.

Usage: python3 -I tools/a11y/dump.py ./target/debug/katalog OUT_DIR

The catalog is asked for its entries and their states, then opened once per state with `--a11y FILE` (macOS: the
window is asked as VoiceOver asks it, so GPUI builds the tree). A state already written is skipped, so a run that
stopped goes on where it was. `plan.json` in OUT_DIR lists the states in the order of the files.
"""

import json
import pathlib
import subprocess
import sys

# How long one state may take to open, draw and write its tree, s.
TIMEOUT = 120


def run(katalog: str, *args: str) -> subprocess.CompletedProcess:
    """Runs the catalog with `args` and returns what it said."""
    return subprocess.run(
        [katalog, *args], check=False, capture_output=True, text=True, timeout=TIMEOUT
    )


def plan(katalog: str) -> list[tuple[str, str, str]]:
    """Every (group, entry, state) of the catalog, read from what it says to a name it does not know."""
    entries = []
    for line in run(katalog, "--entry", "-none-").stderr.splitlines()[1:]:
        group, _, title = line.strip().partition(": ")
        entries.append((group, title))
    states = []
    for group, title in entries:
        lines = run(katalog, "--entry", title, "--state", "-none-").stderr.splitlines()[
            1:
        ]
        states += [(group, title, state.strip()) for state in lines if state.strip()]
    return states


def main() -> None:
    """Writes the tree of each state into the folder given."""
    katalog, out = sys.argv[1], pathlib.Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    states = plan(katalog)
    written = out / "plan.json"
    if written.exists() and json.loads(written.read_text()) != [
        list(state) for state in states
    ]:
        sys.exit(f"{out} holds the trees of another catalog: start in an empty folder")
    written.write_text(json.dumps(states, ensure_ascii=False, indent=1))
    for index, (group, title, state) in enumerate(states):
        path = out / f"{index:03d}.json"
        if path.exists():
            continue
        try:
            said = run(
                katalog, "--entry", title, "--state", state, "--a11y", str(path)
            ).stderr
        except subprocess.TimeoutExpired:
            said = f"no tree within {TIMEOUT} s"
        outcome = "ok" if path.exists() else "FAILED " + said.strip()[-300:]
        print(index, group, title, state, outcome, flush=True)


if __name__ == "__main__":
    main()
