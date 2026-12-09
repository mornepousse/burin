+ Estlcam's own controller, in the unit set in Estlcam (the unit line is there for other readers: Estlcam ignores it). It reads only G0 to G3, one G and one M a line, every move with its G; absolute only, arc centres relative. No dwell (G4 would be ignored): the spindle gets no time to speed up, so set Estlcam's own spindle start delay. M06 asks for the next tool.
+ Comes with Burin, written from the controller's documentation:
+   https://www.estlcam.de/steuerung_cnc_programme_en.php
+ Try the first file in the air above the material.

POST_NAME = "Estlcam controller (*.nc)"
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

begin HEADER
"( [TP_FILENAME] - [PRODUCT] - [DATE] [TIME] )"
"[UNIT_CODE]"
"G00 [ZH]"
"G00 [XH] [YH]"
"( Tool: [TOOLNAME] )"
"M03 [S]"
"( [TOOLPATH_NAME] )"

begin RAPID_MOVE
"G00 [X] [Y] [Z]"

begin FIRST_FEED_MOVE
"G01 [X] [Y] [Z] [F]"

begin FEED_MOVE
"G01 [X] [Y] [Z] [F]"

begin FIRST_CW_ARC_MOVE
"G02 [X] [Y] [Z] [I] [J] [F]"

begin CW_ARC_MOVE
"G02 [X] [Y] [Z] [I] [J] [F]"

begin FIRST_CCW_ARC_MOVE
"G03 [X] [Y] [Z] [I] [J] [F]"

begin CCW_ARC_MOVE
"G03 [X] [Y] [Z] [I] [J] [F]"

begin TOOLCHANGE
"M05"
"G00 [SAFEZ]"
"( Tool [T]: [TOOLNAME] )"
"M06"
"M03 [S]"

begin NEW_SEGMENT
"( [TOOLPATH_NAME] )"
"M03 [S]"

begin FOOTER
"G00 [ZH]"
"G00 [XH] [YH]"
"M05"
