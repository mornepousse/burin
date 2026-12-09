+ Inventables X-Carve and Carvey, files sent through Inventables' web app, in the job's unit. That app refuses the whole file if one code is off its list (G0, G1, G4, G17, G20, G21, G40, G54, G61, G90, G94, M0 to M9, M30): arcs are written as short straight lines, and no tool changes, so one tool per file. Dwell in seconds. The app adds its own start and end, so these stay short.
+ Comes with Burin, written from the controller's documentation:
+   https://support.easel.com/hc/en-us/articles/360012642474-Easel-G-code-Spec
+   https://support.easel.com/hc/en-us/articles/42822994372243-Importing-G-Code-to-Easel
+ Try the first file in the air above the material.

POST_NAME = "Inventables X-Carve / Carvey (*.nc)"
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
VAR DWELL_TIME = [DWELL|A|P|1.2]

begin HEADER
"( [TP_FILENAME] - [PRODUCT] - [DATE] [TIME] )"
"G17 [UNIT_CODE] G90 G94 G54"
"G0 [ZH]"
"G0 [XH] [YH]"
"( Tool: [TOOLNAME] )"
"[S] M3"
"G4 P3"
"( [TOOLPATH_NAME] )"

begin RAPID_MOVE
"G0 [X] [Y] [Z]"

begin FIRST_FEED_MOVE
"G1 [X] [Y] [Z] [F]"

begin FEED_MOVE
"G1 [X] [Y] [Z] [F]"

begin DWELL_MOVE
"G4 [DWELL]"

begin NEW_SEGMENT
"( [TOOLPATH_NAME] )"
"[S] M3"

begin FOOTER
"G0 [ZH]"
"M5"
"M30"
