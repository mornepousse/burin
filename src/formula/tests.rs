//! Tests of the sums.

use super::*;

fn job() -> Context {
    Context {
        variables: vec![Variable { name: "depth".into(), value: 0.75 }, Variable { name: "Tab_2".into(), value: 2.0 }],
        width: 24.0,
        height: 18.0,
        thickness: 0.75,
        metric: false,
    }
}

#[test]
fn a_plain_number_isnt_a_sum() {
    for text in ["12", "-3.5", "1,5", " 4 "] {
        assert!(!is_formula(text), "{text}");
    }
    for text in ["2*3", "3-1", "W/2", "{depth}", "1e3"] {
        assert!(is_formula(text), "{text}");
    }
}

#[test]
fn sums_use_the_jobs_size_pi_units_and_variables() {
    let c = job();
    assert_eq!(evaluate("W/2", &c), Ok(12.0));
    assert_eq!(evaluate("= h - 1", &c), Ok(17.0));
    assert_eq!(evaluate("{depth}/3", &c), Ok(0.25));
    assert_eq!(evaluate("2*{Tab_2}^2", &c), Ok(8.0));
    assert_eq!(evaluate("-(2+3)*2", &c), Ok(-10.0));
    assert!((evaluate("10*i", &c).unwrap() - 0.3937).abs() < 1e-9);
    // `p` is this rounded value on purpose, not the exact one.
    let rounded_pi: f64 = PI_TEXT.parse().unwrap();
    assert!((evaluate("p", &c).unwrap() - rounded_pi).abs() < 1e-12);
    assert_eq!(evaluate("1,5*2", &c), Ok(3.0), "a comma is a dot");
}

#[test]
fn powers_and_factorials_go_left_to_right() {
    let c = job();
    assert_eq!(evaluate("2^3^2", &c), Ok(64.0), "split at the rightmost ^");
    assert_eq!(evaluate("3!", &c), Ok(6.0));
    assert_eq!(evaluate("0!", &c), Ok(1.0));
    assert_eq!(evaluate("2*3!", &c), Ok(12.0));
    assert_eq!(evaluate("3!^2", &c), Ok(36.0));
    assert_eq!(evaluate("2^3!", &c), Ok(40320.0), "(2^3)!, same rank");
    assert_eq!(evaluate("4.7!", &c), Ok(24.0), "cut to a whole number");
    assert_eq!(evaluate("2*-3", &c), Ok(-6.0), "a minus after an operator is a sign");
    assert_eq!(evaluate("(-3)!", &c), Err(FormulaError::Expression));
    assert_eq!(evaluate("171!", &c), Err(FormulaError::Expression));
}

#[test]
fn the_feet_sign_counts_whats_before_it_in_feet() {
    let c = job();
    assert_eq!(evaluate("5'", &c), Ok(60.0));
    assert_eq!(evaluate("5'+6", &c), Ok(66.0));
    assert_eq!(evaluate("5'6", &c), Ok(66.0), "Burin adds the + that is left out");
    assert_eq!(evaluate("2+3'", &c), Ok(60.0), "everything before it");
    assert_eq!(evaluate("1'2'", &c), Ok(168.0));
    assert!(is_formula("5'"));
}

#[test]
fn what_goes_wrong_is_said() {
    let c = job();
    assert_eq!(evaluate("(2+3", &c), Err(FormulaError::Brackets));
    assert_eq!(evaluate("1.2.3+1", &c), Err(FormulaError::Dots));
    assert_eq!(evaluate("4/(2-2)", &c), Err(FormulaError::DivideByZero));
    assert_eq!(evaluate("{Depth}", &c), Err(FormulaError::Unknown("Depth".into())), "names are matched exactly");
    assert_eq!(evaluate("2*", &c), Err(FormulaError::Expression));
}

#[test]
fn names_start_with_a_letter() {
    assert!(valid_name("depth") && valid_name("Tab_2") && valid_name("é"));
    assert!(!valid_name("2nd") && !valid_name("_x") && !valid_name("a b") && !valid_name(""));
}

#[test]
fn the_answer_shows_to_the_places_of_its_unit() {
    assert_eq!(shown("W/2", 12.0, "in", false), "W/2 = 12.0000 in");
    assert_eq!(shown("W/2", 300.0, "mm", true), "W/2 = 300.000 mm");
}

