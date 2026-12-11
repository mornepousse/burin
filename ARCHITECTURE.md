# How Burin is put together

One page to find your way. The rules for changing things are in [CLAUDE.md](CLAUDE.md).

## The program and its crates

Burin is seven crates in one workspace, as a solution holds several projects: the program, at the
root of the repository, and six libraries, in `crates/`. Each uses those under it and no other: its
Cargo.toml names them, and the compiler refuses the rest.

```
src/                    the program `burin`: windows, mouse, menus, settings        egui, eframe
crates/burin-project/   the project: shapes, sheets, rules, undo, the saved file
crates/burin-files/     files of other programs, read in and written out
crates/burin-cam/       machining: toolpaths, machine files, rates, nesting, codes to cut
crates/burin-model3d/   heights, components, solids, triangles
crates/burin-geometry/  flat shapes, curves, curves fitted to points, letters
crates/burin-base/      languages, computer or browser, sums typed in boxes, spelling
```

The six libraries are the core. None of them knows `App`, egui, or where settings are kept. What differs between a computer and a web browser is behind
`crates/burin-base/src/platform/` in the core, and in `src/ui/desktop.rs` and `src/ui/web.rs` in the
program.

The `Cargo.toml` at the root holds what they share: the version (written there only), the versions
of the libraries from elsewhere that several use, the compiler's warnings and the ways of building.

## What each folder holds

| Folder | Holds | Start reading at |
|---|---|---|
| `crates/burin-base/src/` | What everything else leans on: the languages, what differs between a computer and a browser, sums typed in boxes, spelling | `i18n/mod.rs`, `platform/mod.rs` |
| `crates/burin-geometry/src/` | Flat shapes (`geom`, its `regions` put together and cut out), curves (`bezier`), curves fitted to points (`fit`), letters (`fonts`) | `geom/mod.rs`, `bezier/mod.rs` |
| `crates/burin-model3d/src/` | The 3D model as a grid of heights, carving it, solids for CAD, models made of triangles | `relief/mod.rs` |
| `crates/burin-cam/src/` | Toolpaths, machine files, post processors, feeds and speeds, nesting, arcs fitted to moves, codes to cut (QR codes, bar codes) | `toolpath/mod.rs` |
| `crates/burin-cam/src/toolpath/` | The parts of the toolpath engine, a folder per kind of cut (profiles, pockets, V-carving, the 3D model…) and one for Burin's own G-code writer, a file per type (`Op`, `Tool`, `Machine`…), and the engine's tests | `profile/mod.rs` |
| `crates/burin-files/src/import/` | Files read in: DXF, SVG, PDF, circuit boards, 3D models, .crv3d projects | `dxfin/mod.rs` |
| `crates/burin-files/src/export/` | Files written for other programs: SVG, DXF, EPS, AI, PDF, STL | `mod.rs` |
| `crates/burin-project/src/` | The project: shapes, sheets, the drawing's rules and their solver, undo, the saved file; no window | `doc/mod.rs`, `vector.rs` |
| `src/ui/` | The program: the window's frame, menus, widgets, settings | `mod.rs` |
| `src/ui/app/` | `App` and the objects it is made of, a file each | `mod.rs`, then `work.rs` |
| `src/ui/drawing/` | The 2D view, its mouse tools, the forms that make and change shapes | `canvas/mod.rs` |
| `src/ui/toolpaths/` | The toolpath list and forms, working them out, the carve preview, tools, machines | `toolpath_ops.rs` |
| `src/ui/model/` | The 3D view, the component list, shaping and sculpting | `view3d/mod.rs` |
| `src/ui/files/` | New, open, save, import, print, templates, the copies kept in case of trouble | `project_io/mod.rs` |
| `src/ui/ui_tests/` | Tests that click and drag in the real interface | `../ui_tests.rs` (helpers) |
| `crates/burin-cam/tests/` | Machine files compared with the 77 kept in `golden/` | `reference.rs`, `golden/README.md` |
| `crates/burin-files/tests/` | Damaged files given to every reader; `damage/` has the ways of damaging one, shared with the program's tests | `damaged.rs` |
| `tests/frames/` | What the program's recorded sessions showed, compared with what it shows now | |
| `assets/` | The post processors and fonts built into the program | |
| `testdata/` | One invented project per released version | `README.md` |
| `release/`, `relay/`, `site/` | Making the packages, passing on problem reports, the website | `release/build.sh` |
| `docs/` | The pictures of the README | |

The folders are the module tree: a file's path is its module's path. `crates/burin-cam/src/nest/rows.rs`
is `burin_cam::nest::rows` (`crate::nest::rows` within burin-cam), `src/ui/drawing/canvas/mod.rs` is
`crate::ui::drawing::canvas`, and each folder's `mod.rs` names its files, as a crate's `lib.rs` does. A
type that matters is in the file named after it. A file that acts on `App` is under `src/ui/` even when
its subject is toolpaths or the 3D model. The program imports the core's modules at its root
(`src/main.rs`): `burin_geometry::geom` is `crate::geom` in the program, `burin_cam` is `crate::cam`.

## The main pieces

- **`Doc`** (burin-project, a file per type) is the project: sheets, shapes, layers, 3D components, toolpaths. It is
  what a `.burin` file holds, as JSON headed by a format number. A field added to it needs
  `#[serde(default)]`. What is done to one subject is on that subject's type (`Shapes`, `Toolpaths`,
  `Variables`, `Sheets`, `Pieces`…), not on `Doc`, which hands them out: `doc.vectors` is a
  `Shapes`, `doc.sheets()` a `Sheets`.
