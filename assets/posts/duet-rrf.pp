+ Duet boards with RepRapFirmware in CNC mode (M453), in the job's unit. No M30 (it deletes a file on the card) and no M6: the file ends with M0, which runs stop.g, and T alone changes tools through the tfree/tpre/tpost macros. Selecting a tool stops its spindle, so M3 comes after it. Comments with ;. Dwell G4 S in seconds.
+ Comes with Burin, written from the controller's documentation:
+   https://docs.duet3d.com/User_manual/Reference/Gcodes
+   https://docs.duet3d.com/User_manual/Reference/Gcodes_not_implemented
+ Try the first file in the air above the material.

POST_NAME = "Duet RepRapFirmware CNC (*.gcode)"
FILE_EXTENSION = "gcode"
LINE_ENDING = "[10]"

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
"[UNIT_CODE] G90"
"G0 [ZH]"
"G0 [XH] [YH]"
"; Tool: [TOOLNAME]"
"T[T]"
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

begin TOOLCHANGE
"M5"
"G0 [SAFEZ]"
"; Tool: [TOOLNAME]"
"T[T]"
"M3 [S]"
"G4 S3"

begin NEW_SEGMENT
"; [TOOLPATH_NAME]"
"M3 [S]"

begin FOOTER
"G0 [ZH]"
"G0 [XH] [YH]"
"M5"
"M0"
