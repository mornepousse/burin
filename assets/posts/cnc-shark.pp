+ Next Wave Automation CNC Shark (HD controllers with the pendant), in the job's unit. Only the codes Next Wave lists: G0 to G4, G20/G21, G90/G91, M2, M3, M5. So no comments, no M6 (one tool per file), no M30 (the file ends with M2) and no dwell, whose unit isn't documented. The .tap extension is what owners use; Next Wave's own list couldn't be read.
+ Comes with Burin, written from the controller's documentation:
+   https://nextwaveautomation.zendesk.com/hc/en-us/articles/4403701278733-Compatible-Gcode
+ Try the first file in the air above the material.

POST_NAME = "Next Wave CNC Shark (*.tap)"
FILE_EXTENSION = "tap"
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

begin HEADER
"[UNIT_CODE]"
"G90"
"G0 [ZH]"
"G0 [XH] [YH]"
"[S] M3"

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

begin NEW_SEGMENT
"[S] M3"

begin FOOTER
"G0 [ZH]"
"G0 [XH] [YH]"
"M5"
"M2"
