# Changes

What changed for the people who use Burin, newest first. Every version is on the
[releases page](https://github.com/mornepousse/burin/releases). Only a few real jobs have been
cut with Burin so far: check every file in a simulator, then run it in the air, before you cut.

## Unreleased

**A Make tab, for things ready to make.** A fifth tab on the left shows models of things to cut on the
router, in families, each with a picture of its pieces. Choose one, set its sizes, and see its pieces
change as you type; the board, the cutter and the joint play are set once at the top. Place on the
Sheet puts the pieces on a layer of their own, each named, with toolpaths that drill their holes, and
opens a profile that cuts them out. One undo takes it all back. The first model is a plate with holes
in a grid, in a circle or to mount a fan, and shows only the settings of the pattern chosen. In the
Boxes family, beside the box maker, is a box with no top and no front, its base, back and sides jointed
with fingers. More will come.

**Trays, boxes and shelves to keep things in.** The Storage family of the Make tab has twelve models: a tray
cut into compartments by crossing dividers, a tray with loose dividers that slide into grooves, slanted and
stepped trays, a card holder, a drill bit box with graduated holes, a pen holder, a paint pot box, a storage
shelf, a spice rack, a tin rack and a bottle stand. Their boards go together with fingers, tabs through
slots, or half-laps, with the cutter's reliefs already in the corners.

**Things to hang on the wall.** The On the Wall family of the Make tab has twelve models: a key holder, a coat
hook, a chisel and file holder, a bar for pliers, a holder for flat wrenches, a roll holder, an open shelf rack
with lips, a shelf with open slots for tools, steps with holes for screwdrivers, a pegboard with hooks that fit
its slots, a bin to screw to the wall, and a seat for a caliper. Every model has two screw holes near the top
of its back, as wide as you say, with a pocket for each screw head if you want one. The bin is jointed with fingers
and takes the Assembly options; its level top lets a second bin stand on it.

**For the house and the workshop.** The Home and Workshop family of the Make tab has sixteen models: a bird house, a
feeder for fat balls, a desk sign, a photo frame with a mat, a frame for an engraved plate, a book stand, a laptop
stand, a phone stand, a leaflet display, a shadow box for lit paper layers, a clock face with its marks and numbers
engraved, a coin bank like a safe, a ramp over a step, a drill gauge, a stand for drills of several heights and a
spool. Nothing is cut at an angle: a roof or a board that leans lies on a slope and is held by tabs through slots,
and the boxes are jointed with fingers at right angles. Pocket and engraving are used for recesses and writing.

**Mechanical parts.** The Mechanical Parts family of the Make tab has ten models: the plate with holes, which now
also takes the screws and round opening of a stepper motor (28, 35, 42 or 57 mm across), a gear with straight
teeth and if you want a second one that turns with it, a pulley for a toothed belt with its flanges, a knob with
scoops round its edge and a wavy knob, each with its bolt hole and a pocket for the bolt head, an L beam and a Z or
U beam jointed with fingers, a bracket for a stepper motor with a slotted back plate and two gussets, a front
panel with a row of round holes, a window and screw holes, and a big panel made of parts joined by dovetails.
Everything is cut flat in the board: a space between two teeth, a groove, a scoop or a wave that the cutter
can't get into is refused, with how narrow it is, instead of being drawn.

**Games.** The Games family of the Make tab has five models. A dice tower: dice bounce down ramps that slope one way
then the other and come out into a tray; each ramp is a board set at a slant, held by tabs drawn square to the board
through slots, so everything is still cut flat. A dice box with a plate of hexagonal holes for seven dice and a lid
that lifts off, kept in place by a rim. The seven shapes made of four squares, as blocks of glued layers, whole or
hollow, under the name Block Puzzle Pieces. The Royal Game of Ur: the board with its squares scooped out and its
rosettes engraved, the tokens and the throwing sticks. A jigsaw puzzle whose knobs are big, because a round
cutter must go into every neck and under every head; each piece is cut once round and the play sets how they fit.
A model that would need a living hinge or a bevel is left out.

**Boxes.** The Boxes family of the Make tab has ten more models next to the box window. A box with angled ends and a
polygonal box of three to twelve sides: every wall stands by tabs in slots of the floor, and since a flat cut can't
make a mitre, the walls meet at the inside corners and leave a gap on the outside, which grows as the angle between
two walls gets sharper. A box whose lid slides in grooves of the two sides, the lid's edges thinned to a tongue that
runs in the groove with the play. A drawer with its case, fitting with the play on every side. A stackable crate with
a hand hole in each end. A box in two parts, the lid sliding down over the base. A half box with triangular supports,
for a bookend or a shelf. A box with four corners of different heights, which has no lid. An electronics box whose
lid is screwed into blocks in the corners, with holes in the floor. A notes holder with a rounded opening in the front
of each compartment. Angled finger joints and bevels are left out: everything is cut flat, at right angles.

**The Make tab reads as a list.** Models are rows with a name, a line about what they are and a picture of
their pieces packed into a near-square block, instead of thin white strips with names cut mid-word. The
preview of the pieces is always inside the tab, and taller when the tab is narrow; a setting's name wraps
rather than push its number box out of the tab.

**Screws, bolts and handles on every jointed model.** Under the board and cutter, an Assembly block appears for any
model whose pieces go together with fingers: screw holes in every finger, as wide as you say, or metric bolts
with their nut held in a T-shaped slot in the piece they go into; the width the fingers should be, instead of
each model's own count; and, on the models that have walls for it (the open-front box, the compartment, divider,
slanted and stepped trays and the card holder), a handle: a hand hole, a raised handle whose bump rises from the
top of the wall, or a finger notch. What doesn't fit says why. The values are kept from one model to the next, and
a model left alone is cut exactly as before.

