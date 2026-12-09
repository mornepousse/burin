+ Siemens Sinumerik 828D and 840D sl in Siemens mode (not ISO mode), millimetres. G710 switches feeds and offsets too, not only lengths. Comments start with ;. M6 loads the tool, D1 brings its length offset (no G43). Dwell G4 F in seconds, on a line of its own.
+ Comes with Burin, written from the controller's documentation:
+   https://cache.industry.siemens.com/dl/files/554/74475554/att_56792/v1/PGsl_0313_en_en-US.pdf
+ Try the first file in the air above the material.

POST_NAME = "Siemens Sinumerik (MM) (*.mpf)"
FILE_EXTENSION = "mpf"
UNITS = "MM"
LINE_ENDING = "[10]"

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
VAR DWELL_TIME = [DWELL|A|F|1.2]

begin HEADER
"; [TP_FILENAME] - [PRODUCT] - [DATE] [TIME]"
"G17 G710 G90 G94 G40 G54"
"G0 [ZH]"
"G0 [XH] [YH]"
"; Tool: [TOOLNAME]"
"T[T] M6"
"D1"
"[S] M3"
"G4 F3"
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
"T[T] M6"
"D1"
"[S] M3"
"G4 F3"

begin NEW_SEGMENT
"; [TOOLPATH_NAME]"
"[S] M3"

begin FOOTER
"G0 [ZH]"
"G0 [XH] [YH]"
"M5"
"M30"
