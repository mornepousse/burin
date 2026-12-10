# Machine files to compare with

`tests/reference.rs` makes a few invented jobs, writes each one as a machine file in several
ways, and compares every file byte for byte with the one kept here. A change that only moves
code about (a split, a rename) must leave them all as they are.

Each file is `<job>.<writer>.txt`:

| Job | Holds |
|---|---|
| `profiles` | outlines: outside with tabs and round leads, inside, the three ramps, a last pass, open lines |
| `pockets` | areas cleared in rings, in rows, adaptively, and after a larger tool; origin in the middle, height zero on the bed |
| `holes` | drilling in pecks with a pause, threads milled inside and outside |
| `carving` | V-carving, prism, chamfer, engraving; cut slowed near tight corners |
| `strokes` | flutes, a texture, a moulding |
| `relief` | a small 3D model roughed and finished, and an outline following it |
| `inches` | a job drawn in inches |

| Writer | Is |
|---|---|
| `own` | Burin's own G-code, in the job's unit, straight moves only |
| `own-arcs-other-unit` | the same in the other unit, with arcs and a corner tolerance |
| `linuxcnc`, `fanuc-inch`, `shopbot-mm`, `sinumerik-mm` | the post processor files of those names in `assets/posts` |
| `planetcnc` | the PlanetCNC file |

When the test fails it names the job, the writer and the first line that differs.

If the change was meant to alter the G-code, write the files again, read what changed with
`git diff`, and commit them with the change:

```sh
BURIN_GOLDEN_UPDATE=1 cargo test --release --test reference
```

The files end in `.txt` whatever the machine would call them, and keep their own line ends.
