use super::*;
use burin_model3d::relief::ToolKind;

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn a_table_in_english_with_commas() {
    let csv = "Number,Name,Type,Diameter,Flutes,Stepdown,Stepover,Feed,Plunge,RPM,Units\n\
               3,Little flat,Flat End Mill,6,2,3,40%,1500,500,18000,mm\n\
               4,Round one,Ball End Mill,0.25,2,0.1,0.15,80,20,16000,inch\n";
    let read = read(csv.as_bytes(), true).unwrap();
    let tools = read.tools();
    assert_eq!(tools.len(), 2);
    let flat = &tools[0];
    assert_eq!(flat.name, "Little flat");
    assert_eq!(flat.kind, ToolKind::EndMill);
    assert!(flat.metric);
    assert!(near(flat.dia, 6.0) && near(flat.pass_depth, 3.0) && near(flat.stepover, 0.4));
    assert!(near(flat.feed, 1500.0) && near(flat.plunge, 500.0) && near(flat.rpm, 18000.0));
    assert_eq!(flat.number, 3);
    assert!(flat.notes.contains("2 flutes"), "{}", flat.notes);
    let ball = &tools[1];
    assert_eq!(ball.kind, ToolKind::BallNose);
    assert!(!ball.metric, "its own unit");
    assert!(near(ball.stepover, 0.15) && near(ball.dia, 0.25));
}

#[test]
fn a_table_in_french_with_semicolons_and_decimal_commas() {
    let csv = "N°;Nom;Type d'outil;Diamètre (mm);Angle;Dents;Passe;Pas;Avance;Plongée;Vitesse de broche\n\
               7;Fraise en V;Fraise en V;12,7;90°;1;2,5;10 %;1200;400;16000\n\
               8;Foret;Foret;3;;;3;;300;150;10000\n";
    let read = read(csv.as_bytes(), false).unwrap();
    let tools = read.tools();
    assert_eq!(tools.len(), 2);
    assert_eq!(tools[0].kind, ToolKind::VBit);
    assert!(tools[0].metric, "the column says mm, over the choice");
    assert!(near(tools[0].dia, 12.7) && near(tools[0].angle, 90.0) && near(tools[0].pass_depth, 2.5));
    assert!(near(tools[0].stepover, 0.1));
    assert_eq!(tools[0].number, 7);
    assert_eq!(tools[1].kind, ToolKind::Drill);
    assert!(near(tools[1].feed, 300.0));
}

#[test]
fn a_table_with_tabs_and_no_unit_takes_the_one_chosen() {
    let tsv = "name\tdia\tstep over\n\"Wide, flat\"\t1/4\t0.1\n";
    let inch = read(tsv.as_bytes(), false).unwrap();
    assert!(!inch.tools()[0].metric);
    assert!(near(inch.tools()[0].dia, 0.25));
    assert_eq!(inch.tools()[0].name, "Wide, flat");
    assert!(read(tsv.as_bytes(), true).unwrap().tools()[0].metric);
}

#[test]
fn a_table_in_latin_letters_reads_its_accents() {
    let bytes = b"Nom;Diam\xe8tre;Type\nPlate;6;fraise droite\n";
    let read = read(bytes, true).unwrap();
    assert_eq!(read.tools().len(), 1);
    assert_eq!(read.tools()[0].kind, ToolKind::EndMill);
}

#[test]
fn rows_burin_cannot_use_are_left_out_and_said() {
    let csv = "name,type,diameter,angle\nA,end mill,6,\nB,thread mill,6,\nC,v-bit,10,\nD,end mill,,\nE,end mill,6,\n";
    let mut read = read(csv.as_bytes(), true).unwrap();
    assert_eq!(read.left_out(LeftOutTool::UnknownKind), 1);
    assert_eq!(read.left_out(LeftOutTool::NoAngle), 1);
    assert_eq!(read.left_out(LeftOutTool::NoDiameter), 1);
    let mut list = Vec::new();
    let said = read.add_to(&mut list);
    assert_eq!(list.len(), 1, "E is the same cutter as A");
    assert_eq!(read.left_out(LeftOutTool::AlreadyThere), 1);
    assert!(said.starts_with("1 tool came in. Left out:"), "{said}");
    assert!(said.contains("1 already in the list"), "{said}");
}

#[test]
fn tools_already_in_the_list_are_not_added_twice_whatever_their_unit() {
    let mut list = burin_cam::toolpath::default_tools();
    let before = list.len();
    // Burin's own 6 mm end mill, and a quarter inch one said in millimetres.
    let csv = "type,diameter,units\nend mill,6,mm\nend mill,6.35,mm\nend mill,7,mm\n";
    let said = read(csv.as_bytes(), true).unwrap().add_to(&mut list);
    assert_eq!(list.len(), before + 1, "{said}");
    assert!(near(list[before].dia, 7.0));
    assert_eq!(list[before].number, before as u32 + 1, "the next free number");
}

