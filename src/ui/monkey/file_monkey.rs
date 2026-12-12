//! The file monkey: good files of every kind, damaged at random and opened as a dropped file is.

use super::dice::Dice;
use super::{panic_quietly_here, panic_text, shapes_are_sound};
use crate::import::crv3d::tests::{material, sample, sample_compound};
use crate::ui::app::App;
use std::time::Duration;

/// Odd things to put in a file.
const ODD_BYTES: &[&[u8]] = &[
    b"-",
    b"0",
    b"-0",
    b"1e308",
    b"-1e308",
    b"1e-308",
    b"NaN",
    b"inf",
    b"99999999999999999999",
    b"4294967295",
    b"-2147483648",
    b"\n",
    b"\r\n",
    b"\0",
    b" ",
    b",",
    b".",
    b"..",
    b"(",
    b")",
    b"<",
    b">",
    b"/>",
    b"%",
    b"*",
    b"\"",
    b"'",
    b"{",
    b"}",
    b"[",
    b"]",
    b"0\n",
    b"\n0\n",
    b"G2",
    b"G3",
    b"G36*",
    b"G37*",
    b"D03*",
    b"M48\n",
    b"T1C0\n",
    b"stream",
    b"endstream",
    b"obj",
    b"endobj",
    b"\xff\xff\xff\xff",
    b"\x00\x00\x00\x00",
    b"\xff\xfe",
    b"\x80",
    b"\xe2\x82",
];

pub(super) fn damaged(good: &[u8], dice: &mut Dice) -> Vec<u8> {
    let mut b = good.to_vec();
    for _ in 0..1 + dice.below(4) {
        let n = b.len();
        match dice.below(7) {
            0 if n > 0 => {
                let i = dice.below(n);
                b[i] = dice.next() as u8;
            }
            1 if n > 0 => {
                let i = dice.below(n);
                let len = 1 + dice.below(64.min(n - i));
                b.drain(i..i + len);
            }
            2 if n > 0 => {
                let i = dice.below(n);
                let len = 1 + dice.below(256.min(n - i));
                let part: Vec<u8> = b[i..i + len].to_vec();
                let at = dice.below(n + 1);
                b.splice(at..at, part.iter().copied().cycle().take(len * (1 + dice.below(4))));
            }
            3 => {
                let at = dice.below(n + 1);
                b.splice(at..at, dice.pick(ODD_BYTES).iter().copied());
            }
            4 if n > 0 => b.truncate(dice.below(n)),
            5 if n > 0 => {
                // A digit made another: numbers that still look like numbers.
                let digits: Vec<usize> = (0..n).filter(|&i| b[i].is_ascii_digit()).collect();
                if !digits.is_empty() {
                    let i = *dice.pick(&digits);
                    b[i] = b'0' + dice.below(10) as u8;
                }
            }
            _ if n > 0 => {
                // A sign flipped or a minus put before a number.
                let i = dice.below(n);
                if b[i] == b'-' {
                    b.remove(i);
                } else {
                    b.insert(i, b'-');
                }
            }
            _ => {}
        }
    }
    b
}

