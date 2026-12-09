+ Makera Carvera and Carvera Air, millimetres (G20 halts the machine). T M6 changes the tool and measures its length by itself: no G43. On the C1 the tool changer holds tools 1 to 6 (T0 is the probe). Dwell in seconds. G28 at the end goes to the clearance position, not home.
+ Comes with Burin, written from the controller's documentation:
+   https://github.com/MakeraInc/CarveraProfiles
+   https://github.com/MakeraInc/CarveraFirmware
+   https://carvera-community.gitbook.io/docs/firmware/supported-commands/gcodes
+   https://carvera-community.gitbook.io/docs/firmware/supported-commands/mcodes/tool-change
+ Try the first file in the air above the material.

POST_NAME = "Makera Carvera (mm) (*.cnc)"
FILE_EXTENSION = "cnc"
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
"( [TP_FILENAME] - [PRODUCT] - [DATE] [TIME] )"
"G90 G54"
"G17"
"G21"
"( Tool: [TOOLNAME] )"
"T[T] M6"
"G0 [ZH]"
"G0 [XH] [YH]"
"[S] M3"
"G4 P2"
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
"G4 P2"

begin NEW_SEGMENT
"( [TOOLPATH_NAME] )"
"[S] M3"

begin FOOTER
"M5"
"G0 [ZH]"
"G0 [XH] [YH]"
"G28"
"M30"
