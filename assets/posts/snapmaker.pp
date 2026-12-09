+ Snapmaker 2.0 and Artisan with the CNC toolhead, millimetres (the Artisan knows no G20). Arcs are written as short straight lines: Snapmaker lists G2/G3 as not verified. The spindle runs at full power (M3 P100: P is a percentage on both toolheads). No M30 (Marlin deletes a file with it) and tool changes aren't documented: one tool per file. Dwell G4 S in seconds.
+ Comes with Burin, written from the controller's documentation:
+   https://wiki.snapmaker.com/en/Snapmaker_Luban/manual/2_supported_gcode_references
+   https://wiki.snapmaker.com/en/Snapmaker_Luban/manual/artisan_supported_gcode_references
+ Try the first file in the air above the material.

POST_NAME = "Snapmaker CNC (mm) (*.gcode)"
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
VAR DWELL_TIME = [DWELL|A|S|1.2]

begin HEADER
"; [TP_FILENAME] - [PRODUCT] - [DATE] [TIME]"
"G21 G90"
"G0 [ZH]"
"G0 [XH] [YH]"
"; Tool: [TOOLNAME]"
"M3 P100"
"G4 S3"
"; [TOOLPATH_NAME]"

begin RAPID_MOVE
"G0 [X] [Y] [Z]"

begin FIRST_FEED_MOVE
"G1 [X] [Y] [Z] [F]"

begin FEED_MOVE
"G1 [X] [Y] [Z] [F]"

begin DWELL_MOVE
"G4 [DWELL]"

begin NEW_SEGMENT
"; [TOOLPATH_NAME]"
"M3 P100"

begin FOOTER
"G0 [ZH]"
"G0 [XH] [YH]"
"M5"
