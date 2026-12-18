# Working on Burin

Burin is a CAM program in Rust (eframe/egui 0.38): native for Linux, Windows and macOS, and a
web version (wasm32). [ARCHITECTURE.md](ARCHITECTURE.md) says how it is put
together. These rules hold for every change, whoever makes it.

## Checks before a commit

```sh
cargo build --release                                     # the program
cargo build                                               # the debug build
cargo test --release                                      # all tests pass, none skipped to get there
cargo check --release --target wasm32-unknown-unknown     # the web version still compiles
cargo clippy --release --all-targets                      # says nothing; an #[allow] only with its reason beside it
cargo fmt --all --check                                   # rustfmt.toml: 140 columns
```

A picture of a screen: `target/release/burin --open <state> --screenshot out.png`, with
`XDG_CONFIG_HOME` set to an empty temporary folder so no settings of this computer leak in. The
states are in the `SCREENS` table (src/ui/states/mod.rs), each with a function of its own.

## How the code is laid out

- Burin is a workspace of seven crates: the program `burin` at the root (src/main.rs and src/ui/) and the
  core, six libraries in crates/, each using only those before it: burin-base (words, platform,
  sums), burin-geometry (shapes, curves, fonts), burin-model3d (3D model, solids), burin-cam (toolpaths,
  machine files, rates), burin-files (files read in and written out), burin-project (what a project is and
  what can be worked out about it: shapes, sheets, rules, undo, the saved file). The compiler refuses
  any other link: code two crates need goes in the lower one. None of the core knows `App` or egui; when it
  needs a small function that lives in an interface file, move the function into the core; don't
  call across.
- A library from elsewhere that one crate uses is in that crate's Cargo.toml; one that several use has its
  version in the root's `[workspace.dependencies]`. Burin's own version is in the root's
  `[workspace.package]` only.
- In the program, src/ui/ has the window and every `impl App` file, with sub-folders app/ (`App` and
  its objects), drawing/, toolpaths/, model/ and files/; what the whole window leans on (menus, widgets,
  settings) stays in src/ui/ itself. A file that acts on `App` goes under src/ui/, whatever its
  subject.
- The folders are the module tree: crates/burin-cam/src/nest/rows.rs is `burin_cam::nest::rows`
  (`crate::nest::rows` within burin-cam), src/ui/drawing/canvas/mod.rs is `crate::ui::drawing::canvas`. The
  program imports the core's modules at its root, in src/main.rs: `burin_geometry::geom` is
  `crate::geom` in the program, `burin_cam` is `crate::cam`. No crate gives out another's types again: each
  names the crate they come from. A new file is named in its folder's mod.rs (src/ui/mod.rs is also
  the window's frame). No `#[path]`, except the one in src/ui/ui_tests/mod.rs that shares
  crates/burin-files/tests/damage/ with the tests of burin-files.
- The interface tests sit in src/ui/ui_tests/, one folder per subject (drawing, toolpaths,
  preview3d, sheets, files, interface); the helpers they share (`harness`, `click`, `drag`…)
  stay in src/ui/ui_tests/mod.rs, and the jobs set up for them in shape_setups.rs and
  toolpath_setups.rs beside it. A new test goes in its subject's folder.
  Tests of `App` without clicks are in src/ui/app_tests/, one file per subject. Tests of a crate from outside are in its tests/:
  burin-cam's reference/ (machine files), burin-files's damaged.rs (damaged files).
- A crate's `#[cfg(test)]` code is only compiled for its own tests, not when those of another crate
  run. Helpers both need are compiled always (see `burin_files::import::crv3d::tests`), and the core never
  asks `cfg!(test)`: tests choose their language with `set_language_here`, and only the
  program's `main` asks for the fonts installed on the computer.
  So a guard that keeps tests from opening windows or starting programs belongs in the
  program, not the core: file dialogs are swapped for a silent one by `mod platform` in
  src/main.rs. Tests must never put a window on the person's screen.
- `App` (src/ui/app/) holds ten objects, each in the file named after it, and gets no field of its
  own. A new feature adds one field, of its own state type, to the object it belongs to (never to `Work`
  unless it is the project, the selection or a message), and its calculation lives in the core without
  egui. A new method goes on that object and is handed what else it needs (`&Work`,
  `&mut WindowLayout`…), two other objects at most; one that needs more goes on `App`. No object keeps
  another, there is no struct that holds them all to be passed around, and `App` has no
  forwarders: those that tests need are in src/ui/app/for_tests/. src/ui/app/size_tests.rs fails when
  `App` or an object grows past its number of fields or methods. What only reads or changes the project (`Doc`,
  its shapes, its rules) goes in burin-project, on the type it is about; the `App` method keeps
  the selection, the step of undo and what is said.