- **`App`** (ui/app/mod.rs) is the program running. It holds ten objects and no field of its own; see
  "The objects of `App`" below.
- **Undo** (src/ui/files/project_io/history.rs and burin-project/src/history.rs): call `work.checkpoint()` before a change; only what differs is kept.
- **From a drawing to a machine file**: the shapes chosen and the settings of the form make an
  `Op` → `generate` in `burin-cam/src/toolpath/mod.rs` works out the moves (`Move`), with the files of
  `burin-cam/src/toolpath/` for each kind of cut; it refuses heights and numbers no machine could run
  (`ui/toolpaths/toolpath_ops.rs` starts it, `ui/toolpaths/recalc/` runs it away from the
  window) → one of two writers turns the moves into the machine's file: Burin's own G-code
  (`burin-cam/src/toolpath/output/`) or a post processor file (`burin-cam/src/postp/`, the built-in ones listed in
  `burin-cam/src/postp/library.rs`); `ui/sheets_output.rs` chooses
  and `ui/toolpaths/save_form/` is the form → before saving, `ui/toolpaths/checks/` reads
  the file back (`burin-cam/src/gcodein.rs`) and checks that it goes where the toolpath does.
- **The 3D model** is a grid of heights seen from above (`model3d::relief::Grid`), so it has no
  undercuts.
- **Wording**: the code asks for a text by its English (`tr("Save")`, and `tf!`, `tn!`, `tr_in`),
  and `burin-base/src/i18n/` finds it in the language in use. The wordings are in `lang/`, a file per language built
  into the program (`lang/fr.po`); `burin-base/src/i18n/list.rs` is the list of languages, the one place to add to.

## The objects of `App`

| Object | Field | What it owns |
|---|---|---|
| `Work` | `work` | The project (`doc`), its steps of undo, its file, its 3D model; what is chosen in it (`selection`); what there is to tell the person (`notices`) |
| `DrawingBoard` | `drawing` | The 2D view, the tool in hand, the form on the left, the rules, guides and pictures |
| `Clipboard` | `clipboard` | Copy and paste |
| `ShapeForms` | `shape_forms` | What the forms that make and change shapes remember |
| `ShapeWindows` | `shape_windows` | The windows about shapes: codes, plates, variables, spelling, clipart… |
| `Model3d` | `model3d` | The 3D view, shaping and sculpting, the preview of the carving |
| `Machining` | `machining` | The panel on the right, tools, machines, file formats, working toolpaths out |
| `ProjectFiles` | `files` | Recent projects, templates, recovery, backups, importing, printing |
| `HelpAndKeys` | `help` | Keys, preferences, the command search, help, reports |
| `WindowLayout` | `layout` | Which screen, workspace, panels and views show |

A method is on the object it is about, and is handed what else it needs, two other objects at the
most:

```rust
impl DrawingBoard {
    fn start_xform(&mut self, work: &Work, layout: &mut WindowLayout, kind: Xform) { … }
}
// from App:
self.drawing.start_xform(&self.work, &mut self.layout, kind);
```

The signature says what it can change: `&Work` is read, `&mut WindowLayout` is changed, nothing else
is touched. No object holds another. `Work` is handed nearly everywhere, so it knows no window and
its fields are kept to a list by a test. What needs three other objects or more stays on `App`: the
frame, the menus, the keys, undo, opening and closing a project. Most methods are still on `App`,
and move as their subject is worked on.

## Where the tests are

- Beside the code: a `mod tests` at the foot of a file tests that file, a tests.rs tests its folder.
  The toolpath engine's are in `crates/burin-cam/src/toolpath/tests/`.
- `crates/burin-cam/tests/reference.rs` writes the machine files of 17 invented jobs, in one way or seven, and compares
  each byte for byte with the one kept in `golden/` beside it. It is what shows that a change of
  structure changed nothing, and what a change of the G-code is read from.
- `crates/burin-files/tests/damaged.rs` gives every reader files cut short, changed at random and full of absurd
  numbers: none may stop Burin.
- `src/ui/app_tests.rs` tests the program's state without clicking, and opens the sample
  project of every released version (`testdata/`).
- `src/ui/app/for_tests.rs` has the few calls tests make on `App` that the program makes on its parts.
- `src/ui/ui_tests/` clicks and drags in the real interface, one folder per subject;
  `src/ui/monkey/` does random things and checks that Burin never falls over.

## Adding a feature

1. Put the calculation in the core, in the lowest crate that has what it needs, as functions on plain values, with their tests beside them.
   Every file follows one order inside: see "How a file is laid out" in [CLAUDE.md](CLAUDE.md).
2. Give it a state struct of its own in a new file under `src/ui/` (in its subject's folder when
   there is one), named in that folder's `mod.rs`, and one field in the object of `App` it belongs to
   (a form or tool of the drawing in `DrawingBoard`, something about cutting in `Machining`…).
3. Draw its panel there, through `tr`, with a French wording in `lang/fr.po` for every text and a picture for
   every choice (`icons/`).
4. Start its menu entry in `menus/`, and its action in `keys/` so that Ctrl+K finds it.
5. Test it by clicking, in `src/ui/ui_tests/`.
6. Add a line to [CHANGELOG.md](CHANGELOG.md) under "Unreleased".
