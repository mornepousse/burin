+ RichAuto DSP handheld controllers (A11, A12, A15, A18), in the job's unit. How a single-spindle A11 changes tools isn't documented: one tool per file. Dwell in milliseconds. Arc centres relative: leave AbsCntr off in G Code Setup, and set F, S to Read there for the file's feeds and speed.
+ Comes with Burin, written from the controller's documentation:
+   AutoNow A1X Manual (for A11, A12, A15, A18), RichAuto: https://www.manualslib.com/manual/1670936/Richauto-A1x.html
+   http://en.richnc.com.cn/SUPPORT/1725024678858018816.html
+ Try the first file in the air above the material.

POST_NAME = "RichAuto DSP (*.nc)"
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
VAR DWELL_TIME = [DWELL|A|P|1.0|1000]

begin HEADER
"( [TP_FILENAME] - [PRODUCT] - [DATE] [TIME] )"
"G17 [UNIT_CODE] G90 G40 G49 G54"
"G0 [ZH]"
"G0 [XH] [YH]"
"( Tool: [TOOLNAME] )"
"[S] M03"
"G04 P3000"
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
"G04 [DWELL]"

begin NEW_SEGMENT
"( [TOOLPATH_NAME] )"
"[S] M03"

begin FOOTER
"G0 [ZH]"
"G0 [XH] [YH]"
"M05"
"M30"
