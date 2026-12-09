+ Haas mills (classic and Next Generation Control), millimetres. Setting 9 must be millimetres: on a Haas G21 only checks it, it doesn't switch units. Dwell is written with a decimal point, so it is in seconds (without one Haas reads milliseconds). Tool changes go to Z home first (G28 G91 Z0.).
+ Comes with Burin, written from the controller's documentation:
+   https://www.haascnc.com/content/dam/haascnc/en/service/reference/programming-workbooks/mill---programming-workbook.pdf
+   https://haascnc.com/service/service-content/guide-procedures/mill---g-codes.html
+   https://www.haascnc.com/service/codes-settings.type=gcode.machine=mill.value=G04.html
+ Try the first file in the air above the material.

POST_NAME = "Haas (MM) (*.nc)"
FILE_EXTENSION = "nc"
UNITS = "MM"
LINE_ENDING = "[13][10]"
SUBSTITUTE = "([91])[93]"

VAR SPINDLE_SPEED = [S|A|S|1.0]
VAR FEED_RATE = [F|C|F|1.1]
VAR X_POSITION = [X|C|X|1.3]
VAR Y_POSITION = [Y|C|Y|1.3]
VAR Z_POSITION = [Z|C|Z|1.3]
VAR X_HOME_POSITION = [XH|A|X|1.3]
VAR Y_HOME_POSITION = [YH|A|Y|1.3]
VAR Z_HOME_POSITION = [ZH|A|Z|1.3]
VAR SAFE_Z_HEIGHT = [SAFEZ|A|Z|1.3]
VAR ARC_CENTRE_I_INC_POSITION = [I|A|I|1.3]
VAR ARC_CENTRE_J_INC_POSITION = [J|A|J|1.3]
VAR DWELL_TIME = [DWELL|A|P|1.2]

begin HEADER
"%"
"O01000 ([TP_FILENAME])"
"( [PRODUCT] - [DATE] [TIME] )"
"G17 G21 G90 G94 G40 G49 G80 G54"
"G28 G91 Z0."
"G90"
"( Tool: [TOOLNAME] )"
"T[T] M06"
"G0 [XH] [YH]"
"[S] M03"
"G43 H[T] [ZH]"
"G04 P3."
"( [TOOLPATH_NAME] )"

begin RAPID_MOVE
"G0 [X] [Y] [Z]"

begin FIRST_FEED_MOVE
"G1 [X] [Y] [Z] [F]"

begin FEED_MOVE
"G1 [X] [Y] [Z] [F]"

begin FIRST_CW_ARC_MOVE
"G2 [X] [Y] [Z] [I] [J] [F]"

begin CW_ARC_MOVE
"G2 [X] [Y] [Z] [I] [J] [F]"

begin FIRST_CCW_ARC_MOVE
"G3 [X] [Y] [Z] [I] [J] [F]"

begin CCW_ARC_MOVE
"G3 [X] [Y] [Z] [I] [J] [F]"

begin DWELL_MOVE
"G04 [DWELL]"

begin TOOLCHANGE
"M05"
"G28 G91 Z0."
"G90"
"( Tool: [TOOLNAME] )"
"T[T] M06"
"[S] M03"
"G43 H[T] [SAFEZ]"
"G04 P3."

begin NEW_SEGMENT
"( [TOOLPATH_NAME] )"
"[S] M03"

begin FOOTER
"M05"
"G28 G91 Z0."
"G90"
"G0 [XH] [YH]"
"M30"
"%"