#[test]
fn data_and_placeholders_are_read() {
    assert_eq!(placeholders("Hello ##name## ##first## ##name## {a}", DATA_MARK, DATA_MARK), ["name", "first"]);
    assert_eq!(placeholders("Hello ##name## {a}", "{", "}"), ["a"]);
    assert_eq!(filled("Hi ##name##!", DATA_MARK, DATA_MARK, &|n| (n == "name").then(|| "Anne".to_string())), "Hi Anne!");
    assert_eq!(filled("##other## stays", DATA_MARK, DATA_MARK, &|_| None), "##other## stays");
    let (names, lines) = read_data("nom;prenom\nMartin;Anne\n\nDurand;Paul\n", true);
    assert_eq!(names, ["nom", "prenom"]);
    assert_eq!(lines, [vec!["Martin", "Anne"], vec!["Durand", "Paul"]]);
    let (names, lines) = read_data("a,b\nc,d", false);
    assert!(names.is_empty());
    assert_eq!(lines.len(), 2);
}

#[test]
fn a_name_can_ask_for_zeros_in_front() {
    let of = |value: &'static str| move |n: &str| (n == "a").then(|| value.to_string());
    let braces = |text: &str, value: &'static str| filled(text, "{", "}", &of(value));
    assert_eq!(braces("A-{a:4}", "7"), "A-0007");
    assert_eq!(braces("A-{ a : 04 }/{a}", "7"), "A-0007/7");
    assert_eq!(braces("{a:4}", "12345"), "12345", "never cut short");
    assert_eq!(braces("{a:4}", "-7"), "-0007");
    assert_eq!(braces("{a:3}", "7.5"), "007.5");
    assert_eq!(braces("{a:4}", "Anne"), "Anne", "not a number");
    assert_eq!(braces("{a:4}", ""), "");
    assert_eq!(braces("{b:4} {a:x} {a:0} {a:99} {a:}", "7"), "{b:4} {a:x} {a:0} {a:99} {a:}", "left as written");
    // Data too, where a spreadsheet drops the zeros; a column whose name really ends so comes first.
    assert_eq!(filled("##a:4##", DATA_MARK, DATA_MARK, &of("7")), "0007");
    assert_eq!(filled("{a:4}", "{", "}", &|n| (n == "a:4").then(|| "x".to_string())), "x");
    assert_eq!(placeholders("##no:4## ##no## ##a:b##", DATA_MARK, DATA_MARK), ["no", "a:b"]);
}

#[test]
fn a_table_is_read_as_spreadsheets_write_it() {
    let lines = |text: &str| Separator::of(text).lines(text);
    assert_eq!(lines("\"Durand, Paul\",12\n"), [["Durand, Paul", "12"]]);
    assert_eq!(lines("\"a;b\",c"), [["a;b", "c"]], "a separator in quotes doesn't make the columns");
    assert_eq!(lines("\"un \"\"beau\"\" jour\";2"), [["un \"beau\" jour", "2"]]);
    assert_eq!(lines("\"one\r\ntwo\"\tx\r\n\r\ny\tz\r\n"), [["one\ntwo", "x"], ["y", "z"]]);
    assert_eq!(lines(" \" a \" , b ,,\n , "), [vec![" a ", "b", "", ""], vec!["", ""]]);
    assert_eq!(lines("5\" pipe,2\n\"3,4\n\"6,7"), [["5\" pipe", "2"], ["\"3", "4"], ["\"6", "7"]], "quotes that don't pair up");
    assert_eq!(lines("\u{FEFF}a,b"), [["a", "b"]]);
    assert_eq!(Separator::Space.lines("  one \"two three\"  four \n\nx"), [vec!["one", "two three", "four"], vec!["x"]]);
    assert!(lines("").is_empty() && lines("\n \n").is_empty());
}

#[test]
fn a_file_of_data_is_read_whatever_wrote_it() {
    assert_eq!(text_of_file("é€,x".as_bytes()), "é€,x");
    assert_eq!(text_of_file("\u{FEFF}é€,x".as_bytes()), "é€,x");
    assert_eq!(text_of_file(b"\xE9\x80,\x9Cuf"), "é€,œuf");
    let utf16: Vec<u8> = "\u{FEFF}é€\tx".encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_eq!(text_of_file(&utf16), "é€\tx");
}
