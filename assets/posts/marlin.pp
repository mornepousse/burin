+ Marlin with its spindle feature, millimetres. S is 0-255 by default (not turns a minute), so the spindle runs at full power; no M6 and no M30 (it deletes a file on the card): tool changes pause with M0.
+ Comes with Burin, written from the controller's documentation:
+   https://marlinfw.org/docs/gcode/G004.html
+   https://marlinfw.org/docs/gcode/M003.html
+   https://marlinfw.org/docs/gcode/M030.html
+ Try the first file in the air above the material.

POST_NAME = "Marlin CNC (mm) (*.gcode)"
FILE_EXTENSION = "gcode"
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
VAR SAFE_Z_HEIGHT = [SAFEZ|A|Z|1.3]
VAR ARC_CENTRE_I_INC_POSITION = [I|A|I|1.3]
VAR ARC_CENTRE_J_INC_POSITION = [J|A|J|1.3]
VAR DWELL_TIME = [DWELL|A|S|1.2]

begin HEADER
"; [TP_FILENAME] - [PRODUCT] - [DATE] [TIME]"
"G21"
"G90"
"G0 [ZH]"
"G0 [XH] [YH]"
"; Tool: [TOOLNAME]"
"M3 S255"
"G4 S3"
"; [TOOLPATH_NAME]"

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
"M0 Change to tool [T]"
"M3 S255"
"G4 S3"

begin NEW_SEGMENT
"; [TOOLPATH_NAME]"
"M3 S255"

begin FOOTER
"G0 [ZH]"
"G0 [XH] [YH]"
"M5"
