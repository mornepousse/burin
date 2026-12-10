# Machine files to compare with

`tests/reference.rs` makes seventeen invented jobs, writes ten of them as a machine file in seven
ways and the other seven in one way (77 files), and compares every file byte for byte with the one kept here. A change that only moves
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
| `pictures` | pictures carved with a V-bit: a picture as grooves and as pencil strokes, and the 3D model seen from above the same two ways |
| `merged` | toolpaths with one tool merged into one: part by part, in the order they were picked, and one taken up again from its fifth cut |
| `kept-arcs` | a path kept with its true arcs: a slot with round ends and a round hole |
| `entries` | outlines: where they start, ramps and leads of every kind, tabs with ramps, the last pass |
| `clearing` | areas where the passes leave corners, bends and narrow ends to clean; rows down a ramp; after two larger tools |
| `flats` | V-carving to a flat bottom, with and without a clearing tool, with an end mill, with a ball nose |
| `surfaces` | the 3D model region by region, in rings, inside shapes, after a larger tool |
| `orders` | many holes, frames and lines, cut in every order |
| `lines` | engraving filled with rings, flutes, a chamfer, a thread, a texture and a moulding in their less usual ways |
| `parts` | toolpaths merged part by part in their own order, and by the shortest way |

The last seven are there for the paths the tool takes, so only `own` writes them.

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