**Stackable models, and pieces longer than the sheet.** Two more choices in the Assembly block of the Make tab. Stackable
(on the open-front box, the compartment and divider trays, the paint box and the pen holder) gives
the walls feet under them and matching recesses in their tops, so a second identical model sits in the first and can't
slide; the feet are two boards long and half a board deep, with sloped sides, and the recesses leave the joint play. Split
pieces longer than cuts any piece longer than the length you give (the sheet's longer side to start) across, into parts
joined by a row of dovetails in the plane of the board, named "Side part 1/2": the cut goes where the piece is straight,
and it is refused, naming the piece, when no line across it is free of holes, slots and fingers. Both are off to start with.

**Calculating a toolpath stays in the view you are in.** Burin no longer jumps to the 3D view and its
simulation when a toolpath is made. Tick "Open 3D View After Calculating" in the Toolpaths menu to have it
do so again; the choice is kept.

**Menus taller than the window scroll.** On a small screen, or one scaled up, the last entries of a
menu (the Toolpaths menu, for one) were cut off at the bottom of the window. A menu now stops at the
edge and scrolls with the mouse wheel.

**A pocket with a large cutter keeps off round islands.** With a large tool, the strokes that go back
for places the passes missed could come a hundredth of a millimetre or two nearer a round island than
the tool's radius. They now keep within half the toolpath's tolerance, like the adaptive cuts.

**On the Wall, put right.** The wall bin's smallest width, depth and height are now sizes it can really be made at
(96, 68 and 68 mm with a 6 mm cutter and an 18 mm board); they were always refused, as were the smallest values of
settings of the wall hook, the holders for chisels, pliers, flat wrenches, rolls and slotted tools, the wall stairs, the
pegboard and the caliper holder: each now starts at a value that builds with a 6 mm cutter. The wall stairs have a
setting for the longest blade, and refuse one longer than the space between steps and a board. The holder for flat
wrenches says "flat wrenches" everywhere in French.

**For the house and the workshop, put right.** The photo frame's mat is a layer of its own in front of the spacer, so the
photograph keeps the whole depth of its opening. A bird house whose wall has no top corners is refused instead of being
made without a gable. The drill gauge's plate is as wide as its longest label, and its smallest size is any the cutter can
cut, down to 1 mm. The shadow box's back panel is held by tabs through slots in the walls, behind the layers. The laptop stand's braces have
shoulders that stop them against the sides. The ramp's wall is lower, so the slope board rests on it and its top reaches the height of the step whatever its slope.

**Mechanical parts, put right.** A stepper motor's holes on the plate with holes are the size its frame needs, not the
plate's hole size. The motor bracket leaves the joint's play each side of the motor. A front panel's screw hole that would
run past the edge is refused.

**Games, put right.** The room between the ramps of the dice tower is a die measured square to the ramp. The dice box refuses
a die taller than the room under its lid's rim, and its holes take a die turned any way. The star on the Royal Game of Ur's
rosettes has four points kept a cutter's width apart, and is refused when the cutter's line is too wide for the square.

## 0.22.3 (2026-12-16)

Nothing changes in what Burin does: same windows, same machine files, same saved projects. Inside,
the longest functions are cut into named steps and new tests hold the behaviour of the box maker,
the toolpath options read from files and the rules of turned shapes.

## 0.22.2 (2026-12-16)

**The pocket, drilling and engraving forms get the profile form's look.** Each optional choice
sits in its own frame. A drawing is always shown and follows the values: a pocket from above
(rings, rows at their angle, adaptive loops, the pass round the wall, the stepover beside it), the
pocket's ramp from the side, the hole with the drill's pecks, where it backs up to and the pause,
the engraving's outline or fill with its hatching. The order the shapes were picked in is drawn
too. Adaptive and peck say which materials they suit.

**The 3D roughing, 3D finishing and photo forms show what their settings do.** Small drawings that
follow the values: where the cutting is kept to (model, material or picked vectors, with the offset),
the roughing levels numbered in the order they are cut (depth first changes the numbers) or the rows
that follow the surface, the finishing rings or rows at their angle next to a tool-sized circle for
the stepover, and the photo's grooves with the spacing between lines. Each optional choice sits in its
own frame.

**Pictures and frames in the V-carve, texture, moulding, flute, thread and chamfer forms.** Each
draws what its numbers do and follows them as they are typed: the V-carve's flats (rings or rows
at the angle, one ring or the whole flat), the texture's rows and marks, the moulding's passes
above the profile, the flute's ramps at its ends, the thread's pitch, depth and passes, and the
chamfer's width and depth. The groups of fields sit in their own frames.

**The profile form's pictures always show.** Ramps, leads and corners draw what happens even
with their box unticked: the tool plunging straight down, going down right on the line, the corner
rounded.

**Tabs start with none.** Ticking "Tabs to hold the part" no longer spreads tabs by itself: it
starts placing them by hand on the drawing, none until a shape is clicked; "Spread by Burin" is
still there. While placing, an orange box in the form says so with the button that ends it, a
banner across the drawing says what a click does, and the pointer is a cross (a hand over a tab).

**Each part of the profile form in its frame.** The finishing pass, the tabs, the ramps, leads,
order, start point and corners each sit in their own frame.

**Climb or conventional, for which materials.** Under the direction, a line says what each one
suits: climb for wood, plywood, MDF and plastics on a stiff machine, conventional for aluminium
and other metals, hard materials and machines with play. In French the word is "Conventionnel".

## 0.22.1 (2026-12-16)

**Numbers and units read the same everywhere.** A length now shows the same way in every box, bar
and message: three decimals in millimetres, four in inches, the zeros at the end left off (the
selected shape's card no longer cut a number its status bar showed whole). A unit after a number
or a box is always the same word ("inches"), and the toolpath checks say it instead of "in". A new
inch job starts with plain heights (0.6 and 1.0 inch, not 0.5906 and 0.9843), and the box maker,
the butterfly keys and the wave texture start with plain numbers in inches too; a millimetre job
keeps its 15 and 25 mm. In French, a space that never breaks a line now stands before « : », « ; »,
« ? », « ! » and « % » and inside « », and "..." is one character, with no space before it.

**Several projects open at once.** Opening or starting a project no longer closes the one on the
screen: each has its tab under the menus, with a dot while it has changes not saved. A click on a
tab brings its project back as it was left, undo included; its cross closes it, asking about its
changes first, and closing the window asks about each tab with changes.

**Vector metafiles can be imported.** The Import button reads .wmf and .emf drawings: their lines,
polygons, curves, rectangles (rounded or not), ellipses, arcs, pies and chords come in at the size
the file gives, the right way up, on a layer by line colour when there are several. Texts and
pictures in them are left out and counted. A .wmf that doesn't give its size is counted at 1440
units to the inch, and Burin says so.

**Plotter and embroidery files can be imported.** The Import button reads cutter and plotter files
(.plt, .hpgl, .hgl): each line drawn with the pen down comes in as a shape, closed when its ends
meet, with circles, arcs and rectangles, on a layer by pen when there are several. It reads
embroidery stitch files too (.dst, .pes, .pec): each run of stitches between jumps comes in as an
open line through its stitches, on a layer by thread colour when there are several.

**Drawings of other programs keep their layers and texts.** The Import button reads laser
cutters' projects (.lbrn, .lbrn2): rectangles, ellipses, paths of lines and curves and groups come
in where they are placed, each cut layer on a layer of the same name, and texts as text shapes.
SVG drawings whose program marks layers bring each one in as a layer of the same name; a hidden
layer is left out and counted. Texts of SVG drawings now come in as text shapes, at their size,
turned as they were, instead of being left out. DXF drawings bring texts and paragraphs in as text
shapes on their layers, hatchings as the outlines they fill (the filling itself is not cut), and
dimensions as their lines, arrows and words.

**Tools of other programs come into the tool list.** Import... in the tool list now reads tables
of tools (CSV, with commas, semicolons or tabs, columns named in English or in French, decimal
comma or point) and JSON tool libraries, besides Burin's own lists. Name, kind, diameter, angle,
flutes, flute length, stepdown, stepover, feed, plunge, spindle speed and number are taken; a file
that doesn't say its unit is read in the one chosen under the buttons (mm or inches). A cutter the
list has already is not added twice, and the status says how many tools came in and why others were
left out.

**Offset both ways.** The offset tool can make an outline outside and one inside at once, and can
delete the original outline.

**Joining after a trim closes the outline.** "Join what's left when closing" in the trim tool now
joins the pieces of different shapes whose ends meet, so two overlapping squares trimmed become one
closed outline.

**Smoothing, more or less.** The smoothing tool has a slider from light to strong.

**A post processor for PlanetCNC with a tool changer** (mm): Z up to the change height, the tool
change, its length offset, and a 3 s wait for the spindle.

**The LinuxCNC corner tolerance only for LinuxCNC.** The G64 P box shows, and the line is written,
only with the LinuxCNC post processor; generic files no longer carry it.

**Saving an opened file keeps its name.** A drawing or a project from another program opened in
Burin offers its own name with .burin, not "project.burin".

**New profiles cut conventional.** A new profile toolpath cuts against the tool's turn, the usual
choice outside wood; climb is one click away, and existing toolpaths keep theirs.

**The grid and the rulers agree.** In millimetres the rulers are cut in tenths, so their marks fall
on the grid's lines; the grey axes go through the X/Y zero wherever it is put.

**Rules easier to read.** Shapes under rules keep their layer's colour; small blue points show
what can still move, and the relation badges are smaller and light.

**Order, start point and corners drawn.** The profile form draws the order the shapes are cut in,
where each starts and which way it goes, and how an outside corner is turned.

**Tidier wording.** "Outil" for a tool in general in French; the degree sign in tool names on
screen (machine files keep "deg"); section titles all in small capitals; the window's action always
orange on the left; one name for the same thing where there were two.

**Changing a dimension moves the right side.** The left (or lower) shape stays and the right (or
upper) one moves, whatever order the dimension was made in; a line keeps its left (or lower) end
and grows right or up. Shapes outside the dimension stay where they are unless a rule ties them.

**Tabs, clearer.** The tabs card offers "Spread by Burin" or "Placed by hand", says what each click
does, and the tabs show on the drawing as soon as the form is open.

**Ramps and leads drawn.** The profile form draws the ramp from the side and the lead from above,
and the drawings follow the values as they are typed.

**Level with a line's middle.** Horizontal and Vertical take a point then a line: the point lines
up with the line's middle (a hole centred on a side, for example).

**A new material gives every tool its rates.** Choosing the material in the tool list now gives
each tool with rates kept for it those rates, not only the tool shown; its toolpaths are worked
out again with OK.

**A post processor for the Syntec 60W-e with tool changer** (mm), from one in use on such a
machine, with a 3 s wait after each spindle start and Z up first at the end.

**Each toolpath's tool in the list.** The tool's name follows the toolpath's name; hovering it
says how many other toolpaths use it.

## 0.22.0 (2026-12-15)

**Forms keep their last values.** Every transform (offset, fillet, copies in a block…) comes back
with the values it was last left with, instead of starting again from a share of the board (an
offset of 32.5 mm on a 1300 mm board); their first values are a round 5 mm. Shape and transform
forms remember by unit, so 50 mm never come back as 50 inches.

**Fast moves high enough.** A new job travels and slows down at 15 mm and starts and ends at 25 mm,
instead of 0.2 mm; the heights confirmed in the Material form are where the next new job starts.

**Dimensions from the sheet.** In the rules tool the sheet's corners and sides can be picked like a
shape's points and lines: a distance from the left side or from a corner places a shape on the sheet,
the sheet never moving.

**Dimensions in their own colour.** Shapes under rules keep their layer's colour (they no longer turn
blue); dimensions have their own green, text, arrows and lines. Rules that disagree still show in red.

