+ Syntec 60W-e controller with an automatic tool changer, mm. Each tool is picked by its number
+ (T.. M06) with its length offset (G43 H..). Straight moves only: arcs are written as short lines.
+ Comes with Burin, from a post processor in use on such a machine, with two additions: a 3 s
+ wait after each spindle start (G04 P3000, in milliseconds), and Z up before X and Y at the end.
+ Try the first file in the air above the material.

POST_NAME = "Syntec 60W-e ATC (mm) (*.nc)"
FILE_EXTENSION = "nc"
UNITS = "MM"
LINE_ENDING = "[13][10]"

VAR SPINDLE_SPEED = [S|A|S|1.0]
VAR FEED_RATE = [F|C|F|1.1]
VAR X_POSITION = [X|C|X|1.3]
VAR Y_POSITION = [Y|C|Y|1.3]
VAR Z_POSITION = [Z|C|Z|1.3]
VAR X_HOME_POSITION = [XH|A|X|1.3]
VAR Y_HOME_POSITION = [YH|A|Y|1.3]
VAR Z_HOME_POSITION = [ZH|A|Z|1.3]

begin HEADER
"( [TP_FILENAME] )"
""
"T[T] M06"
"G43H[T]"
"G90"
"G54"
"[S]M03"
"G04 P3000"

begin TOOLCHANGE
"M05"
"T[T] M06"
"G43H[T]"

begin NEW_SEGMENT
"[S]M03"
"G04 P3000"

begin RAPID_MOVE
"G0[X][Y][Z]"

begin FIRST_FEED_MOVE
"G1[X][Y][Z][F]"

begin FEED_MOVE
"[X][Y][Z]"

begin FOOTER
"G0[ZH]"
"G0[XH][YH]"
"M05"
"M30"
