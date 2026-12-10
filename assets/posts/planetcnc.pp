+ PlanetCNC, in millimetres, laid out like files that machine already runs.
+ All of those use one tool to a file, so what happens between two tools is a careful guess.

POST_NAME = "PlanetCNC (mm) (*.gcode)"
FILE_EXTENSION = "gcode"
UNITS = "MM"
LINE_ENDING = "[13][10]"
ENCODING = "LATIN1"
PROVEN = "YES"
ARCS_AT_FIRST = "YES"
NUMBER_TOOLS = "YES"
REMEMBER_BETWEEN_TOOLPATHS = "YES"
SKIP_STILL_MOVES = "YES"

VAR SPINDLE_SPEED = [S|A|S|1.2]
VAR FEED_RATE = [F|C| F|1.1]
VAR X_POSITION = [X|C| X|1.3]
VAR Y_POSITION = [Y|C| Y|1.3]
VAR Z_POSITION = [Z|C| Z|1.3]
VAR ARC_CENTRE_I_INC_POSITION = [I|A| I|1.3]
VAR ARC_CENTRE_J_INC_POSITION = [J|A| J|1.3]
VAR DWELL_TIME = [DWELL|A|P|1.2]

begin HEADER
"([TP_FILENAME])"
"(Created: [DATE] [TIME])"
"(Material Size: X=[XLENGTH], Y=[YLENGTH], Z=[ZLENGTH])"
"(Tools:)"
"([LIST_T] = [LIST_TOOLNAME])"
""
"G21 G17 G40 G49 G90 G91.1 G94"
""
"T[T] M6 ([TOOLNAME])"
"G43 H[T]"
"[S] M3"
"([TOOLPATH_NAME])"

begin RAPID_MOVE
"G00[X][Y][Z]"

begin FEED_MOVE
"G01[X][Y][Z][F]"

+ Going straight down, or straight up while cutting, always states its speed.
begin PLUNGE_MOVE
"G01[X][Y][Z][F!]"

begin FEED_RETRACT_MOVE
"G01[X][Y][Z][F!]"

+ An arc always names both ends of its move; only one that also goes down names a height.
begin CW_ARC_MOVE
"G02[X!][Y!][Z][I][J][F]"

begin CCW_ARC_MOVE
"G03[X!][Y!][Z][I][J][F]"

begin DWELL_MOVE
"G04 [DWELL]"

begin TOOLCHANGE
"M5"
"G49"
"T[T] M6 ([TOOLNAME])"
"G43 H[T]"
"[S] M3"

begin NEW_SEGMENT
"([TOOLPATH_NAME])"

begin FOOTER
"M5"
"G49"
"G53 G00 Z#<_tc_safeheight>"
"M2"