**Every dimension and badge can be moved aside.** An angle's arc now follows its text, and the badges of
relations (parallel, equal…) can be dragged away from what they would cover; a click still chooses them.

**Put the X/Y zero with a click.** With Edit › Move X/Y Zero open, a click on the drawing puts the zero
there, caught by the corners and points of the shapes.

**A tool is one row of the tool list, for every toolpath using it.** A toolpath no longer keeps a
copy of its tool that can drift from the others: a tool changed in the tool list or in a
toolpath's form is changed for every toolpath using it, and those are worked out again at once.
The machine file therefore changes tool only between different rows. The tool list says how many
toolpaths use a tool and won't delete it while they do. An older project's toolpaths find the row
set exactly like their tool; a copy set differently becomes a row of its own, named after its
toolpath, so the difference shows.

**A toolpath whose shapes were deleted can be saved.** It used to be refused with a message saying to
recalculate, which couldn't help; it is now saved as it was worked out, as other programs do, and the
status line names it. A toolpath whose shapes changed is still refused until recalculated.

**NixOS: the file boxes open.** The flake's Burin couldn't reach the desktop portal (libdbus was missing
from its libraries), so open, save and import did nothing.

## 0.21.0 (2026-12-14)

**Up and across dimensions between two lines.** With Smart Dimension set to Up or Across, two lines
(or a line and a point) now get the gap between them along that axis, measured at each line's middle,
instead of the angle between them. Changing the value moves each line whole, so the side of a square
stays straight. Along still gives the angle for two lines.

**Reference dimensions.** A dimension the other rules already set (the second side of a rectangle, a line
whose ends are both fixed) is no longer refused: it is kept as a reference, shown in brackets, and its value
follows the drawing without ever moving it. Burin says which rules set it. A relation that is already true
says which rules make it so.

**Equal on several shapes at once.** Pick three or more lines, or circles, then Equal: each becomes equal
to the first one picked.

**Distances to a circle's edge.** A dimension to a circle still measures to its centre (a click inside a
hole gives its centre), and its right-click menu now chooses the centre, the near edge or the far edge,
the drawing staying as it is.

**The first size scales an imported drawing.** The first dimension typed on free or imported shapes that
have no size yet scales the whole drawing, keeping its shape, as CAD programs do. Untick "Scale the whole
drawing" in the value box to stretch only what is measured. Rectangles and circles drawn to size are left
as before.

**Alt-drag a distance's text to choose its way.** Dragging the text of a distance between two points with
Alt held makes it measure across (text above or below them), up and down (beside them) or straight
(between them), its value read again from the drawing. Without Alt the text only moves, as before.

**Updates from Burin itself.** When a new version is out (and you allowed Burin to look), the Windows
program and the AppImage offer `Update to Burin …` on the start page: the new version is downloaded,
checked against the project's signature, and put in place for the next start. A file that doesn't match
the signature is thrown away. The AppImage also carries its update information, for AppImage updaters.

**A Windows installer.** `Burin-…-windows-x86_64-setup.exe` installs Burin for you alone, with no
administrator needed: in the Start menu, opening `.burin` files, and removable from Windows' list of
programs. The plain `.exe` is still there.

**Turning a shape keeps its rules.** A rectangle with rules can now be turned, by the form, the handles or
a typed angle, and stays turned: its level and upright sides become parallel and square to its first side.
A quarter turn swaps level and upright; fixed points stay where they went.

## 0.20.0 (2026-12-14)

**Box maker: handles.** A hand hole, rounded at its ends, can be cut near the top of the left and right
panels, as wide and tall as asked: under the top's board, the lid's plug or a slip-on lid's rim, with wood
as tall as the hole above it. It is part of the panel's shape, so the profile cuts it out from inside, and
the panel's name goes under it. The window says when it doesn't fit, or would cross the slots of dividers
going from side to side.

**Box maker: bolts with captive nuts.** With screw holes, bolts of a metric size (M3 to M8) can take the
place of wood screws: the hole takes the bolt's clearance, and every gap gets a T-shaped slot in its middle,
a channel for the bolt and a pocket across it for the nut, in the panel's own outline so the profile cuts it.
Give the bolt's length; the window says when the bolts are too short or too long, when the slots would be
narrower than the cutter, or when the nuts would meet.

**Box maker: a sliding lid.** A fourth kind of top: a flat lid that slides in grooves near the top of the
back and the sides, over a front cut lower, out to the front's face. The grooves come as rectangles with a
pocket toolpath halfway into the board, made at once with the box's cutter, ahead of the cut-out; they are on
the face up, so the back and the sides are cut inside face up (the right side is drawn from its inside, as
the others are).

**Box maker: through tenons.** Instead of fingers at the bottom (and under a closed top), the walls can stand
on it with tenons through mortises, the bottom reaching past them all round as far as asked. The corners
up the sides keep their fingers. The mortises are part of the bottom's shape, so the profile cuts them from
inside; no screw goes in a tenon.

**Butterfly keys.** Choose the line where two boards meet and Draw › Butterfly keys puts bow-tie pockets
across it, the keys themselves beside the sheet (smaller by the play), and a pocket toolpath for them at
once. Length, end width, waist, depth, play, cutter and how many are set in the window; every corner is
rounded for the cutter, so the key goes into its pocket.