- Structure changes (moving, splitting, renaming) change no behaviour: same windows, same
  G-code byte for byte, same saved files. One structure step per commit, never mixed with a
  new feature.
- For anything touching the toolpaths or the writers of machine files (crates/burin-cam/): its tests/reference/
  compares the machine files of invented jobs byte for byte with the 77 kept in tests/golden/ beside it.
  A structure change leaves them all as they are. When a change is meant to alter the G-code,
  write them again (`BURIN_GOLDEN_UPDATE=1 cargo test --release --test reference`), read the
  whole `git diff` of crates/burin-cam/tests/golden/, and commit the files with the change, saying in the message
  what changed in them (see the README.md there).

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
  `pub(crate)`, and `pub` only when another crate needs it. A type that must hold to a rule
  (`Machine`, `JobSize`) keeps its fields private and is read through its functions. No
  `#[allow(dead_code)]` to keep unused code: remove it.
- A name says what the thing is, in plain words: no `MOST`, `FAR` or `TABLE` at file level.
- Burin never stops on its own: outside the tests, no `unwrap()`, `expect()`, `panic!` or
  `unreachable!` (clippy warns, set in Cargo.toml and clippy.toml). A value that "is always there"
  is taken with `if let`, `let ... else`, `?` or a sensible fallback. The few places meant to stop
  (the `--open` screens in src/ui/states/, `--test-crash`, build.rs) say why in an `allow`.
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
  there twice; a new way of asking for a text is named in crates/burin-base/src/i18n/tests/texts.rs.
- Nothing outside crates/burin-base/src/i18n/ asks which language it is in order to choose a wording.
- Interface text is for people who don't code: plain words, no jargon.

## Files and data from elsewhere

A file someone sends, a project from the internet, a request reaching the relay: anything Burin did not
write itself is written by someone who may want to harm the person using it. A security review found
each rule below broken at least once.

- Text read from a file (a toolpath's or tool's name, a note, a layer name) is data. Before it goes into
  a line-based output (a machine file, a script, a mail), it goes through one shared cleaning function:
  line breaks and other control characters become spaces, and the output's comment marks are made
  harmless. A line break in a name must never start a machine command.
- A reader's limit counts what it makes (points, bytes, copies, all of the file together), never only
  what it reads (entities, objects). It is checked before the memory is taken. Nested copies (blocks,
  `use`, inserts) multiply: count the product. A reader that stops at its limit says what it left out.
- No loop over a file's parts may grow with the square of the file: no full rescan per item.
- Slicing with offsets read from a file is checked first (`get`, never `[a..b]` on a file's numbers).
- A path stored in a project or an imported file is not opened as it is: no network or device path
  (`\\server\share`, `\\?\`, `/dev/…`), a regular file only, its size capped. Prefer the bytes kept in the
  project. Nothing is read from such a path before the person asks for it.
- Another program is started by its full path, never by a bare name (Windows looks first in the
  program's own folder).
- A temporary file is created new (`create_new`) in a folder of its own that only this user can open,
  with a name nobody can guess, and removed when done. Never a fixed name in a shared `/tmp`.
- A secret (a token, a key) never goes on a command line, where other users of the computer see it:
  through a file only its owner can read, or standard input.
- What leaves the computer (problem reports) carries no name of the person's files, layers or pieces.
- A check that compares Burin's output with what it should be compares every move, rapid ones too.
- The relay is open to the whole internet: limits are shared by all its instances, count by network
  (IPv6 by /64), have a total per hour and per day, and the relay answers only Burin's own pages.
- A new reader or writer comes with a test that feeds it a small hostile file (a huge copy count, a
  name with a line break, a path to a device) and checks that Burin stays up and the output stays clean.

## Privacy

- No real customer job, file name or person's name in code, tests or test files. Test shapes
  are invented.
- No absolute paths of a computer, no e-mail addresses, no host names in anything committed or
  built. Release builds remap paths (see release/).
- Files listed under "Working notes" in .gitignore stay on the computer they were written on.

## Commits and publishing

- Commit author: `mornepousse <48982737+mornepousse@users.noreply.github.com>`.
- Nothing is pushed or released unless the person asks for it.
- A release raises only the last number of the version: 0.22.0, then 0.22.1, 0.22.2 … 0.22.13. The
  middle number goes up only when the person asks for it.
- At each release, turn "Unreleased" in CHANGELOG.md into the version, and add the version's sample project to testdata/ (see testdata/README.md).
- When a project saved by this Burin can't be read right by an older one, raise `FORMAT`
  (crates/burin-project/src/doc/file.rs): older versions then refuse it with a clear message instead of losing parts.
