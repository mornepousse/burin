# How Burin is put together

One page to find your way. The rules for changing things are in [CLAUDE.md](CLAUDE.md).

## Two layers

```
src/main.rs   the program (binary `burin`)     windows, mouse, menus, settings   egui, eframe
     │ uses
src/lib.rs    the core (library `burin`)       shapes, toolpaths, files, 3D      no window at all
```

The core never calls the program: it is compiled on its own, so the compiler refuses it. It knows
nothing of `App`, of egui, or of where settings are kept. What differs between a computer and a
web browser is behind `src/base/platform/` in the core, and in `src/ui/desktop.rs` and
`src/ui/web.rs` in the program.

The core itself is made of layers, each a folder. A layer uses those under it, never one above:
`tests/layers.rs` fails when one does.

```
src/files/      files of other programs, read in and written out
src/cam/        machining: toolpaths, machine files, rates, nesting, codes to cut
src/model3d/    heights, components, solids, triangles
src/geometry/   flat shapes, curves, curves fitted to points, letters
src/base/       languages, computer or browser, sums typed in boxes, spelling
```

## What each folder holds

| Folder | Holds | Start reading at |
|---|---|---|
| `src/base/` | What everything else leans on: the languages, what differs between a computer and a browser, sums typed in boxes, spelling | `i18n/mod.rs`, `platform/mod.rs` |
| `src/geometry/` | Flat shapes (`geom`, its `regions` put together and cut out), curves (`bezier`), curves fitted to points (`fit`), letters (`fonts`) | `geom/mod.rs`, `bezier/mod.rs` |
| `src/model3d/` | The 3D model as a grid of heights, carving it, solids for CAD, models made of triangles | `relief/mod.rs` |
| `src/cam/` | Toolpaths, machine files, post processors, feeds and speeds, nesting, arcs fitted to moves, codes to cut (QR codes, bar codes) | `toolpath/mod.rs` |
| `src/cam/toolpath/` | The parts of the toolpath engine, a folder per kind of cut (profiles, pockets, V-carving, the 3D model…) and one for Burin's own G-code writer, a file per type (`Op`, `Tool`, `Machine`…), and the engine's tests | `profile/mod.rs` |
| `src/files/import/` | Files read in: DXF, SVG, PDF, circuit boards, 3D models, .crv3d projects | `dxfin/mod.rs` |
| `src/files/export/` | Files written for other programs: SVG, DXF, EPS, AI, PDF, STL | `mod.rs` |
| `src/project/` | The project: shapes, sheets, the drawing's rules and their solver, undo, the saved file; no window | `doc/mod.rs`, `vector.rs` |
| `src/ui/` | The program: the window's frame, menus, widgets, settings | `mod.rs` |
| `src/ui/app/` | `App` and the objects it is made of, a file each | `mod.rs`, then `work.rs` |
| `src/ui/drawing/` | The 2D view, its mouse tools, the forms that make and change shapes | `canvas/mod.rs` |
| `src/ui/toolpaths/` | The toolpath list and forms, working them out, the carve preview, tools, machines | `toolpath_ops.rs` |
| `src/ui/model/` | The 3D view, the component list, shaping and sculpting | `view3d/mod.rs` |
| `src/ui/files/` | New, open, save, import, print, templates, the copies kept in case of trouble | `project_io/mod.rs` |
| `src/ui/ui_tests/` | Tests that click and drag in the real interface | `../ui_tests.rs` (helpers) |
| `tests/` | Tests of the whole core: machine files compared with kept ones, damaged files | `reference.rs` |
| `tests/golden/` | The 77 machine files the reference test compares with | `README.md` |
| `tests/damage/` | The ways of damaging a file, shared by the core's tests and the program's | `mod.rs` |
| `assets/` | The post processors and fonts built into the program | |
| `testdata/` | One invented project per released version | `README.md` |
| `release/`, `relay/`, `site/` | Making the packages, passing on problem reports, the website | `release/build.sh` |
| `docs/` | The pictures of the README | |

