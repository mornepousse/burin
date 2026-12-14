# Patched crates

Copies of crates from crates.io with a small change, used through `[patch.crates-io]` in the
workspace's `Cargo.toml`. Each keeps its own licence.

- `smithay-clipboard` 0.7.3 (MIT): a load from the Wayland clipboard waits at most 250 ms for the
  selection's owner instead of forever. With an owner that never answers, a middle click (which reads
  the primary selection) froze the whole window. The change is in `src/lib.rs`, `Clipboard::ask`.
  Drop this copy once the crate times out by itself.