#[test]
fn a_json_library_with_grouped_keys() {
    let json = r#"{"data": [
        {"type": "flat end mill", "unit": "millimeters", "description": "Six flat",
         "geometry": {"DC": 6, "NOF": 3, "LCF": 22, "RE": 0},
         "post-process": {"number": 5, "comment": "for wood"},
         "start-values": {"presets": [{"n": 18000, "v_f": 2000, "v_f_plunge": 600, "stepdown": 2, "stepover": 2.4}]}},
        {"type": "chamfer mill", "unit": "inches", "description": "Chamfer",
         "geometry": {"DC": 0.5, "TA": 45}},
        {"type": "bull nose end mill", "unit": "millimeters", "geometry": {"DC": 10, "RE": 1}},
        {"type": "holder", "description": "A holder"}
    ]}"#;
    let read = read(json.as_bytes(), false).unwrap();
    let tools = read.tools();
    assert_eq!(tools.len(), 3);
    let flat = &tools[0];
    assert_eq!(flat.name, "Six flat");
    assert!(flat.metric);
    assert!(near(flat.dia, 6.0) && near(flat.flute_length, 22.0) && near(flat.rpm, 18000.0));
    assert!(near(flat.feed, 2000.0) && near(flat.plunge, 600.0) && near(flat.pass_depth, 2.0));
    assert!(near(flat.stepover, 0.4), "2.4 of 6 is a length: {}", flat.stepover);
    assert_eq!(flat.number, 5);
    assert!(flat.notes.contains("for wood") && flat.notes.contains("3 flutes"), "{}", flat.notes);
    assert_eq!(tools[1].kind, ToolKind::VBit);
    assert!(near(tools[1].angle, 90.0), "twice the half angle");
    assert!(!tools[1].metric);
    assert_eq!(tools[2].kind, ToolKind::EndMill);
    assert!(tools[2].notes.contains("Corner radius 1"), "{}", tools[2].notes);
    assert_eq!(read.left_out(LeftOutTool::UnknownKind), 1, "the holder");
}

#[test]
fn a_json_list_of_plain_tool_objects() {
    let json = r#"[{"name": "Engraver", "kind": "engraving", "diameter": 3.175, "tipDiameter": 0.2, "angle": 30,
                    "feedRate": 800, "plungeRate": 200, "spindleSpeed": 20000, "units": "mm"}]"#;
    let read = read(json.as_bytes(), false).unwrap();
    let t = &read.tools()[0];
    assert_eq!(t.kind, ToolKind::Engraving);
    assert!(near(t.dia, 0.2), "the tip cuts");
    assert!(near(t.angle, 30.0) && near(t.feed, 800.0) && near(t.rpm, 20000.0));
}

#[test]
fn burin_own_tool_lists_still_come_in() {
    let mut own = burin_cam::toolpath::default_tools();
    own.truncate(2);
    own[0].dia = 0.3;
    own[1].dia = 0.4;
    let text = serde_json::to_string(&own).unwrap();
    let mut list = burin_cam::toolpath::default_tools();
    let before = list.len();
    read(text.as_bytes(), true).unwrap().add_to(&mut list);
    assert_eq!(list.len(), before + 2);
}

#[test]
fn files_that_are_not_tool_lists_say_so() {
    assert!(read(b"", true).is_err());
    assert!(read(b"hello, world\n1,2\n", true).is_err(), "no diameter column");
    assert!(read(b"{ not json", true).is_err());
    assert!(read(b"[]", true).unwrap().tools().is_empty());
    assert!(read(b"name,diameter\n", true).is_err(), "names, and no tool");
}

#[test]
fn a_line_break_in_a_tools_name_is_a_space() {
    // A table: a quoted cell may hold a line break.
    let csv = "Name,Type,Diameter\n\"Six\nG0 Z-30\",Flat End Mill,6\n";
    let read_csv = read(csv.as_bytes(), true).unwrap();
    assert_eq!(read_csv.tools()[0].name, "Six G0 Z-30");
    // A library of another program.
    let json = "{\"data\": [{\"type\": \"flat end mill\", \"unit\": \"millimeters\", \"description\": \"Six\\r\\nG0\\u2028Z-30\\u0085\", \"geometry\": {\"DC\": 6}}]}";
    assert_eq!(read(json.as_bytes(), true).unwrap().tools()[0].name, "Six  G0 Z-30", "trimmed at its end");
    // Burin's own list.
    let mut own = burin_cam::toolpath::default_tools();
    own.truncate(1);
    own[0].name = "Six\nG0 Z-30\t(x)".into();
    let text = serde_json::to_string(&own).unwrap();
    assert_eq!(read(text.as_bytes(), true).unwrap().tools()[0].name, "Six G0 Z-30 (x)");
}