The folders are the module tree: a file's path is its module's path. `src/cam/nest/rows.rs` is
`crate::cam::nest::rows`, `src/ui/drawing/canvas/mod.rs` is `crate::ui::drawing::canvas`, and each
folder's `mod.rs` names its files. A type that matters is in the file named after it. Every folder belongs to one layer: `base/`, `geometry/`, `model3d/`,
`cam/`, `files/` and `project/` are the core's, `main.rs` and `ui/` are the program. A
file that acts on `App` is under `ui/` even when its subject is toolpaths or the 3D model. The
program imports the core's modules at its root, without their layer: `crate::geometry::geom` in
the core is `crate::geom` in the program.

## The main pieces

- **`Doc`** (project/, a file per type) is the project: sheets, shapes, layers, 3D components, toolpaths. It is
  what a `.burin` file holds, as JSON headed by a format number. A field added to it needs
  `#[serde(default)]`. What is done to one subject is on that subject's type (`Shapes`, `Toolpaths`,
  `Variables`, `Sheets`, `Pieces`…), not on `Doc`, which hands them out: `doc.vectors` is a
  `Shapes`, `doc.sheets()` a `Sheets`.
- **`App`** (ui/app/mod.rs) is the program running. It holds ten objects and no field of its own; see
  "The objects of `App`" below.
- **Undo** (ui/files/project_io/history.rs and project/history.rs): call `work.checkpoint()` before a change; only what differs is kept.
- **From a drawing to a machine file**: the shapes chosen and the settings of the form make an
  `Op` → `generate` in `cam/toolpath/mod.rs` works out the moves (`Move`), with the files of
  `cam/toolpath/` for each kind of cut; it refuses heights and numbers no machine could run
  (`ui/toolpaths/toolpath_ops.rs` starts it, `ui/toolpaths/recalc/` runs it away from the
  window) → one of two writers turns the moves into the machine's file: Burin's own G-code
  (`cam/toolpath/output/`) or a post processor file (`cam/postp/`, the built-in ones listed in
  `cam/postp/library.rs`); `ui/sheets_output.rs` chooses
  and `ui/toolpaths/save_form/` is the form → before saving, `ui/toolpaths/checks/` reads
  the file back (`cam/gcodein.rs`) and checks that it goes where the toolpath does.
- **The 3D model** is a grid of heights seen from above (`model3d::relief::Grid`), so it has no
  undercuts.
- **Wording**: the code asks for a text by its English (`tr("Save")`, and `tf!`, `tn!`, `tr_in`),
  and `base/i18n/` finds it in the language in use. The wordings are in `lang/`, a file per language built
  into the program (`lang/fr.po`); `base/i18n/list.rs` is the list of languages, the one place to add to.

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
  The toolpath engine's are in `src/cam/toolpath/tests/`.
- `tests/reference.rs` writes the machine files of 17 invented jobs, in one way or seven, and compares
  each byte for byte with the one kept in `tests/golden/`. It is what shows that a change of
  structure changed nothing, and what a change of the G-code is read from.
- `tests/layers.rs` reads the code and fails when a layer of the core names one above it.
- `tests/damaged.rs` gives every reader files cut short, changed at random and full of absurd
  numbers: none may stop Burin.
- `src/ui/app_tests.rs` tests the program's state without clicking, and opens the sample
  project of every released version (`testdata/`).
- `src/ui/app/for_tests.rs` has the few calls tests make on `App` that the program makes on its parts.
- `src/ui/ui_tests/` clicks and drags in the real interface, one folder per subject;
  `src/ui/monkey/` does random things and checks that Burin never falls over.

## Adding a feature

1. Put the calculation in the core, as functions on plain values, with their tests beside them.
   Every file follows one order inside: see "How a file is laid out" in [CLAUDE.md](CLAUDE.md).
2. Give it a state struct of its own in a new file under `src/ui/` (in its subject's folder when
   there is one), named in that folder's `mod.rs`, and one field in the object of `App` it belongs to
   (a form or tool of the drawing in `DrawingBoard`, something about cutting in `Machining`…).
3. Draw its panel there, through `tr`, with a French wording in `lang/fr.po` for every text and a picture for
   every choice (`icons/`).
4. Start its menu entry in `menus/`, and its action in `keys/` so that Ctrl+K finds it.
5. Test it by clicking, in `src/ui/ui_tests/`.
6. Add a line to [CHANGELOG.md](CHANGELOG.md) under "Unreleased".
