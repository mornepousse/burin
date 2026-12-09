+ Fanuc-style controls (Fanuc, Haas and the like), inch. Every number has a decimal point; dwell in whole milliseconds; no comments, which these take only in capitals.
+ Comes with Burin, written from the controller's documentation:
+   https://cam.autodesk.com/posts/posts/fanuc.cps
+   https://cam.autodesk.com/posts/posts/haas.cps
+ Try the first file in the air above the material.

POST_NAME = "Fanuc / Haas style (inch) (*.nc)"
FILE_EXTENSION = "nc"
UNITS = "INCH"
LINE_ENDING = "[13][10]"
SUBSTITUTE = "([91])[93]"

VAR SPINDLE_SPEED = [S|A|S|1.0]
VAR FEED_RATE = [F|C|F|1.1]
VAR X_POSITION = [X|C|X|1.4]
VAR Y_POSITION = [Y|C|Y|1.4]
VAR Z_POSITION = [Z|C|Z|1.4]
VAR X_HOME_POSITION = [XH|A|X|1.4]
VAR Y_HOME_POSITION = [YH|A|Y|1.4]
VAR Z_HOME_POSITION = [ZH|A|Z|1.4]
VAR SAFE_Z_HEIGHT = [SAFEZ|A|Z|1.4]
VAR ARC_CENTRE_I_INC_POSITION = [I|A|I|1.4]
VAR ARC_CENTRE_J_INC_POSITION = [J|A|J|1.4]
VAR DWELL_TIME = [DWELL|A|P|1.0|1000]

begin HEADER
"%"
"O1000"
"G17 G20 G90 G94 G40 G49 G80 G54"
"G0 [ZH]"
"G0 [XH] [YH]"
"T[T] M06"
"G43 H[T]"
"[S] M03"
"G04 P3000"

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
"G4 [DWELL]"

begin TOOLCHANGE
"M05"
"G0 [SAFEZ]"
"T[T] M06"
"G43 H[T]"
"[S] M03"
"G04 P3000"

begin NEW_SEGMENT
"[S] M03"

begin FOOTER
"G0 [ZH]"
"G0 [XH] [YH]"
"M05"
"M30"
"%"
