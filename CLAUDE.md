# Working on Burin

Burin is a CAM program in Rust (eframe/egui 0.37): native for Linux, Windows and macOS, and a
web version (wasm32). [ARCHITECTURE.md](ARCHITECTURE.md) says how it is put
together. These rules hold for every change, whoever makes it.

## Checks before a commit

```sh
cargo build --release                                     # the program
cargo build                                               # the debug build
cargo test --release                                      # all tests pass, none skipped to get there
cargo check --release --target wasm32-unknown-unknown     # the web version still compiles
cargo clippy --release --all-targets                      # says nothing; an #[allow] only with its reason beside it
cargo fmt --check                                         # rustfmt.toml: 140 columns
```

A picture of a screen: `target/release/burin --open <state> --screenshot out.png`, with
`XDG_CONFIG_HOME` set to an empty temporary folder so no settings of this computer leak in. The
states are in `open_state` (src/ui/states.rs).

## How the code is laid out

- The core (geometry, toolpaths, imports, post processors, 3D) is the `burin` library: the
  modules listed in src/lib.rs. It works without `App` and the compiler keeps it from calling
  the interface. When the core needs a small function that lives in an interface file, move the
  function into the core; don't call across. The program (src/main.rs and the other modules)
  imports the core modules at its root, so `crate::geom` and the like work there as before.
- Files sit in folders by subject: src/cam/ (toolpaths, machine files, rates), src/import/
  (files read in, pictures), src/model3d/ (3D model, solids, sculpting), src/ui/ (the window
  and every `impl App` file); the shared basics (geometry, curves, words, platform, fonts) stay
  in src/. Folders are for finding files only: each module keeps its flat name through a
  `#[path]` in lib.rs or main.rs (`crate::toolpath`, not `crate::cam::toolpath`), so a new
  module is declared there with its folder's path. The core and the program share cam/,
  import/ and model3d/; which crate a file belongs to is whichever of lib.rs or main.rs names it.
- The interface tests sit in src/ui/ui_tests/, one file per subject (drawing, toolpaths,
  preview3d, sheets, files, interface); the helpers they share (`harness`, `click`, `drag`…)
  stay in src/ui/ui_tests.rs. A new test goes in its subject's file, a new helper in the parent.
- The core's `#[cfg(test)]` code is only compiled for the library's own tests, not when the
  program's tests run. Helpers both need are compiled always (see `crv3d::tests`).
  So a guard that keeps tests from opening windows or starting programs belongs in the
  program, not the core: file dialogs are swapped for a silent one by `mod platform` in
  src/main.rs. Tests must never put a window on the person's screen.
- `App` is already too big. A new feature adds one field to `App`, of its own state type, and
  its calculation lives in the core without egui.
- Structure changes (moving, splitting, renaming) change no behaviour: same windows, same
  G-code byte for byte, same saved files. One structure step per commit, never mixed with a
  new feature.
- For anything touching toolpath.rs: compare the G-code before and after on test jobs; it must
  be identical.

## Words

- Code, comments, tests, interface text and published notes speak of Burin only. Don't name
  other CAM products, their makers or their file formats' owners, and don't describe a feature
  as copied from somewhere ("as the original does"). The byte literals that real files contain
  stay as they are.
- Every interface text goes through `crate::i18n::tr` and has a French wording in src/fr.rs.
  One English text has one wording (a test checks it).
- Interface text is for people who don't code: plain words, no jargon.

## Privacy

- No real customer job, file name or person's name in code, tests or test files. Test shapes
  are invented.
- No absolute paths of a computer, no e-mail addresses, no host names in anything committed or
  built. Release builds remap paths (see release/).
- Files listed under "Working notes" in .gitignore stay on the computer they were written on.

## Commits and publishing

- Commit author: `mornepousse <48982737+mornepousse@users.noreply.github.com>`.
- Nothing is pushed or released unless the person asks for it.
- At each release, turn "Unreleased" in CHANGELOG.md into the version, and add the version's sample project to testdata/ (see testdata/README.md).
- When a project saved by this Burin can't be read right by an older one, raise `FORMAT`
  (src/ui/app.rs): older versions then refuse it with a clear message instead of losing parts.