**Box maker: mitred walls.** Instead of fingers, the walls can meet at 45°: their upright edges are cut
from the inside face by a 90° V-bit a board deep, with a toolpath worked out at once, and the bottom sits
in a groove near the foot of every wall. Lay the walls face down edge to edge, tape across the joints,
turn them over, glue and fold them up: the tape holds the corners. Open, or with a set-on lid.

**Fixed: a middle click could freeze the window on Linux (Wayland).** A middle click also reads the
primary selection, to paste it; when the program holding it never answered, Burin waited for ever. It now
waits a quarter of a second at most, and the click then simply pastes nothing.

## 0.19.1 (2026-12-13)

**Box maker: as many fingers as you want, and screw holes.** The number of fingers is now chosen along the
width, the depth and the height (odd, so both ends of an edge are alike), with Suggest to start again from
fingers about three boards wide. Screw holes can be added, of the diameter given: one in the middle of every
finger, halfway into the board, so each screw goes through its finger into the end of the panel it meets.
Holes wider than the cutter are cut out with the panels' profile; narrower ones get a drilling toolpath of
their own, made at once with a drill of their size, ahead of the cut-out.

**The small box template no longer comes out in one piece.** A side and an end of its panels touched along
60 mm, so they came out joined. They are now 12 mm apart.

## 0.19.0 (2026-12-13)

**Any rounded corner put back sharp.** With Create Fillets, a click on a rounded corner puts it back sharp, or
rounds it another way when another radius or kind is set, whoever rounded it: corners of drawings read from
DXF, SVG, PDF and other files, and corners rounded in Burin and then turned or resized, which were left
as they were before.

**Box maker.** Draw › Offset and Repeat › Box maker (or Edit › Box Maker…) draws the panels of a box jointed
with fingers: give its sizes, inside or outside, closed, open at the top or with a lid set on it (a flat lid
with a plug glued under it that fits inside the box) or with a lid that slips over it (a shallow box turned
over, as tall as asked, jointed like the box), each lid with its own play, the board's thickness, the finger
width, the play and the cutter. Each edge gets an odd number of fingers, the inside corners are cleared for the
round cutter. Dividers can stand inside, front to back and side to side: each is held by tabs through slots
in the bottom and the walls, and where two cross each is cut halfway, so they slide together. The panels
are put on the sheet on a Box layer, each with its name (Bottom, Front, Left…)
written in its middle, ready to engrave, the two making a piece called by that name. A profile toolpath that cuts them out then
opens, set outside them, through the board, with tabs and the box's cutter. The window shows the panels as
they will come out.

**Long windows on small screens.** A window taller than the screen, or than the browser's page in the web
version, now scrolls, so its bottom and its buttons can always be reached. Windows that fit are as before.

## 0.18.0 (2026-12-13)

**The web version no longer freezes while it works.** Toolpaths are worked out away from the page, and the 3D
picture is made a little at a time, so the page goes on answering and shows its progress bar, with a Stop that
works. Recalculate All on the sample froze a browser for nearly two minutes; a pocket over three thousand small
shapes, for more than eight.

**The 3D model in millimetres.** Opening a project in millimetres, as the sample is when millimetres are the
default, kept its 3D model in the old units: a model a tenth of its size in a corner, and a 3D finish that came
out wrong and very slow. The model is now made again whenever the job changes size or units.

**Pockets over many small shapes, much quicker.** Three thousand small overlapping shapes took two minutes on one
core, now fifteen seconds; adaptive pockets a third less. The same toolpaths as before.

**Smaller downloads.** The program is about a third of its size on Windows and two thirds on Linux. A crash
report names the functions it went through, on Windows too, where most had no name.

**Less travel in an optimised group.** The order of the cuts and where each one starts are now chosen together,
so the tool no longer crosses a part to start a cut at its far end. A start you chose yourself stays, and so
do ramps, leads and tabs.

**Pockets with fewer needless moves.** The stroke along the middle of a slot is cut once instead of out and
back over the same line, and the next ring goes on from it without lifting.

**Passes spaced evenly.** A new choice for pockets cleared in rings brings the rings a little closer than the
stepover, so that they are all the same distance apart up to the middle.

**Pieces that stay put to the end.**
- A warning names the pieces so close that the strip between their cuts is thin or gone, with where it is
  and how much is left. It shows when the toolpath is calculated, and before the file is saved.
- An outline cut right through, with no tabs, now ends where the most material is left around the piece,
  instead of where the way there is shortest. A start you chose yourself stays.
- Check Before Cutting suggests tabs for the pieces that little would hold.

**Pictures in the layers panel.** A picture brought in to trace is now listed under the layers, where it can be
hidden, found on the drawing (to move, size or turn it) or removed. Before, once traced, its outlines covered it
and it could only be removed from the trace form.

**Reports from the web version.** Send now works in the browser too, through burin.cc, with no account: before,
the feedback form there could only copy the text. Its details now name the browser instead of an empty system.

**A sign that the web version is working.** While the browser's file picker is open, a chosen file is read or a
file is opened, the bottom line shows a turning wheel and says so, instead of looking frozen.

## 0.17.0 (2026-12-11)

**Drawings from other programs.**
- A DXF comes in at its real size: the unit its file gives (inches, centimetres, metres...) is read
  and converted. When the size is in doubt, as in a drill file that doesn't say how its numbers are
  written, a window says how it was taken and lets it be counted another way; File > About the
  import opens it again.
- SVG: the 72 dots an inch of Adobe Illustrator and the 90 of older Inkscape are recognised, and
  copies, frames within the drawing, style sheets, sizes in mm or %, and packed files (.svgz) are read.
- DXF: binary files, the old polylines of every program, mirrored blocks and ellipses come in
  right, wide circles stay round, and hidden layers and the printed page's frame stay out.
- PDF, AI and EPS: the page comes in turned and sized as it is shown, hidden layers stay out, older
  packed files are read, and a locked file or one saved without its PDF part says so.
- Circuit boards: repeated holes, places counted one from the last and rounded slots of drill files,
  boards repeated on a panel, and tracks drawn with a square pen come in right. Drill files named
  .txt or .tap are recognised, and those in the old code of punched tapes are read.
- 3D models in 3MF come in, as STL and OBJ do.
- A .crv3d project in inches, rotary or with a 3D model says what didn't come in as it was.
- What is left out of a file (texts, hatchings, dimensions, hidden shapes...) is said, with how many.

**Safer machine files.** Check again the files made by an earlier version if they use any of these.
- A V-carve never goes through the material: where the shapes are wide it is cut flat at the
  bottom of the material, and looking over the toolpaths says so. It also says when a carving
  goes deeper than the point of the bit is tall.
- An adaptive pocket no longer cuts a little into the corners of islands and of its own outline,
  and its helix down into a slot hardly wider than the tool no longer cuts into the wall.
- Burin's own G-code goes to the home position before it changes tools, and waits three seconds
  after each spindle start before it moves. Post processor files keep their own tool changes.
- A PlanetCNC file takes its fast moves round the no-go zones, as the other machines' files do. It
  went straight over them while the 3D view and the time showed it going round.
- No toolpath is made while the clearance height is in the material or the home position is
  below the clearance height: Burin gives the reason instead. Merging toolpaths, copying them in
  a grid and saving every sheet's file refuse such heights too.
- A tool kept in inches in a millimetre job, or the other way round, has its rates written in
  the job's unit. They were written 25.4 times too slow or too fast.
- Curves are as fine in an inch job as in a millimetre one: round leads, the bowed sides and
  ellipses of a DXF drawing, the curves of a PDF. They were 25 times coarser.
- Merged toolpaths: the drill lifts fast between the pecks of a hole again, and the pecks of one
  hole stay in order whatever order the cuts are put in.
- Switching a job between millimetres and inches also converts thread pitch and depth, tabs put
  by hand, and where a carved picture sits.
