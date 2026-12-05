# What a screen reader is told

Two scripts that check the whole catalog the way a screen reader sees it (macOS). The first opens every state of
every entry and writes its accessibility tree; the second lists every part without a name. The protocol of the first
pass is [`docs/accessibility.md`](../../docs/accessibility.md).

```sh
cargo build -p schimmer-katalog
python3 -I tools/a11y/dump.py ./target/debug/katalog /tmp/a11y      # about 150 states, a few minutes
python3 -I tools/a11y/audit.py /tmp/a11y                            # exit code 1 where a part has no name
```

One state by hand: `katalog --entry "Data grid" --state "100,000 rows" --a11y tree.json`. Each node in the JSON names
its role, its name and value, and in a debug build the element and the line of code that made it.
