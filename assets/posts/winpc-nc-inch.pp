+ WinPC-NC (Lewetz), DIN/ISO files, inches. Units by G70 only (it doesn't know G20/G21); its "Units in the NC program" parameter must say inches a minute, and "Invert Z-axis" must be ticked, or up and down are swapped. No comments (none documented). T M6 is required in the head. Dwell G04 F in milliseconds. Arc centres relative: leave "G02/G03 – I/J/K absolute" off.
+ Comes with Burin, written from the controller's documentation:
+   https://www.upload.sorotec.de/doku/manuals/Handbuch_WinPC-NC_V4_en.pdf
+ Try the first file in the air above the material.

POST_NAME = "WinPC-NC (INCH) (*.nc)"
FILE_EXTENSION = "nc"
UNITS = "INCH"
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
VAR DWELL_TIME = [DWELL|A|F|1.0|1000]

begin HEADER
"%BURIN"
"G90 G70"
"T[T] M6"
"G0 [ZH]"
"G0 [XH] [YH]"
"[S] M03"
"G04 F3000"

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
"G04 [DWELL]"

begin TOOLCHANGE
"M05"
"G0 [SAFEZ]"
"T[T] M6"
"[S] M03"
"G04 F3000"

begin NEW_SEGMENT
"[S] M03"

begin FOOTER
"G0 [ZH]"
"G0 [XH] [YH]"
"M05"
"M30"
