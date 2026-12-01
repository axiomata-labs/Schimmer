# Schimmer on Linux

An image with Rust and what GPUI needs on Linux, to run the gate there and to look at an app under Wayland — from a
Mac too. The build's `target/` lies in a Docker volume, never beside the Mac's.

```sh
docker build -t schimmer-linux tools/linux
# the gate
docker run --rm -v "$PWD":/work -v schimmer-linux-target:/target -e CARGO_TARGET_DIR=/target schimmer-linux \
    bash -c 'cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace'
# a look at the catalog under Wayland: out/wayland.png
docker run --rm --shm-size=1g -v "$PWD":/work -v "$PWD/out":/out -v schimmer-linux-target:/target \
    -e CARGO_TARGET_DIR=/target schimmer-linux \
    bash -c 'cargo build -p schimmer-katalog && tools/linux/look.sh /target/debug/katalog --page 9'
```

What this does not show: X11 (llvmpipe draws nothing into Xvfb, and Weston's Xwayland frames the window itself),
a desktop's own compositor (GNOME, KDE), and anything a GPU does. `docs/pitfalls.md` says what was found.
