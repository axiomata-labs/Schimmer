"""Reads the trees `dump.py` wrote and lists what a screen reader would miss, by the line of code that made it.

Usage: python3 -I tools/a11y/audit.py OUT_DIR

A part a screen reader can act on (a key, a field, a tab, a row) or a group of them (a radio group, a tab list, a
table) must have a name: a label of its own, or words under it ([`parts::words`]) that it is named by, as VoiceOver
names a key by its contents. The states with the fewest readable words follow; the exit code is 1 where any part has
no name.
"""

import collections
import json
import pathlib
import re
import sys

# What a screen reader can act on: it must have a name.
INTERACTIVE = {
    "Button",
    "CheckBox",
    "Switch",
    "RadioButton",
    "Slider",
    "TextInput",
    "MultilineTextInput",
    "SearchInput",
    "PasswordInput",
    "ComboBox",
    "Tab",
    "MenuItem",
    "MenuItemCheckBox",
    "MenuItemRadio",
    "Link",
    "ListBoxOption",
    "TreeItem",
    "SpinButton",
    "ColorWell",
    "DateInput",
    "TimeInput",
    "Splitter",
    "DisclosureTriangle",
    "Cell",
    "Image",
    "Meter",
    "ProgressIndicator",
    "Canvas",
}
# What holds such parts together: it must have a name too.
CONTAINERS = {
    "RadioGroup",
    "TabList",
    "ListBox",
    "Tree",
    "Grid",
    "Table",
    "TreeGrid",
    "Menu",
    "MenuBar",
    "Dialog",
    "AlertDialog",
    "Toolbar",
    "List",
    "Feed",
    "Group",
    "Navigation",
    "Region",
}
# How deep under a node its naming words may lie.
DEPTH = 6


def spoken_within(nodes: dict, key: str, depth: int = 0) -> bool:
    """Whether words a screen reader reads (a label with a value) lie under the node `key`."""
    for child in nodes.get(key, {}).get("children", []):
        aria = nodes.get(child, {}).get("aria", {})
        if aria.get("role") == "Label" and aria.get("value"):
            return True
        if depth < DEPTH and spoken_within(nodes, child, depth + 1):
            return True
    return False


def main() -> int:
    """Prints the parts without a name and the states with the fewest words; 1 where a part has no name."""
    folder = pathlib.Path(sys.argv[1])
    states = json.loads((folder / "plan.json").read_text())
    unnamed = collections.defaultdict(list)
    readable = []
    for index, (group, title, state) in enumerate(states):
        path = folder / f"{index:03d}.json"
        if not path.exists():
            print(f"missing: {group}: {title} / {state}")
            continue
        nodes = json.loads(path.read_text())["nodes"]
        labels = 0
        for key, node in nodes.items():
            aria = node.get("aria", {})
            role = aria.get("role")
            labels += role == "Label"
            named = (
                aria.get("label")
                or aria.get("labelled_by")
                or spoken_within(nodes, key)
            )
            if role in INTERACTIVE | CONTAINERS and not named:
                where = re.sub(
                    r".*/(crates/|gpui-[a-z]+-[0-9.]+/)",
                    r"\1",
                    node.get("source_location", "?"),
                )
                element = re.sub(r"\d+", "N", node.get("element_id", "?"))
                unnamed[(role, where, element)].append(f"{title} / {state}")
        readable.append((labels, f"{group}: {title} / {state}"))

    print("== parts without a name ==")
    for (role, where, element), seen in sorted(
        unnamed.items(), key=lambda item: -len(item[1])
    ):
        print(
            f"{len(seen):4d}  {role:14s} {where:55s} {element[:50]:50s} e.g. {seen[0]}"
        )
    print("\n== the states with the fewest words a screen reader reads ==")
    for labels, name in sorted(readable)[:15]:
        print(f"{labels:4d}  {name}")
    return 1 if unnamed else 0


if __name__ == "__main__":
    sys.exit(main())