- A stepover, pass depth or thread pitch of next to nothing is refused at once, instead of a
  calculation that never ends.
- A shape too small to have a direction is cut from straight above, with no lead.

**QR codes and bar codes.** A new button in the Draw tab draws codes to cut: QR codes, Data Matrix, the bar codes of
shops, industry, health and the post, 67 kinds in all, in a list with their pictures that can be searched.
- A code stays a code: its form opens again, and it is resized, turned, copied and saved as one. A project that holds
  one needs this version or a later one to be opened.
- A QR code or another square code can be filled in as a web address, a Wi-Fi network, a contact, a phone number, a
  message, an e-mail, a place, an event or a payment.
- The form says what is wrong with a text, and makes the code as large as your tool needs.

**Texts filled in.**
- Copy with variables: `A-{a:4}` writes the variable in four digits (A-0007), and `##column:4##` does
  the same with a column of data.
- Codes are filled in like texts, by copies with variables and by plates. Every text is looked at first: when one can't
  be a code, nothing is copied and its line is named. The codes of a series can all have the same size.
- Burin warns of a code that would not be read: cut with a tool too wide for it, mirrored, or with a `{a}` still to
  fill in.
- Copy with variables shows what the first and the last copy will say, and can fill in the original too.
- Data for copies with variables and for plates is read as spreadsheets write it: a value in quotes
  can hold commas or several lines, and accents come out right whichever program saved the file.

**Drawing.**
- Smooth Shapes (it was Curve Fit Vectors; now also a button in the Draw tab, in the right-click menu
  and found with Ctrl+K): short straight lines that stand for a curve become real arcs, circles and
  curves again, separate lines joined first. It could round straight corners and bulge by several
  millimetres: now straight sides and corners stay, and it says how far the result is from the drawing.
- Editing points: pick the two ends of a part of a line, then turn it into an arc or smooth it, the
  rest left as it was. The points of plain lines are picked, moved and deleted several at once.
- Texts, circles, rectangles and the other shapes stay what they are when they are resized,
  stretched, turned or mirrored, alone or in a group, copied, saved, or put in the other unit:
  their form still opens, and changing them there keeps them turned and stretched. They became
  plain lines before; a shape already turned into lines stays lines.
- A double click on a text opens its form.
- Copies with variables fill in a text that was grouped and then moved, resized or turned, a
  resized text, and a text on a curve. The window says when nothing would change from copy to
  copy, and why. Copies of a piece are pieces of their own.
- Plates from data also fill in the texts inside a group.
- A sum typed for a shape's size is kept when the shape is put in a group.

**Text.** 36 more single-line fonts for engraving: plain, technical, with serifs, handwriting,
scripts, gothic and decorative. The list of fonts has a "Single line" button that shows only them,
each name drawn in its font. French accents, œ, « », € and ° work in all of them, the two old ones
included.
- A project whose texts are in a font this computer doesn't have keeps their letters. Burin says which
  fonts are missing and offers another in their place; such a text couldn't be changed at all before.
- A font's file (TTF, OTF or WOFF) dropped on the window, imported or added from the list of fonts can
  be written with, without installing it.
- A font that comes in several weights, or a variable one, is written in the one chosen, thin to
  black. Only plain and bold could be had, and plain could be any of them.
- Kerning: the letters of most fonts are now set as their maker meant (AV closer). Texts already drawn
  stay as they are, with a box to turn it on.
- Letters that overlap, as in a script, can be joined in one outline while the text can still be
  changed: "Join letters that touch" in its form.
- A text's form says which of its letters the font doesn't have.

**The window.**
- The drawing's constraints and dimensions are shown or hidden from the bar above the drawing, beside the shapes and
  the toolpaths.
- In Machining, the CNC machines come before the machine files in the strip of icons.
- Drag the edge of a side panel to make it wider or narrower; double-click it for its usual width. Burin keeps the
  width of each panel, and the forms follow it.
- The drawing tools take less room. In a narrow panel they are a small grid of icons, with each name under the
  pointer; a form opened from there widens the panel, which goes back when the form closes.

**Languages.**
- The messages that count things are written right for one and for several, in English and in French:
  "1 toolpath", "2 toolpaths" rather than "toolpath(s)".
- In French, words that were the wrong ones where they stood are put right ("Foret" for a drill in the list of
  tools, not "Perçage"), with the mistakes of the help pages.
- The page Burin opens in on the web speaks the browser's language from the start.

**Machine files.**
- PlanetCNC is a post processor file like the other machines: it can be saved as a copy to adapt
  it. The files it writes are the same.

## 0.16.0 (2026-12-10)

**Drawing.**
- Round a rectangle's corners by dragging the handles inside them.
- A dimension drawn on the sheet can be changed by dragging its ends, its line or its text.
- Editing points: drag a stretch of line whole (Alt bends it, Shift keeps it straight), join two
  ends in three ways, and go straight to a shape's points from its form.
- Lines: type the next point's length and angle at the pointer, or pull a point into a bend.
- Polygons can be sized by the length of a side. Shift+E opens the selected shape's tool again.
- The Offset tool draws its outlines exactly, with round or sharp corners.
- Changing several shapes at once can keep each one's proportions.
- Welding a text makes its letters one and keeps their insides.
- Two-sided jobs: swap the two faces, from the Edit menu.
- Nesting: fill the room left with copies of a part, nest on any sheet or a new one, keep clear of what is
  on it already, and take along the 3D shapes over a part and what is drawn on its other face. The
  parts and their holes are outlined before nesting.
- Layers: drag one by its dots to move it in the list; a right click duplicates it with its shapes or
  deletes it; empty, hidden or shown layers can be deleted at once, and empty ones left out of the list.
- A text on a curve can be slid along it by a handle, changed, put on its other side or taken off it
  again, and follows the curve when that moves.
- Text: Alt spaces a whole line, and the last fonts chosen head the list.
- A turned shape keeps its own box: its handles, size, mirror and distortion follow its turn.
- Pencil: a steadier line for a shaky hand, and fading the pictures drawn over, from its panel.
- Text: its spelling is checked with the dictionaries of the computer, or one you choose; a click puts a word right.

**Projects.** Keep a project as a template and start others from it (File menu and start screen). The
material's form has common sheet sizes, and keeps yours.

**Toolpaths.**
- Photo V-carve: a picture carved as grooves, deeper where it is darker, or as a pencil drawing,
  from a picture or from the 3D model.
- Recalculating works out several toolpaths at once; pockets of many small shapes are about ten
  times quicker.
- V-carve clearing tools can ramp in, and so can the rows of a raster pocket.
- Open lines in a profile are cut there and back, starting from the nearer end.
- Mouldings find their profile again and show their strip, with square corners.
- The simulation steps through each peck of a drilled hole.
- 3D roughing with several tools: each smaller one roughs only what the larger ones couldn't reach.

**Tools, machines and machine files.**
- 21 more post processors, the last ones used first. The first machine file waits for a format to
  be chosen.
- "Find my machine": common machines to start from.
- A tool keeps its own rates for each material and for each CNC machine, and can be named from a
  pattern. Ctrl+drag copies a tool. The tool list opens with no job, and filters by material.

