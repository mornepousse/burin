<div align="center">

<img src="release/burin.png" width="150" alt="The Burin logo: an engraved orange block with a round pocket cut into it">

# Burin

**Design it, then carve it.**

A desktop program to draw parts, prepare toolpaths and write the control files of a CNC machine.

Linux · Windows · Browser · English · Français

**[Website](https://burin.cc/)** ·
**[Download](https://github.com/mornepousse/burin/releases/latest)** ·
**[Try it in your browser](https://burin.cc/app/)** ·
[Version française](README.fr.md)

</div>

![A part carved in Burin's 3D preview, in a beech board](docs/apercu-3d.png)

> [!WARNING]
> **Burin has cut only a few real jobs so far.** A mistake in a cutting file can break a bit or spoil
> a part. Check every file in a simulator, then run it in the air, with the bit well above the material,
> before you cut.

## What it does

| | |
|---|---|
| **Workspaces** | Two of them, switched from the top left: **Design** to draw and model, **Machining** for toolpaths, preview and machine files. Each keeps its panel on the left, opened from a strip of icons along the window's edge, and Burin goes to the right one when you open something of the other |
| **Finding your way** | A light "workshop" look or a dark one; a colour for each family of tools; **Ctrl+K** to find any command by name; a card giving the selection's position, size and layer, typed in directly; a start screen with drawings of recent projects and models to start from (name plaque, coaster, small box) |
| **Draw** | Lines, curves, arcs, circles, ellipses, rectangles, polygons, stars, spirals, text (the computer's fonts, bold, italic, alignment, and 38 single-line fonts for engraving), dimensions, sketch constraints |
| **Edit** | Move, rotate and resize with the mouse (or type an exact value), offset, weld, trim, align, array copies, smooth outlines, a **box maker** (panels jointed with fingers, through tenons or 45° mitres; set-on, slip-on and sliding lids; dividers in slots; handles; screws or bolts with captive nuts), **butterfly keys** across a joint |
| **Organise** | Layers, groups, **pieces** (pick one hole without ungrouping, yet the piece moves as one), **several sheets** per job, nesting that adds sheets, turns parts, puts small parts in the holes of big ones, or fills an outline you choose; pictures brought in to trace listed under the layers, to hide, find or remove |
| **Model** | 3D components, imported reliefs, clipart, sculpting, emboss, two-rail sweep, extrude and weave, copy of the visible model, a component's outline, cutting inside or outside shapes, model Z scale |
| **Machine** | Profile, pocket, drilling, engraving, V-carving, 3D roughing and finishing, prism, texture, moulding, fluting, chamfer |
| **Prepare** | Ramps, leads in and out, tabs, cutting order, merged toolpaths, reusable toolpath templates, two-tool pockets where the small tool clears what the big one can't reach, **adaptive clearing** (the bit never takes more than its stepover), pocket rings spaced evenly up to the middle, optimised groups that choose the order of the cuts and where each starts together, outlines cut right through that end where the most material holds the piece, slowing down in tight corners |
| **Compute** | A sum in any box (`W/2`, `T-0.1`…), and **document variables** (`{thickness}`): toolpath depths follow them when they change |
| **Check** | 3D preview of the cut (rapids, plunges and lifts in their own colours), time estimate, **check before cutting** (zero speeds, tool too short, rapids in the material, tabs too thin, pieces so close that the strip between their cuts is thin or gone, tabs suggested for the pieces that little would hold…), job sheet |
| **Resume** | After a stop, a file that starts again from a chosen pass of a toolpath |
| **Write** | Generic G-code, GRBL, Mach3, PlanetCNC, and your own `.pp` post processors |
| **Exchange** | Reads `.crv3d` projects (shapes, toolpaths, guides, grid, notes) and other programs' G-code, imports SVG, DXF, PDF, Illustrator (.ai), EPS, STL, pictures and circuit boards (Excellon drill files: one layer per drill size; Gerber: copper as outlines, the board edge as lines), exports SVG, EPS, AI, PDF, STL, the parts cut out as STEP solids or as a SolidCraft design you can change (a thickness and a depth parameter, sketches with true arcs), prints through a PDF (paper size, real size over several pages or shrunk to one) |

What's still missing is listed at the end of this page.

## In pictures

<table>
<tr>
<td width="50%"><img src="docs/poignees.png" alt="A selected shape with its size and rotation handles"><br><b>Handles</b>: click the selection to show them. <kbd>Alt</kbd> turns by 15°, <kbd>Shift</kbd> grows from the middle.</td>
<td width="50%"><img src="docs/pieces.png" alt="A piece and its list in the Layers tab"><br><b>Pieces</b>: named, listed, and each can be saved to its own machine file.</td>
</tr>
<tr>
<td><img src="docs/weave.png" alt="Two rings extruded along their outline and woven over and under"><br><b>Extrude and weave</b>: a cross section along one or more rails, over and under where they cross.</td>
<td><img src="docs/sweep.png" alt="Two moulded frames made by a two-rail sweep"><br><b>Two-rail sweep</b>: a moulding swept between pairs of rails.</td>
</tr>
<tr>
<td><img src="docs/adaptive.png" alt="An L-shaped pocket cleared adaptively"><br><b>Adaptive clearing</b>: small steps that never bury the bit, coming down in a helix.</td>
<td><img src="docs/nesting.png" alt="Small circles nested in the holes of two frames"><br><b>Nesting</b>: rows, turns, part in part, extra sheets when one is full.</td>
</tr>
<tr>
<td><img src="docs/preferences.png" alt="The preferences window, with the language and the keys"><br><b>Preferences</b>: English or French, and every key can be changed.</td>
<td><img src="docs/fiche-de-travail.png" alt="A job sheet with the drawing and the material setup"><br><b>Job sheet</b>: the drawing, the material setup and every toolpath on one page.</td>
</tr>
</table>

## Install

Download the file for your computer from the
**[latest release](https://github.com/mornepousse/burin/releases/latest)**. Nothing else is needed.

### Windows

Run `Burin-*-windows-x86_64-setup.exe`: it installs Burin for you alone (no administrator needed), in
the Start menu, opening `.burin` files, and removable from Windows' list of programs. Or run
`Burin-*-windows-x86_64.exe` as it is, with nothing installed. Neither is signed for Windows, so it may
ask for confirmation (`More info > Run anyway`). It has only been tried under Wine and on one Windows 11 PC.

### Linux

```sh
chmod +x Burin-*-x86_64.AppImage
./Burin-*-x86_64.AppImage
```

Then `Help > Add to Applications Menu` puts Burin in your desktop's menu and lets it open `.burin`
files. A project can also be given as an argument, or dropped on the window.

Or install the package for your system, which puts Burin in the menu and updates like the rest:

```sh
sudo apt install ./Burin-*-amd64.deb       # Debian, Ubuntu, Mint
sudo dnf install ./Burin-*-x86_64.rpm      # Fedora (zypper install on openSUSE)
```

### Updates

If you allow it, Burin looks for a new version when it starts. The Windows program and the AppImage then
offer `Update to Burin …` on the start page: the new version is downloaded, checked against the
project's signature (a file it doesn't match is thrown away), and put in place for the next start.
AppImage updaters (AppImageUpdate, Gear Lever…) can update the AppImage too. The `.deb` and `.rpm`
packages show a link to the new version instead; the Mac version too, for now.

### Mac (Apple Silicon)

Unzip `Burin-*-macos-arm64.zip` and drag `Burin.app` into Applications. It isn't signed by Apple, so
the first time right-click it and choose `Open` (or run `xattr -cr /Applications/Burin.app`). It is
built on GitHub's Macs and hasn't been tried on a real Mac yet.

### With Nix

The repository is a flake:

```sh
nix run github:mornepousse/burin          # run it
nix profile install github:mornepousse/burin   # install it, with its menu entry
nix develop                                # a shell with Rust and the libraries, in the repository
```

On NixOS, `inputs.burin.url = "github:mornepousse/burin";` then `inputs.burin.packages.${system}.default`
in `environment.systemPackages`.

### In a browser

**[burin.cc/app](https://burin.cc/app/)** runs Burin in the page.
Nothing is installed and nothing leaves the computer: everything is computed in the page.

What changes compared with the program:

- **Open** goes through the browser's file picker, or by dropping the file on the page.
- **Save** downloads the file: project, machine file, job sheet, picture.
- No automatic copy of unsaved work, no project backups and no crash reports: a browser doesn't let a
  page write to the disk. Save often.
- Toolpaths are worked out away from the page and the 3D picture a little at a time, so the page keeps
  answering, with its progress bar and a Stop that works. It is still slower than the program.
- **Send Feedback** works too, through burin.cc, with no account.
- Settings (language, keys, 3D view) are kept by the browser for this site. On the first visit, the
  language follows the browser's.
- **Print** downloads the PDF, to print from a PDF reader.

`release/web.sh` builds this version into `dist-web/`: a page and its files, to put as they are on any
web host.

### From the source

You need [Rust](https://rustup.rs).

```sh
cargo run --release     # build and start Burin
cargo test --release    # all the tests
```

The tests open no window, even those that click in the interface. Among them,
`crates/burin-cam/tests/reference/` writes the machine files of invented jobs and compares them byte for byte
with the ones kept in `golden/` beside it, so a change that alters the G-code is seen at once.

`release/build.sh` builds the AppImage, the `.exe` and its installer, the `.deb` and the `.rpm` into
`dist/`. It needs only Nix. `release/sign.sh` then signs them with the project's key. `release/site.sh` builds the website into `dist-site/`.

## If something goes wrong

Unsaved work is copied every two minutes and offered at the next start if Burin didn't close properly.

| In the Help menu | |
|---|---|
| **Help Contents** | Nine short pages on each part of the program, offline |
| **Send Feedback** | A problem, an idea or a question |
| **Crash Reports** | What Burin noted when it stopped |
| **Support Details** | The version, the system, the graphics card and the last start, to copy |

**Burin sends nothing on its own.** Reports stay on your computer. If you choose to report a problem,
the form shows exactly what would go; only when you press Send does that text go to the author, through
a small relay on burin.cc that passes it on by mail. A draft on the project's GitHub page, or copying
the text, are the other ways. Your work, its file names and the name of your home folder are never in it.

On its start page, Burin asks once whether to look for a new version each time it starts (also in
Preferences). Only if you say yes does it ask GitHub for the number of the project's latest release, and
show a link when a newer one is out. Nothing about you or your work goes with it.

<img src="docs/retour.png" alt="The window to send feedback" width="640">

## Still missing

- **Real tests:** only a few jobs (profiles and a pocket) have been cut on a real machine so far. Check every file before cutting.
- **Menus:** some entries are still greyed out, mostly 3D modelling tools and views (coloured shaded
  view, wrapped rotary view).
- **Results:** toolpaths are not always the same as those saved in `.crv3d` projects, notably the cutting order and pockets,
  which lift the tool more often.

## The repository

| | |
|---|---|
| `src/` | The program and its interface, in Rust with [egui](https://github.com/emilk/egui) |
| `crates/` | What the program is made of, each part with its tests: `burin-base`, `burin-geometry` (shapes), `burin-model3d` (3D), `burin-cam` (toolpaths), `burin-files` (files of other programs) and `burin-project` |
| `lang/` | What the interface says in each language: [how to correct one or add one](lang/README.md), without programming |
| `testdata/` | One invented project per released version, opened by a test |
| `assets/` | The post processors and fonts that come with Burin |
| `release/` | The logo and the scripts that build the programs, the web version and the website |
| `site/` | The website's page |
| `relay/` | The small relay that passes problem reports on by mail |
| `docs/` | The pictures on this page |

[ARCHITECTURE.md](ARCHITECTURE.md) says how the code is put together, and [CLAUDE.md](CLAUDE.md)
gives the rules for changing it.

No real job file is included: `.gitignore` keeps projects and machine files out.

## Licence

Burin is free software, under the [GNU General Public License, version 3 or later](LICENSE)
(GPL-3.0-or-later). You may use, study, share and change it; if you share a changed version, you share
its source under the same licence. The list of the libraries used and their licences comes with every
release, in `THIRD-PARTY.txt`.
