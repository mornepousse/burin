+ Smoothieware (CNC build), in the job's unit. No tool changes documented: one tool per file. No M30 (it deletes a file on the card). Dwell with S, in seconds.
+ Comes with Burin, written from the controller's documentation:
+   http://smoothieware.org/supported-g-codes
+   http://smoothieware.org/spindle-module
+ Try the first file in the air above the material.

POST_NAME = "Smoothieware (*.gcode)"
FILE_EXTENSION = "gcode"
LINE_ENDING = "[13][10]"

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
VAR DWELL_TIME = [DWELL|A|S|1.2]

begin HEADER
"; [TP_FILENAME] - [PRODUCT] - [DATE] [TIME]"
"G17 [UNIT_CODE] G90 G94"
"G0 [ZH]"
"G0 [XH] [YH]"
"; Tool: [TOOLNAME]"
"M3 [S]"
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

begin NEW_SEGMENT
"; [TOOLPATH_NAME]"
"M3 [S]"

begin FOOTER
"G0 [ZH]"
"G0 [XH] [YH]"
"M5"
