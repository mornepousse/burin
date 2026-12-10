//! Tests of the variables folder.

use super::*;

#[test]
fn a_docvars_file_goes_out_and_back_in() {
    let rows = vec![("thick".to_string(), 0.75), ("tab_len".to_string(), 0.1)];
    let text = docvars_text(&rows);
    assert_eq!(text, "[DocumentVariables]\nVersion=1\n\n[Variables]\nthick=0.75\ntab_len=0.1\n");
    let mut mine = vec![("thick".to_string(), 1.0), ("width".to_string(), 3.0)];
    assert_eq!(read_docvars(&text, &mut mine), Ok(0));
    assert_eq!(
        mine,
        vec![("thick".to_string(), 0.75), ("width".to_string(), 3.0), ("tab_len".to_string(), 0.1)],
        "same name takes the file's value"
    );
}

#[test]
fn a_docvars_file_must_say_its_version() {
    let mut rows = Vec::new();
    assert!(read_docvars("[Variables]\na=1\n", &mut rows).is_err());
    assert!(read_docvars("[DocumentVariables]\nVersion=2\n[Variables]\na=1\n", &mut rows).is_err());
    assert!(read_docvars("[DocumentVariables]\nVersion=1\n[Variables]\na=x\n", &mut rows).is_err());
    assert!(rows.is_empty(), "nothing taken from a file that's refused");
    assert_eq!(read_docvars("\u{feff}[DocumentVariables]\r\nVersion=1\r\n[Variables]\r\na = 2.5\r\n", &mut rows), Ok(0));
    assert_eq!(rows, vec![("a".to_string(), 2.5)]);
    let odd = format!("[DocumentVariables]\nVersion=1\n[Variables]\n2nd=1\nb_1=2\nc={}\n", f64::MAX);
    assert_eq!(read_docvars(&odd, &mut rows), Ok(2), "a bad name and the no-value mark are left out");
    assert_eq!(rows, vec![("a".to_string(), 2.5), ("b_1".to_string(), 2.0)]);
}

#[test]
fn names_must_be_good_and_different() {
    assert!(App::variables_problem(&[("depth".into(), 1.0), ("width2".into(), 2.0)]).is_none());
    assert!(App::variables_problem(&[("2nd".into(), 1.0)]).is_some());
    assert!(App::variables_problem(&[("a".into(), 1.0), ("a".into(), 2.0)]).is_some());
}
