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
web browser is behind `src/platform.rs` in the core, and in `src/ui/desktop.rs` and
`src/ui/web.rs` in the program.

## What each folder holds

| Folder | Holds | Start reading at |
|---|---|---|
| `src/` | What everything else leans on: 2D geometry, curves, sums typed in boxes, fonts, words | `geom.rs`, `bezier.rs`, `i18n.rs` |
| `src/cam/` | Toolpaths, machine files, post processors, feeds and speeds | `toolpath.rs` |
| `src/import/` | Files read in: DXF, SVG, PDF, circuit boards, pictures, reliefs | `dxfin.rs` |
| `src/model3d/` | The 3D model as a grid of heights, carving it, sculpting, solids for CAD | `relief.rs` |
| `src/ui/` | The program: every window, panel and mouse tool | `app.rs`, then `ui.rs` |
| `src/ui/ui_tests/` | Tests that click and drag in the real interface | `../ui_tests.rs` (helpers) |
| `tests/` | Whole-core tests: reference toolpaths, damaged files | `reference.rs` |
| `assets/`, `testdata/` | Post processors and fonts built in; invented test files | |
| `release/`, `relay/`, `site/` | Making the packages, problem reports, the website | `release/build.sh` |

Folders only help finding files. Every module keeps a flat name (`crate::toolpath`), given by a
`#[path]` in `lib.rs` or `main.rs`; whichever of the two names a module is the layer it is in. A
few files in `cam/`, `import/` and `model3d/` belong to the program, because they act on `App`.

## The main pieces

- **`Doc`** (app.rs) is the project: sheets, shapes, layers, 3D components, toolpaths. It is what
  a `.burin` file holds, as JSON headed by a format number. A field added to it needs
  `#[serde(default)]`.
- **`App`** (app.rs) is the program running: the `Doc`, the selection, the open window, the tool
  in hand. Each subject's fields are in a struct of its own (`app.measure`, `app.tool_list`…).
- **Undo** (history.rs): call `app.checkpoint()` before a change; only what differs is kept.
- **A toolpath** goes: settings (`Op`) → `toolpath.rs` works out moves (`recalc.rs` runs it away
  from the window) → `postp.rs` writes the moves as the machine's file → the file is read back
  and compared before it is saved.
- **The 3D model** is a grid of heights seen from above (`relief::Grid`), so it has no undercuts.
- **Wording**: `tr("English")`, French in `fr.rs`.

## Adding a feature

1. Put the calculation in the core, as functions on plain values, with their tests beside them.
2. Give it a state struct of its own in a new file of `src/ui/`, and one field in `App`.
3. Draw its panel there, through `tr`, with a French wording for every text and a picture for
   every choice (`icons.rs`).
4. Start its menu entry in `menus.rs`, and its action in `keys.rs` so that Ctrl+K finds it.
5. Test it by clicking, in `src/ui/ui_tests/`.
6. Add a line to [CHANGELOG.md](CHANGELOG.md) under "Unreleased".
