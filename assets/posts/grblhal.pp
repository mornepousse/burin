+ grblHAL, in the job's unit. M6 follows the controller's tool change mode ($341): with the manual modes the sender must handle grblHAL's tool change; with $341=4 M6 is ignored. No G43 H: lengths are set by touch-off. Comments can't hold brackets.
+ Comes with Burin, written from the controller's documentation:
+   https://github.com/grblHAL/core
+   https://github.com/grblHAL/core/wiki/Manual,-semi-automatic-and-automatic-tool-change
+   https://github.com/grblHAL/core/wiki/Additional-or-extended-settings
+ Try the first file in the air above the material.

POST_NAME = "grblHAL (*.nc)"
FILE_EXTENSION = "nc"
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
"G17 [UNIT_CODE] G90 G94 G40 G49 G80 G54"
"G0 [ZH]"
"G0 [XH] [YH]"
"( Tool: [TOOLNAME] )"
"T[T] M6"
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
