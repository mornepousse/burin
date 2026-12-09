+ Mach4, in the job's unit. Arc centres are set to incremental (G91.1), whatever the profile says.
+ Comes with Burin, written from the controller's documentation:
+   https://www.machsupport.com/wp-content/uploads/2014/05/Mach4%20Mill%20GCode%20Manual.pdf
+ Try the first file in the air above the material.

POST_NAME = "Mach4 (*.tap)"
FILE_EXTENSION = "tap"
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
VAR DWELL_TIME = [DWELL|A|P|1.2]

begin HEADER
"( [TP_FILENAME] - [PRODUCT] - [DATE] [TIME] )"
"G00 G90 G17 G54 G40 G49 G80"
"[UNIT_CODE] G91.1"
"G0 [ZH]"
"G0 [XH] [YH]"
"( Tool: [TOOLNAME] )"
"T[T] M6"
"G43 H[T]"
"[S] M3"
"G4 P3"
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
"G4 [DWELL]"

begin TOOLCHANGE
"M5"
"G0 [SAFEZ]"
"( Tool: [TOOLNAME] )"
"T[T] M6"
"G43 H[T]"
"[S] M3"
"G4 P3"

begin NEW_SEGMENT
"( [TOOLPATH_NAME] )"
"[S] M3"

begin FOOTER
"G0 [ZH]"
"G0 [XH] [YH]"
"M5"
"M30"
"%"
