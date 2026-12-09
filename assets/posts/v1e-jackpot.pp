+ V1 Engineering MPCNC and LowRider on the Jackpot board (FluidNC), in the job's unit. The router is switched by the board's relay, M62 P1 on and M63 P1 off, not M3. M5 at the start leaves laser mode. Tool changes stop the router and pause (M0): change the bit and set Z again before going on. Dwell in seconds. For the older Marlin boards, use the Marlin one.
+ Comes with Burin, written from the controller's documentation:
+   https://docs.v1e.com/tools/milling-basics/
+   https://docs.v1e.com/electronics/jackpot/
+ Try the first file in the air above the material.

POST_NAME = "V1 Engineering Jackpot (*.gcode)"
FILE_EXTENSION = "gcode"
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
"G17 [UNIT_CODE] G90 G94"
"M5"
"G0 [ZH]"
"G0 [XH] [YH]"
"( Tool: [TOOLNAME] )"
"M62 P1"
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
"M63 P1"
"G0 [SAFEZ]"
"M0 (MSG Change to tool [T] and set Z)"
"M62 P1"
"G4 P3"

begin NEW_SEGMENT
"( [TOOLPATH_NAME] )"

begin FOOTER
"M63 P1"
"G0 [ZH]"
"G0 [XH] [YH]"
"M30"