**3D modelling.** The model's components can be put on levels, each made on its own before it goes over the
others, and clipped to a shape. Drag components in their list (Ctrl copies), and right-click them.
Shapes have new sections across (smooth, hollow, or a line of yours), can stop at a height, rise to the outlines
inside them, fade or tilt to one side, and are pulled by handles in the 3D view. A model can be sliced in boards of
different thicknesses, and what lies under a height in a component replaced.
Sculpting has ready-made brushes and your own, brushes in the shape of a component, pictures shown over the model to
follow, and can work on the whole model at once.
On a two-sided job, shapes and 3D shapes are copied to the other face from their right-click menus, in the drawing as in
the 3D view, and a 3D shape can be on one face only.
An imported 3D model (STL, and now OBJ) can be laid with any side up and turned, its separate pieces brought in one by
one, and its file read again later with the same settings.
One import button takes any file Burin reads, several at once, and files dropped on a job are imported too. WebP
pictures can be used. The pictures inside an SVG come in with it and stay in the project. A picture on the drawing is chosen
with a click, then moved, sized and turned by its handles; what is traced or carved from it turns with it.
The board in the 3D view can look like a picture of your own, a photo of the real wood for one. The boxes to open and save files start in the last
folder used for that kind of file, in the project's or in one of your choice (preferences).

**3D view.** Draw and change shapes right in the 3D view, seen on the material. A cube turns the view to a side or a
corner, perspective can be left out, and an eye button lists what is shown.
While the pointer is over the 3D view, a line at its foot says what the mouse and the keys do just then; the eye button takes it off.

**3D preview.** Painted and layered boards, backlit lithophanes and lit boards.

**Sturdier.** Damaged files of every kind no longer close Burin. A project from a newer Burin is
refused with the reason. Undo in a big drawing takes far less memory, and a big drawing with
everything chosen is drawn about five times quicker. Burin says so when it can't keep a setting.
Drop-down lists are as tall as the window allows.

**Older versions.** A project that uses something new here may lose it, or not open, in Burin 0.15.1 or before.

## 0.15.1 (2026-12-09)

**Copy with variables fixed.** A `##name##` text inside a group (a frame and its text grouped) is filled again from each line of data, and shapes drawn with sums inside groups follow each copy. With data, the greyed rows box shows the rows the lines take, and the window says one copy is made per line of data.

**Clearer grid copies.** Copies in a grid and Copy with variables name each X and Y: the space between two copies (or the step from one to the next) across and up, then, apart, the optional stagger of each row and each column.

**Toolpaths.** A toolpath moves to the other face of a two-sided job from its right-click menu. Loading a toolpath template in a job of several sheets asks whether it goes on every sheet, each with that sheet's shapes and named after it.

## 0.15.0 (2026-12-09)

**CNC machines.** A new tab in Machining keeps your machines: each with its post processor, travel, fast moves, fastest cut, acceleration, spindle range and whether it changes tools by itself, exported and imported as JSON. Machine files choose either a post processor or a machine. The machine in use checks the job against what it can do (material and clearance past its travel, feeds and spindle speeds past its own, tool changes by hand), in its tab, in the toolpath forms and before cutting, and the machining time follows its speeds and acceleration, slowing down for each turn.

**Post processors for 18 controllers out of the box**, written from each controller's documentation: LinuxCNC, Mach4, UCCNC, FluidNC, Masso G3, Centroid Acorn, Carbide Motion, Onefinity/Buildbotics, DDCS, Weihong NcStudio, Syntec, Fanuc/Haas style, ShopBot (OpenSBP), Marlin and Smoothieware. Any of them can be saved as a copy to adapt. Post processor files can use `[UNIT_CODE]` and `[G64]`.

**More machining.**
- Pockets, V-carves and 3D finishing take several tools, largest first: each smaller one works only where the one before couldn't reach.
- Thread milling, inside a hole or round a post, right- or left-hand.
- V-carve inlays: the pocket and the plug, turned over in a frame on a sheet of its own, at once.
- No-go zones: fast moves go round clamps and fixtures, in the file, the time and the 3D view; cutting inside one is pointed out.
- One machine file for each tool; a toolpath moves to another sheet from its right-click menu.
- Pockets stay down from one depth to the next when the way is clear; tabs spread evenly keep off corners and curves.
- A circular lead can be set by its angle; chamfers go round climbing or conventional; 3D roughing can go depth first.

**Fixes.** One rule for "same tool" everywhere; the machining time uses the tool's rates in the job's units; the checks before cutting look at the same toolpaths as the file; opening the sample can no longer redo into the project before; an occasional crash on the first frame is gone.

## 0.14.8 (2026-12-08)

**Fillets put back or changed.** Create Fillets remembers each corner it rounds (saved with the job, and found again after the shape is moved): clicking that corner again with the same kind and radius puts it back as it was; with another kind or radius it is rounded that way instead. The pointer over it shows the corner that would come back.

**Quicker typing.** A number box reached with Tab (or a click) has its whole number chosen, so typing replaces it, as in the material and origin window. The selection card counts X and Y from the job's zero, as the rulers do.

