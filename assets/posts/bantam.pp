+ Bantam Tools desktop milling machines (TinyG inside), in the job's unit. Bantam's software uses work offset G55 only, so the file sets G55. M6 T asks for the next tool. No M4, no coolant, no G40 to G51: Bantam refuses them. Dwell in seconds. Bantam's G-code page refuses automated reading: this was written from extracts of it and from TinyG's reference.
+ Comes with Burin, written from the controller's documentation:
+   https://support.bantamtools.com/hc/en-us/articles/115001656393-G-code-Reference
+   https://support.bantamtools.com/hc/en-us/articles/115001656253-Troubleshooting
+   https://github.com/synthetos/TinyG/wiki/Gcode-Support
+ Try the first file in the air above the material.

POST_NAME = "Bantam Tools (*.gcode)"
FILE_EXTENSION = "gcode"
LINE_ENDING = "[10]"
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
VAR DWELL_TIME = [DWELL|A|P|1.2]

begin HEADER
"( [TP_FILENAME] - [PRODUCT] - [DATE] [TIME] )"
"G0 G90 G94 G17"
"[UNIT_CODE]"
"G55"
"( Tool: [TOOLNAME] )"
"M6 T[T]"
"G0 [ZH]"
"G0 [XH] [YH]"
"[S] M3"
"G4 P3"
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
"G4 [DWELL]"

begin TOOLCHANGE
"M5"
"G0 [SAFEZ]"
"( Tool: [TOOLNAME] )"
"M6 T[T]"
"[S] M3"
"G4 P3"

begin NEW_SEGMENT
"( [TOOLPATH_NAME] )"
"[S] M3"

begin FOOTER
"G0 [ZH]"
"G0 [XH] [YH]"
"M5"
"M30"