/// Good files of every kind, by their file ending.
pub(super) fn good_files() -> Vec<(&'static str, Vec<u8>)> {
    let mut app = App::for_tests();
    app.load_sample();
    let paths: Vec<crate::geom::Path> = app.work.doc.vectors.iter().flat_map(|v| v.paths.iter().cloned()).collect();
    let (w, h) = (app.work.doc.job.width(), app.work.doc.job.height());
    let mut files: Vec<(&'static str, Vec<u8>)> = vec![
        ("crv3d", sample_compound(&material([0.0, -200.0, -13.0], [300.0, 0.0, 0.0], 3), &sample())),
        ("burin", serde_json::to_vec(&app.work.doc).unwrap()),
        ("dxf", crate::export::dxf_text(&paths).into_bytes()),
        ("svg", crate::export::svg_text(&paths, w, h, "in").into_bytes()),
        ("pdf", crate::export::pdf_bytes(&paths, w, h, 72.0)),
        ("eps", crate::export::eps_text(&paths, w, h, 72.0).into_bytes()),
        ("ai", crate::export::ai_text(&paths, 72.0).into_bytes()),
        ("drl", b"M48\nMETRIC,TZ\nT1C0.800\nT2C3.0\n%\nG90\nG05\nT1\nX010000Y010000\nX020000Y010000\nT2\nX5.0Y5.0\nX1.0Y1.0G85X6.0Y1.0\nG00X0Y0\nM15\nG01X5Y5\nM16\nM30\n".to_vec()),
        ("gbr", b"%FSLAX46Y46*%\n%MOMM*%\n%AMRoundRect*\n0 comment*\n4,1,4,$2,$3,$4,$5,$6,$7,$8,$9,$2,$3,0*\n1,1,$1+$1,$2,$3*\n20,1,$1+$1,$2,$3,$4,$5,0*\n21,1,1,2,0,0,45*\n5,1,6,0,0,2,0*\n7,0,0,2,1,0.2,0*%\n%ADD10C,0.5*%\n%ADD11R,2X1*%\n%ADD12O,2X1*%\n%ADD13P,2X5X0*%\n%ADD14RoundRect,0.25X-0.75X-0.5X0.75X-0.5X0.75X0.5X-0.75X0.5X0*%\nD10*\nX0Y0D02*\nX10000000Y0D01*\nG75*\nG03*\nX0Y10000000I-5000000J5000000D01*\nG01*\nD11*\nX3000000Y3000000D03*\nD12*\nX5000000Y3000000D03*\nD13*\nX7000000Y3000000D03*\nD14*\nX9000000Y3000000D03*\nG36*\nX0Y0D02*\nX2000000Y0D01*\nX2000000Y2000000D01*\nX0Y0D01*\nG37*\n%LPC*%\nX1000000Y1000000D03*\n%LPD*%\nM02*\n".to_vec()),
        ("gko", b"%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.1*%\nD10*\nX0Y0D02*\nX50000000Y0D01*\nX50000000Y30000000D01*\nG74*\nG02*\nX0Y30000000I25000000J0D01*\nX0Y0D01*\nM02*\n".to_vec()),
        ("nc", b"%\n(test)\nG21 G90 G17\nG0 Z5\nG0 X0 Y0\nM3 S12000\nG1 Z-1 F100\nG1 X10 Y0 F800\nG2 X20 Y10 I0 J10\nG3 X10 Y20 R10\nG1 X0 Y0 Z-2\nG0 Z5\nM5\nM30\n%\n".to_vec()),
        ("stl", b"solid c\nfacet normal 0 0 1\nouter loop\nvertex 0 0 1\nvertex 10 0 1\nvertex 0 10 1\nendloop\nendfacet\nfacet normal 0 0 1\nouter loop\nvertex 10 0 2\nvertex 10 10 2\nvertex 0 10 1\nendloop\nendfacet\nendsolid c\n".to_vec()),
        ("pp", b"POST_NAME = \"Router (mm) (*.tap)\"\nFILE_EXTENSION = \"tap\"\nUNITS = \"MM\"\nVAR X_POSITION = [X|C|X|1.1]\nVAR Y_POSITION = [Y|C|Y|1.1]\nVAR Z_POSITION = [Z|C|Z|1.1]\nbegin HEADER\n\"(file [TP_FILENAME])\"\nbegin RAPID_MOVE\n\"G0 [X][Y][Z]\"\nbegin FEED_MOVE\n\"G1 [X][Y][Z]\"\nbegin FOOTER\n\"END\"\n".to_vec()),
    ];
    // A binary STL, two triangles.
    let mut stl = vec![0u8; 80];
    stl.extend_from_slice(&2u32.to_le_bytes());
    for tri in [[[0.0f32, 0.0, 0.0], [5.0, 0.0, 1.0], [0.0, 5.0, 2.0]], [[5.0, 0.0, 1.0], [5.0, 5.0, 3.0], [0.0, 5.0, 2.0]]] {
        stl.extend_from_slice(&[0u8; 12]);
        for v in tri {
            for c in v {
                stl.extend_from_slice(&c.to_le_bytes());
            }
        }
        stl.extend_from_slice(&[0u8; 2]);
    }
    files.push(("stl", stl));
    // The test files kept on this computer, when they are there.
    for dir in ["", "pcb"] {
        let Some(dir) = crate::ui::ui_tests::local_job(dir) else { continue };
        let entries = std::fs::read_dir(&dir).unwrap();
        let mut found: Vec<_> = entries.flatten().map(|e| e.path()).collect();
        found.sort();
        for path in found {
            let ending = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            let known = ["crv3d", "dxf", "svg", "drl", "gbr", "gko", "gtl"].iter().find(|k| **k == ending);
            if let (Some(k), Ok(bytes)) = (known, std::fs::read(&path)) {
                if bytes.len() <= 2_000_000 {
                    files.push((k, bytes));
                }
            }
        }
    }
    files
}

/// Opens a file as a dropped file is opened, in a program of its own, and says what went wrong.
pub(super) fn open_damaged(ending: &str, bytes: Vec<u8>, dir: &std::path::Path, n: usize) -> Result<(), String> {
    let path = dir.join(format!("case-{n}.{ending}"));
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    let ending = ending.to_string();
    let (send, receive) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        // The panic is caught and reported below; its message would only clutter the output.
        panic_quietly_here();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut app = App::for_tests();
            match ending.as_str() {
                "crv3d" => {
                    let _ = app.open_project(&path);
                }
                "burin" => {
                    let _ = app.open_path(path.clone());
                }
                _ => app.open_picked(path.clone()),
            }
            shapes_are_sound(&app)
        }));
        let _ = send.send(match outcome {
            Ok(sound) => sound,
            Err(e) => Err(format!("crashed: {}", panic_text(e.as_ref()))),
        });
    });
    match receive.recv_timeout(Duration::from_secs(20)) {
        Ok(result) => {
            let _ = thread.join();
            result
        }
        Err(_) => Err("still busy after 20 s (hangs?)".into()),
    }
}
