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
states are in the `SCREENS` table (src/ui/states/mod.rs), each with a function of its own.

## How the code is laid out

- The core (geometry, toolpaths, imports, post processors, 3D) is the `burin` library, rooted at
  src/lib.rs. It works without `App` and the compiler keeps it from calling the interface. When
  the core needs a small function that lives in an interface file, move the function into the
  core; don't call across.
- The core is made of layers, each a folder that uses only those before it: base, geometry,
  model3d, cam (machining), files, project. Code two layers need goes in the lower one. tests/layers.rs
  fails when a layer names one above it.
- The folders are the module tree, and each belongs to one crate. The core: src/base/ (words,
  platform, sums), src/geometry/ (shapes, curves, fonts), src/model3d/ (3D model, solids), src/cam/
  (toolpaths, machine files, rates), src/files/ (files read in and written out), src/project/ (what a
  project is and what can be worked out about it: shapes, sheets, rules, undo, the saved file). The program:
  src/main.rs and src/ui/ (the window and every `impl App` file), with sub-folders app/ (`App` and its
  objects), drawing/, toolpaths/, model/ and files/; what the whole window leans on (menus, widgets,
  settings) stays in src/ui/ itself. A file that acts on `App` goes under src/ui/, whatever its
  subject.
- A module's path is its file's path: src/cam/nest/rows.rs is `crate::cam::nest::rows`,
  src/ui/drawing/canvas/mod.rs is `crate::ui::drawing::canvas`. The program imports the core's
  modules at its root, without their layer: `crate::geometry::geom` in the core is `crate::geom`
  in the program; tests in tests/ write `burin::cam::toolpath`. A new file is named in its
  folder's mod.rs (src/ui/mod.rs is also the window's frame). No `#[path]`, except the one in
  src/ui/ui_tests.rs that shares tests/damage/ with the core's tests.
- The interface tests sit in src/ui/ui_tests/, one folder per subject (drawing, toolpaths,
  preview3d, sheets, files, interface); the helpers they share (`harness`, `click`, `drag`…)
  stay in src/ui/ui_tests.rs. A new test goes in its subject's folder, a new helper in the parent.
  Tests of `App` without clicks are in src/ui/app_tests.rs. Tests of the whole core are in
  tests/: reference.rs (machine files) and damaged.rs (damaged files).
- The core's `#[cfg(test)]` code is only compiled for the library's own tests, not when the
  program's tests run. Helpers both need are compiled always (see `files::import::crv3d::tests`).
  So a guard that keeps tests from opening windows or starting programs belongs in the
  program, not the core: file dialogs are swapped for a silent one by `mod platform` in
  src/main.rs. Tests must never put a window on the person's screen.
- `App` (src/ui/app/) holds ten objects, each in the file named after it, and gets no field of its
  own. A new feature adds one field, of its own state type, to the object it belongs to (never to `Work`
  unless it is the project, the selection or a message), and its calculation lives in the core without
  egui. A new method goes on that object and is handed what else it needs (`&Work`,
  `&mut WindowLayout`…), two other objects at most; one that needs more goes on `App`. No object keeps
  another, there is no struct that holds them all to be passed around, and `App` has no
  forwarders: the few that tests need are in src/ui/app/for_tests.rs. What only reads or changes the project (`Doc`,
  its shapes, its rules) goes in src/project/, on the type it is about; the `App` method keeps
  the selection, the step of undo and what is said.
- Structure changes (moving, splitting, renaming) change no behaviour: same windows, same
  G-code byte for byte, same saved files. One structure step per commit, never mixed with a
  new feature.
- For anything touching the toolpaths or the writers of machine files (src/cam/): tests/reference.rs
  compares the machine files of invented jobs byte for byte with the 77 kept in tests/golden/.
  A structure change leaves them all as they are. When a change is meant to alter the G-code,
  write them again (`BURIN_GOLDEN_UPDATE=1 cargo test --release --test reference`), read the
  whole `git diff` of tests/golden/, and commit the files with the change, saying in the message
  what changed in them (see tests/golden/README.md).

## How a file is laid out

- One order in every file: the `//!` that says what the file is for, `use`, `mod`; constants
  and statics; types, each followed by its `impl` blocks; functions; tests last. In an
  interface file an `impl App { … }` block counts as functions. A private helper used by
  exactly one function may sit right after it.
- A constant is at the top of its file, with a `///` saying what it is and its unit. It is
  declared inside a function only when it is local arithmetic. A constant several files of a
  folder use lives in one place and is imported.
- Nothing is declared inside a function body (`fn`, `struct`, `enum`, `use`), unless a tiny
  helper, no more than a closure would be, is clearer there.
- A type that matters has its own file, named after it, with its `impl` blocks and its fields
  kept private: `Passes` is in passes.rs. Only tiny types (a few values, no methods) share their
  folder's types.rs. Never a type in one file and its methods in another, except a very big one
  (`App` and the objects it holds, `Doc`) whose `impl` blocks are spread by subject.
- Free functions go one file per subject, with a name that says it: no utils.rs, no helpers.rs.
- A file that has types of its own and passes about 250 lines, or any file past 500, becomes a
  folder: its way in in mod.rs, the rest by type and by subject, the tests in tests.rs or tests/.
  No file passes 800 lines, unless it is a plain table.
- A function stays under about 60 lines, most under 40: a longer one is cut into steps, each a
  function named for what it does, so that it reads as a list. A plain table is an exception (a
  `match` of names, one line per field, a list of drawing calls).
- Every item has the least visibility that compiles: private first, then `pub(super)`, then
  `pub(crate)`, and `pub` only when the other crate needs it. A type that must hold to a rule
  (`Machine`, `JobSize`) keeps its fields private and is read through its functions. No
  `#[allow(dead_code)]` to keep unused code: remove it.
- A name says what the thing is, in plain words: no `MOST`, `FAR` or `TABLE` at file level.
- A new module is declared with an ordinary `mod` line in its folder's mod.rs; no `#[path]`
  (the one exception is named above).

## Words

- Code, comments, tests, interface text and published notes speak of Burin only. Don't name
  other CAM products, their makers or their file formats' owners, and don't describe a feature
  as copied from somewhere ("as the original does"). The byte literals that real files contain
  stay as they are.
- Every interface text goes through `crate::i18n`: `tr("Text")`, `tf!("{} of {}", a, b)` for one with
  blanks, `tn!(n, "{n} shape", "{n} shapes")` for one that changes with a number (never "shape(s)"),
  and `tr_in("tool", "Drill")` for an English word that French says in several ways. It has its
  French wording in lang/fr.po (lang/README.md says how). Tests check that none is missing, unused or
  there twice; a new way of asking for a text is named in src/base/i18n/tests/texts.rs.
- Nothing outside src/base/i18n/ asks which language it is in order to choose a wording.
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
  (src/project/doc/file.rs): older versions then refuse it with a clear message instead of losing parts.
