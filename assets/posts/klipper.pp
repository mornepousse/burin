+ Klipper used for milling, millimetres. Arcs need a [gcode_arcs] section in printer.cfg. M3 and M5 are the macros of Klipper's PWM tool example, where S runs 0 to 255, so the spindle runs at full power (S255). No M6 (one tool per file) and no M30 (Klipper stops the file with an error on it). Comments with ;. Dwell in milliseconds.
+ Comes with Burin, written from the controller's documentation:
+   https://www.klipper3d.org/G-Codes.html
+   https://www.klipper3d.org/Using_PWM_Tools.html
+   https://github.com/Klipper3d/klipper/blob/master/config/sample-pwm-tool.cfg
+   https://github.com/Klipper3d/klipper/blob/master/klippy/extras/gcode_arcs.py
+ Try the first file in the air above the material.

POST_NAME = "Klipper CNC (mm) (*.gcode)"
FILE_EXTENSION = "gcode"
UNITS = "MM"
LINE_ENDING = "[10]"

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
VAR DWELL_TIME = [DWELL|A|P|1.0|1000]

begin HEADER
"; [TP_FILENAME] - [PRODUCT] - [DATE] [TIME]"
"G90"
"G0 [ZH]"
"G0 [XH] [YH]"
"; Tool: [TOOLNAME]"
"M3 S255"
"G4 P3000"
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
"M3 S255"

begin FOOTER
"G0 [ZH]"
"G0 [XH] [YH]"
"M5"
