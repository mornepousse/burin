+ Tormach PathPilot (mills), in the job's unit. No % lines (PathPilot refuses them). G64 alone, at PathPilot's own tolerance: its G64 P is always in inches. Tool changes go to the G30 position first, which must be set on the machine.
+ Comes with Burin, written from the controller's documentation:
+   https://knowledgebase.tormach.com/8l/pathpilot-post-processor-guidelines
+   https://tormach.com/supported-g-codes-reference
+   https://tormach.com/machine-codes/dwell-g04
+   https://tormach.com/g-code-formatting-reference
+ Try the first file in the air above the material.

POST_NAME = "Tormach PathPilot (*.nc)"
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
"G64"
"G0 [ZH]"
"G30"
"( Tool: [TOOLNAME] )"
"T[T] M6 G43 H[T]"
"G0 [XH] [YH]"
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
"G30"
"( Tool: [TOOLNAME] )"
"T[T] M6 G43 H[T]"
"[S] M3"
"G4 P3"

begin NEW_SEGMENT
"( [TOOLPATH_NAME] )"
"[S] M3"

begin FOOTER
"G0 [ZH]"
"M5"
"G30"
"M30"
