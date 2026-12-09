+ ShopBot (OpenSBP), inch. Checks the controller is set to inch first. Speeds in units a second; spindle by C6/C7 and TR (a spindle controller).
+ Comes with Burin, written from the controller's documentation:
+   ShopBot Command Reference and Programming Handbook
+   https://cam.autodesk.com/posts/posts/shopbot.cps
+ Arcs are written as short straight lines. Try the first file in the air above the material.

POST_NAME = "ShopBot (inch) (*.sbp)"
FILE_EXTENSION = "sbp"
UNITS = "INCH"
LINE_ENDING = "[13][10]"

VAR X_POSITION = [X|A||1.4]
VAR Y_POSITION = [Y|A||1.4]
VAR Z_POSITION = [Z|A||1.4]
VAR X_HOME_POSITION = [XH|A||1.4]
VAR Y_HOME_POSITION = [YH|A||1.4]
VAR Z_HOME_POSITION = [ZH|A||1.4]
VAR SAFE_Z_HEIGHT = [SAFEZ|A||1.4]
VAR CUT_RATE = [FC|A||1.2|0.0166667]
VAR PLUNGE_RATE = [FP|A||1.2|0.0166667]
VAR SPINDLE_SPEED = [S|A||1.0]
VAR DWELL_TIME = [DWELL|A||1.1]

begin HEADER
"' [TP_FILENAME] - [PRODUCT] - [DATE] [TIME]"
"IF %(25)=1 THEN GOTO UNIT_ERROR"
"SA"
"MS,[FC],[FP]"
"J3,[XH],[YH],[ZH]"
"' Tool: [TOOLNAME]"
"TR,[S]"
"C6"
"PAUSE 2"
"' [TOOLPATH_NAME]"

begin RAPID_MOVE
"J3,[X],[Y],[Z]"

begin FEED_MOVE
"M3,[X],[Y],[Z]"

begin DWELL_MOVE
"PAUSE [DWELL]"

begin TOOLCHANGE
"C7"
"JZ,[SAFEZ]"
"' Change to tool [T]: [TOOLNAME], then click OK"
"PAUSE"
"MS,[FC],[FP]"
"TR,[S]"
"C6"
"PAUSE 2"

begin NEW_SEGMENT
"' [TOOLPATH_NAME]"
"MS,[FC],[FP]"

begin FOOTER
"JZ,[ZH]"
"J2,[XH],[YH]"
"C7"
"END"
""
"UNIT_ERROR:"
"CN, 91"
"END"