**Copy with variables.**
- It takes the settings of Copies in a grid: rows and columns (the shapes copied in the grid's first place), right or left, up or down, a gap or an offset, the shift of each row or column, and grouping.
- Dimensions typed with a variable follow it in each copy (a circle whose diameter is `{d}` grows as `d` steps), the rules between the copied shapes going with each copy.
- In texts, a column of data is written `##name##` and a variable `{a}`.
- The window warns when nothing would change from copy to copy.

## 0.14.7 (2026-12-08)

**Copy with variables** (Edit menu, and the Repeat icons of the Draw panel). The selected shapes are copied in rows, each copy worked out with its own values: every number variable steps by its own amount at each copy (a = a + 10), so shapes drawn with variables change from copy to copy, and a text holding `{name}` takes that variable's value or the column of that name in a line of data (typed, or a CSV file; a checkbox says whether its first line holds the column names; without names, the columns go in order). With data, there is one copy per line.

**Dimensions and rules.**
- A dimension shows its number, then the variable or sum it was typed with: "6 (len*2)".
- In the dimension's box, Escape or a click on the drawing cancels (a dimension just made goes away again).
- A variable typed there that doesn't exist yet is made, with the value that keeps the drawing as it is.
- The angle rule is in the rules menu.
- When a rule ties shapes together, the last one picked stays put and the others move to it.

**Rotation centre.** Each shape (or set of shapes) keeps its own rotation centre, which follows it when it moves: setting or resetting it on a copy no longer loses it on the shape it was copied from. "Keep the rotation centre" is a button on the selection's card.

**Sheets.** With several sheets, the toolpath list has a line for each, named after it; a click shows that sheet.

**Snapping.** A moved shape catches a little further, and the status bar says which of its points caught on what.

## 0.14.6 (2026-12-08)

**Snapping by the centre.** A moved shape now catches by its own points: its centre, its corners and the middles of its sides, wherever it was grabbed. A shape grabbed by its edge can be put with its centre exactly on another shape's centre, or lined up with it.

**Rotation centre on the selection card.** The selected shape's card shows where the rotation centre is (X and Y can be typed), can keep it where it was put for the next clicks and other shapes, and puts it back in the middle with a button.

**Sketch.** The constraint rules are in one menu, each with its picture and name, beside the button that shows or hides the constraints on the drawing. A dimension typed with a variable shows it before its value ("len*2 = 6").

**Drawing.** A right click on the sheet leaves a shape's form, as Escape does.

## 0.14.5 (2026-12-08)

**Optimised toolpath groups, a new approach.** An optimised group is cut tool by tool and, with each tool, part by part: the cuts that overlap make a part, cut in the list's order (a pocket pass by pass, then its outline), then the nearest part. The route between parts goes from the real end of one to the real start of the next, nearest first, then shortened by turning round or moving stretches. A group now holds toolpaths with the same tool only: grouping, moving a toolpath in or renaming a group is refused when the tools differ, and a group that already mixes tools says so.

**Allowances spelled out.** The profile, pocket and 3D roughing forms call it an allowance and, when there is one, say how much stays on the wall (or goes past the line) and how much bigger or smaller the part, hole or pocket comes out, with a picture: the material in wood, the line drawn dashed, the cut in orange, the tool in blue, and a key. The toolpath list shows each toolpath's allowance beside its name, and the job sheet gives it.

## 0.14.4 (2026-12-08)

**Sheets side by side.** Each sheet has its own material, origin, shapes and toolpaths. The sheet worked on shows as usual and the others lie beside it, greyed with their shapes and toolpaths; a click on one works on it. Tabs under the view and a chip beside the material's size show, add, rename, duplicate or delete sheets. The save panel writes every sheet's machine file at once, each with its own origin.

**Toolpaths.**
- **Copy in a grid**: the visible toolpaths repeated in rows and columns, by a step or a gap, shown on the sheet first.
- **Groups**: group the visible toolpaths, or one toolpath at a time; fold, show, hide, rename, ungroup or delete a group; drag toolpaths in the list, into and out of groups.
- **Optimised groups**: in the machine file, each kind of cut of the group (same cutter and rates) goes together, each part's passes kept in order, the nearest part next. The carve preview, the machining time and the job sheet follow that order.

**Guides** catch on the corners, middles and centres of shapes while dragged, can turn at an angle, and have a window (double click or right click) with their position, angle, lock and delete.

**Variables.** Shapes and dimensions typed with document variables (`{name}` or a sum) keep them: changing a variable redraws them and marks their toolpaths for recalculating. A click on a dimension opens its value. An icon in the Draw panel opens the variables, and the view's toolbar shows or hides the drawing constraints.

**Fixed.** After an undo, Redo could bring back the old material over what was being typed in the material form.

## 0.14.3 (2026-11-30)

**Pencil.** Draw by hand, holding the button down: the line is smoothed when you let go (from accurate to smooth, as you set it), sharp turns stay corners, its ends catch on points and lines, it closes when you end near where you began (or hold Alt), and starting on the end of a selected open line carries it on.

**Anchor points with handles.** Lines drawn with the pencil and the curve tool are now curves of anchor points, each with two handles. With the point tool:
- drag a point (its handles follow) or a handle (a smooth point turns its other handle too; Alt breaks it into a corner);
- pick several points with Shift and move them together;
- set the kind of each point from the panel: **sharp**, **smooth**, or **smart** (its handles set themselves from the points beside it and follow them when they move). A double click switches between smooth and sharp.

**Also.** The pencil and point panels have a Close button. T-bone corners go along the side you click nearer to, so either side of a corner can be chosen. A size of nothing or less typed for the material is refused (it used to freeze the view).

## 0.14.2 (2026-11-27)

**New drawing tools.**
- **Create Vector Texture**: wavy lines across the material or the selected shapes (angle, largest gap, variation, amplitude, wave length, noise, own layer), shown live while you change the settings.
- **Curve Fit Vectors**: circular arcs, smooth curves or straight lines within a tolerance, sharp corners kept, replace the shapes or make new ones, with the result shown first.
- **Plates from Data**: one design laid out in rows and columns within margins, as many as fit (more sheets when needed); each plate's texts filled from a line of data, typed or imported (comma, tab, semicolon or space), or from a counter (001, 002...).
- **Convert Text to Curves** (Edit menu and right-click): each letter becomes an editable shape with its holes.

**Fillets.** Dog-bone and T-bone now follow the outline (a circle through the corner; a half circle on the side) instead of adding a separate circle, and a new plasma / drag knife loop goes round outside the corner. A fillet works between two curves too, and the click catches the real corner.

**Trim and join.** Trim and fillet show what a click will take, with a reticle caught on the line or corner. Trim cuts only at lines you can see (not on hidden layers or other sheets), counts a line that only touches another, and a sweep takes only the lines it really crosses. Join Vectors pairs the closest ends over the whole drawing and closes shapes whose ends meet.

**Offset** says it is working it out before it runs, as it can take a few seconds in the browser.

## 0.14.1 (2026-11-26)

**Sturdier.** Burin now has test monkeys: one opens thousands of damaged files of every kind it reads, the other clicks, types and drags in the window at random. What they found is fixed:
- a broken SVG path (numbers after a Z) no longer makes Burin hang;
- a Gerber file with a stray character in its format line no longer closes Burin;
- a damaged file's shapes with impossible coordinates are left out, and Burin says how many;
- a shape with no width no longer breaks the 3D view;
- a size typed far too big (past ten kilometres) is refused, the job stays within 50 m across and 2 m thick, and counts (sides, copies, points) stop at 1000, instead of leaving Burin working for hours.

**Clearer wording.** Options Burin adds of its own are marked "Burin's own extra".

## 0.14.0 (2026-11-26)

**Circuit boards.** File > Import reads Excellon drill files (each hole a circle of its drill's size, one layer per size, slots too) and Gerber files: copper comes in as the outlines of what stays (tracks, pads, filled areas and clear areas put together), the board's edge as closed lines. Coordinates are kept, so a board's files line up with each other.

**More drawings in.** PDF, Illustrator (.ai) and EPS drawings import as shapes; DXF blocks come in where they are placed, with ellipses and the drawing's own layers.

**Measure in two clicks.** Distances between two points, a shape's straight and curved pieces, and a section of the 3D model, in a panel of their own, with the point it catches shown before you click.

**Drawing that keeps up with you.**
- Enter applies the forms.
- A click places a shape of the size you set, held by any of nine points, from the job's zero or from the selection; shapes keep your last choices, and drags go by whole millimetres.
- Lines catch 0, 45 and 90 degrees, and a typed angle is kept.
- Every number box takes sums such as 8*3.
- Grid copies go either way.
- Ctrl+C and Ctrl+V work with other programs (copies go out as SVG), and a right-click menu opens on the drawing.
- A paste lands exactly where it was copied from, to be moved by a known distance.
- The menus show each entry's key.

**Problem reports in one click.** Help > Report a Problem... sends what the form shows straight to the author, nothing else, after you press Send. A draft on the project's page and Copy the Text stay as other ways.

**Clearer French.** Calques, surépaisseur, pas latéral, matériau, and plainer labels throughout.

**Windows start.** A way of drawing that crashed while opening is remembered and avoided from then on, across versions.

## 0.13.1 (2026-11-25)

**Every text of a project is shown.** In a project with several texts, only the first one used to show: the file names a kind of object in full only the first time and refers to it by a number after that, and Burin only knew the full name. Now every text is read (its letters come from the file, so a font missing on this computer doesn't matter), and each dimension's number shows with its dimension.

**Layers as the project has them.** A text's settings were sometimes taken for layers: shapes then landed on layers with no name and odd colours. Only the project's own layers are read now.

**Readable around the sheet.** Lines that run off the sheet onto the dark background are lightened just enough to be read (black becomes light grey, dark blue a lighter blue); on the sheet every line keeps its layer's colour.

**Zoom out further on big sheets.** The furthest out now follows the sheet's size, so a sheet of two metres or more, and what lies around it, can be seen whole.

## 0.13.0 (2026-11-14)

**Open the parts in SolidCraft, as a design you can change.** In the Simulation panel, under "Export pieces", the new **Open in SolidCraft...** button turns the parts your toolpaths cut out into a SolidCraft design and opens it there:
- a `thickness` parameter, and one parameter for each depth something is cut to;
- each part is a component: its outline sketched in lines, true arcs and circles, then extruded to the thickness, with its through holes in the same sketch;
- its pockets, drillings and grooves are sketched and cut down from the top to their own depth.

Change a parameter in SolidCraft and the parts rebuild. Burin finds SolidCraft on its own (its menu entry, its command line, or its AppImage where people keep them). Without it, Burin saves the design as a SolidCraft script you can replay later. Tried on 22 real jobs: every part builds closed, at the same volume as the STEP export (within 0.01 %).

**With Nix:** the repository is a flake (`nix run github:mornepousse/burin`).

## 0.12.2 (2026-11-13)

**Pick the shapes to cut without leaving the toolpath.** At the top of every toolpath's form, a line shows how many shapes are picked, with a button for their look-alikes (same kind, same size) and the list of groups of shapes alike: click a group to pick it, Shift or Ctrl + click to add it or take it away. In the Machining workspace, where the drawing tab is out of sight, this is now at hand.

**The web version shows what it is doing.** Calculating toolpaths puts its progress bar on screen first, then works one toolpath after another; opening a file shows "Opening…" first. The page no longer seems frozen. (A single very long toolpath still holds the page while it is worked out, with the bar shown.)

**Toolpaths with fewer wasted moves.**
- Round pockets end with their small last ring in the middle.
- Arcs, long curves and circular leads are followed within 0.005 mm (gentle sides of large radius were off by up to 0.13 mm).
- Raster rows end exactly on the outline they are clipped to.
- A V-Carve's clearing toolpath opened from a project keeps off the letters by the width of the flat's edge, as saved.

## 0.12.1 (2026-11-12)

**Know when a new version is out.** The start page asks once whether Burin should look for a new version each time it starts (you can change it later in Preferences). Only if you say yes does it ask the project's GitHub page for the number of the latest release; when a newer one is out, a button under the version number opens its page. Nothing about you or your work is sent.

Everything else is as in 0.12.0: pockets and contours from exact offsets, tabs placed by hand, STEP assemblies, text read from projects, flat-bottom V-Carve with fewer moves.

## 0.12.0 (2026-11-12)

**Pockets and contours from exact offsets.** Rings are now true offsets of your shapes: a ring starts on a line's end, corners the next ring misses are reached with small ears, and a narrow lobe is cut along its middle.

**Tabs by hand.** In the tabs section, "Place by hand": click on a shape to add a tab or take one off, drag a tab to slide it along. Tabs stay with their shapes: they follow them when the shapes move or change, and tabs saved in a project open where they were.

**Ramps** start the next pass where the ramp ended and follow the loop (zig-zag along its pieces, spiral with no extra lap).

**STEP export** as true solids, with real circles and cylinders, and all the parts together as one STEP assembly, ready to put together in a CAD program.

**Opening projects.**
- Tools set in inches are read in millimetres.
- Text is read as its letters, on one or several lines, aligned left, centred or right. The spacing between lines and the right alignment are estimated.
- Shapes kept in groups are found, and the lead into a small round hole goes straight to its middle.

**V-Carve with a flat bottom.**
- Without a clearing tool: the flat is ringed without lifting, and the trips up into the corners are cut together with the outer ring.
- With a clearing tool: no trips into the corners, and narrow waists between two holes of a letter are carved.

## 0.11.0 (2026-11-10)

**Burin's own panels and forms, with pictures.** Every panel and form now has Burin's own layout. A small picture explains each choice: draw, move and size, offset, copy, nest, the 3D shapes, the toolpaths, the tool list, the material and its zero, dimensions and rules, and the preferences (look picked from two drawn previews, shortcut groups with icons, keys drawn as key caps, a search box). The interface letter is rounder and a little heavier (Noto Sans Medium).

**Toolpaths checked against jobs really cut.**
- **V-Carve with an end mill and a clearing tool:** the end mill now also cuts a ring one stepover further in, where the bigger clearing tool can't reach.
- **Leads into small holes:** a lead is cut back by tenths of its length, where it would cross the loop. It is left out when its middle is already across.
- **New option, off at first:** "Clear the whole flat with this end mill" in V-Carve. The end mill empties the whole flat bottom, a ring every stepover.
- **Pockets:** a ring goes on from the one inside it to a near corner it can reach without crossing, so there are fewer lifts.

## 0.10.0 (2026-11-10)

**A new logo, and the interface in its colours.** The engraved orange block replaces the old icon. Orange marks what is active or chosen. The panels take the logo's slate (dark look) or cream (light look). The tool families keep their own colours: shapes orange, sketching and 3D gold, moving blue, editing teal, repeating violet, machine files green.

**Toolpaths checked against jobs really cut.**
- **Leads into small holes:** a lead that would reach into the part is shortened, or left out when even a short one doesn't fit. Before, a 2.5 mm lead in a 5.2 mm hole cut 0.5 mm into the far wall. Leads now also come in square to the loop's true direction.
- **Profiles:** a loop that starts at a corner starts where the corner's arc begins. Of 120 saved profiles, those differing by more than 0.3 mm went from 15 to 7.
- **Ring pockets:** the passes start on the side where the shape starts and run out from the middle in a line. 12 of 39 saved pockets now come out the same (3 before).

## 0.9.9 (2026-11-10)

**Machining fixes.**
- **V-Carve with an end mill:** a flat cutter now follows each shape once, its radius inside, at the flat depth. Before, it swept the whole shape with rings a few hundredths of a millimetre apart (on a plate of engraved text: 1,410 lifts and 151 m of cutting, now 12 traces and 1.7 m).
- **Drilling:** the tool now comes down fast to the plunge gap above the material before each hole, instead of drilling slowly from the safe height.
- **Pockets:** new "Second raster at 90°" option, which cuts the rows again across the first. Tiny specks of rings in the middle of a stroke are left to the passes around them, which saves lifts.

**Lighter 3D in the browser.** The web version starts its preview on Light quality, carves on half the points, keeps the finished picture under 1.5 million pixels and works in shorter slices, so the page stays responsive while the view turns.

## 0.9.8 (2026-11-09)

**A look of its own.** The left panel's sections are a strip of icons along the window's edge, Machining keeps its toolpaths on the left too, and each family of tools has its colour. A light "workshop" look can be chosen in the preferences, beside the dark one.

**Finding your way:** Ctrl+K finds any command by name; a card gives the selection's position, size and layer, typed in directly; the start screen shows drawings of your recent projects and models to start from (name plaque, coaster, small box), their toolpaths ready.

**Machine files:** a corner tolerance for LinuxCNC (G64 P) in Save Toolpaths, remembered with the other choices when you save; About gives the version and how the view is drawn.

**Fixes:** another project opened in the same window is shown whole; the browser version opens files in Firefox and Safari, and no longer mixes an old and a new half after an update.

## 0.9.7 (2026-11-09)

**Browser version: opening files works again in Firefox and Safari.** These browsers only open a file picker straight from a click; Burin now shows a small box with a Choose button there. Chrome, Edge and other Chromium browsers open the picker directly, as before.

**The version shows** on the start screen and in Help > About, which also gives the licence and the website.

**Save Toolpaths** remembers "slow down in tight corners" and the LinuxCNC corner tolerance, kept when you save, as for "one file".

## 0.9.6 (2026-11-09)

**Machine files follow their toolpaths again.** When writing curves as arcs (G2/G3), a long straight wall between short corner pieces could become one wide, almost flat arc, up to 1.4 mm off the cut: material left on one side, the outline crossed on the other. It was found on a real pocket cut on a CNC. Fixed.

**A new safety check before saving**: each machine file is read back as the machine would read it and compared with its toolpath. If they're more than 0.2 mm apart, it's flagged as a danger and the save stops until you decide.

**Pockets**: the rings are cut branch by branch and go on to the ring around them without lifting. The corners the rings miss are cleaned as each ring goes by, instead of long crossings of the pocket at the end.

**LinuxCNC**: a new option in Save Toolpaths writes a corner tolerance (`G64 P`, 0.03 mm at first) for the generic G-code outputs.
