//! Damaged files: every reader is given its file cut short at every length, with bytes changed at
//! random, with its numbers swapped for absurd ones, and plain noise. None may panic or hang:
//! whatever can't be read gives an error or nothing.
//!
//! BURIN_DAMAGE=20000 cargo test --release --test damaged    tries that many of each kind of damage.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used, reason = "a test stops at the first thing wrong")]

mod damage;
use damage::{as_text, survives};

#[test]
fn damaged_dxf_files() {
    let block = "0\nBLOCK\n8\n0\n2\nPLATE\n10\n0\n20\n0\n0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n0\n20\n0\n42\n0.5\n10\n10\n20\n0\n10\n10\n20\n5\n10\n0\n20\n5\n0\nENDBLK\n";
    let entities = "0\nINSERT\n8\nCUT\n2\nPLATE\n10\n100\n20\n50\n70\n3\n71\n2\n44\n20\n45\n20\n0\nINSERT\n8\nENGRAVE\n2\nPLATE\n10\n0\n20\n0\n41\n2\n42\n2\n50\n90\n0\nELLIPSE\n8\nA\n10\n50\n20\n50\n11\n10\n21\n0\n40\n0.5\n41\n0\n42\n6.28\n0\nCIRCLE\n8\nB\n10\n30\n20\n0\n40\n5\n230\n-1\n0\nARC\n8\nB\n10\n0\n20\n0\n40\n3\n50\n10\n51\n200\n0\nSPLINE\n8\nS\n70\n8\n71\n3\n72\n8\n73\n4\n40\n0\n40\n0\n40\n0\n40\n0\n40\n1\n40\n1\n40\n1\n40\n1\n10\n0\n20\n0\n10\n1\n20\n2\n10\n3\n20\n2\n10\n4\n20\n0\n0\nPOLYLINE\n8\nP\n70\n1\n0\nVERTEX\n10\n0\n20\n0\n42\n1\n0\nVERTEX\n10\n5\n20\n5\n0\nSEQEND\n0\nLINE\n8\nL\n10\n0\n20\n0\n11\n9\n21\n9\n0\nTEXT\n8\nT\n10\n0\n20\n0\n40\n2\n1\nhello\n";
    let dxf = format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n{block}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{entities}0\nENDSEC\n0\nEOF\n");
    assert!(burin_files::import::dxfin::read(dxf.as_bytes(), true).unwrap().shapes.len() >= 6, "whole, it reads");
    survives("DXF", dxf.as_bytes(), true, |b| {
        let _ = burin_files::import::dxfin::read(b, true);
    });
}

/// A PDF of one page drawing `content`, compressed or not.
fn pdf(content: &str, compressed: bool) -> Vec<u8> {
    let data = if compressed { miniz_oxide::deflate::compress_to_vec_zlib(content.as_bytes(), 6) } else { content.as_bytes().to_vec() };
    let filter = if compressed { "/Filter /FlateDecode " } else { "" };
    let mut pdf = b"%PDF-1.5\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 720 360] >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Resources << /XObject << /F 5 0 R >> >> >>\nendobj\n5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Matrix [1 0 0 1 2 2] /Length 24 >>\nstream\n0 0 m 5 5 l S /F Do 0 0 m\nendstream\nendobj\n".to_vec();
    pdf.extend_from_slice(format!("4 0 obj\n<< {filter}/Length {} >>\nstream\n", data.len()).as_bytes());
    pdf.extend_from_slice(&data);
    pdf.extend_from_slice(b"\nendstream\nendobj\ntrailer << /Root 1 0 R >>\n%%EOF\n");
    pdf
}

#[test]
fn damaged_pdf_files() {
    let content = "q 1 0 0 1 72 72 cm 0 0 72 36 re S Q\n0.5 w 300 100 m 372 100 l 372 172 l h f 0 0 m 0 72 72 72 72 0 c S /F Do (text (nested) \\051) Tj";
    for compressed in [false, true] {
        let file = pdf(content, compressed);
        assert!(burin_files::import::pdfin::read(&file, 1.0).unwrap().objects.len() >= 3, "whole, it reads");
        survives(if compressed { "compressed PDF" } else { "PDF" }, &file, !compressed, |b| {
            let _ = burin_files::import::pdfin::read(b, 1.0);
        });
    }
}

#[test]
fn damaged_svg_files() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100mm" height="50mm" viewBox="0 0 200 100">
<defs><g id="a"><rect x="20" y="10" width="40" height="20" rx="3"/></g></defs><style>.x{display:none}</style>
<use xlink:href="#a" x="5" y="5" transform="rotate(30 10 10) scale(2 -1) skewX(5)"/>
<path d="M10 10 h5 v-5 l3,3 C1 2 3 4 5 6 s7 8 9 10 Q1 2 3 4 t5 6 A5 3 20 1 0 30 30 z m1 1 l2 2"/>
<circle cx="5" cy="5" r="3"/><ellipse cx="9" cy="9" rx="4" ry="2" transform="matrix(1 2 3 4 5 6)"/>
<polygon points="0,0 10,0 10,10"/><polyline points="1 1 2 2 3 1"/><line x1="0" y1="0" x2="9" y2="9"/></svg>"##;
    assert!(burin_files::import::svg::read(svg, 25.4).unwrap().objects.len() >= 6, "whole, it reads");
    survives("SVG", svg.as_bytes(), true, |b| {
        let _ = burin_files::import::svg::read_file(b, 25.4);
    });
}

#[test]
fn damaged_dxf_hatchings_dimensions_and_texts() {
    let hatch = "0\nHATCH\n8\nH\n10\n0\n20\n0\n91\n2\n92\n2\n72\n1\n73\n1\n93\n3\n10\n0\n20\n0\n42\n0.5\n10\n9\n20\n0\n42\n0\n10\n0\n20\n9\n42\n0\n97\n0\n92\n1\n93\n4\n72\n1\n10\n0\n20\n0\n11\n5\n21\n0\n72\n2\n10\n5\n20\n1\n40\n1\n50\n270\n51\n90\n73\n0\n72\n3\n10\n3\n20\n2\n11\n2\n21\n0\n40\n0.5\n50\n0\n51\n180\n73\n1\n72\n4\n94\n3\n73\n0\n74\n0\n95\n8\n96\n4\n40\n0\n40\n0\n40\n0\n40\n0\n40\n1\n40\n1\n40\n1\n40\n1\n10\n1\n20\n2\n10\n0\n20\n2\n10\n0\n20\n1\n10\n0\n20\n0\n97\n0\n";
    let block = "0\nBLOCK\n8\n0\n2\n*D1\n10\n0\n20\n0\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n30\n21\n0\n0\nMTEXT\n8\n0\n10\n15\n20\n2\n40\n2.5\n71\n8\n3\n{\\fArial;\\S1/2;\n1\n\\P%%c30\\U+00B0}\n0\nENDBLK\n";
    let texts = "0\nDIMENSION\n8\nD\n2\n*D1\n0\nTEXT\n8\nT\n1\nA%%d\n10\n1\n20\n1\n11\n5\n21\n1\n40\n2\n50\n30\n72\n4\n73\n2\n0\nATTRIB\n8\nT\n1\nB\n10\n0\n20\n0\n40\n1\n74\n3\n";
    let dxf = format!("0\nSECTION\n2\nBLOCKS\n{block}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{hatch}{texts}0\nENDSEC\n0\nEOF\n");
    let whole = burin_files::import::dxfin::read(dxf.as_bytes(), true).unwrap();
    assert!(whole.shapes.len() >= 3 && whole.texts.len() == 3, "whole, it reads");
    survives("DXF of hatchings and texts", dxf.as_bytes(), true, |b| {
        let _ = burin_files::import::dxfin::read(b, true);
    });
}

#[test]
fn damaged_svg_layers_and_texts() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" width="100mm" height="50mm" viewBox="0 0 200 100">
<style>.t{font-size:12px;text-anchor:end}</style>
<g inkscape:groupmode="layer" inkscape:label="A"><rect x="1" y="1" width="5" height="5"/><text class="t" x="10 12" y="20" transform="rotate(20)">ab<tspan x="10" y="40" style="font-size:2em">cd</tspan></text></g>
<g inkscape:groupmode="layer" inkscape:label="B" style="display:none"><circle r="3"/></g><circle cx="50" cy="50" r="4"/></svg>"#;
    let whole = burin_files::import::svg::read(svg, 25.4).unwrap();
    assert!(whole.objects.len() == 2 && whole.texts.len() == 1, "whole, it reads");
    survives("SVG of layers and texts", svg.as_bytes(), true, |b| {
        let _ = burin_files::import::svg::read_file(b, 25.4);
    });
}

#[test]
fn damaged_laser_projects() {
    let project = r#"<LightBurnProject><CutSetting type="Cut"><index Value="0"/><name Value="C00"/></CutSetting>
<Shape Type="Rect" CutIndex="0" W="20" H="10" Cr="2"><XForm>1 0 0 1 10 10</XForm></Shape>
<Shape Type="Ellipse" CutIndex="1" Rx="5" Ry="3"><XForm>0.5 0.5 -0.5 0.5 40 0</XForm></Shape>
<Shape Type="Group"><XForm>1 0 0 1 5 5</XForm><Children>
<Shape Type="Path" CutIndex="2" VertID="1" PrimID="1"><XForm>1 0 0 1 0 0</XForm><VertList>V0 0c0x1c1x1V10 0c0x10c0y5c1x1V10 10c0x1c1x10c1y5</VertList><PrimList>L0 1B1 2L2 0</PrimList></Shape>
<Shape Type="Path" CutIndex="2" VertID="1" PrimID="1"><XForm>-1 0 0 1 0 0</XForm></Shape>
</Children></Shape>
<Shape Type="Path" CutIndex="0"><V vx="0" vy="0"/><V vx="3" vy="0" c0x="3" c0y="2"/><V vx="3" vy="3" c1x="5" c1y="3"/><P T="L" p0="0" p1="1"/><P T="B" p0="1" p1="2"/></Shape>
<Shape Type="Path" CutIndex="0"><VertList>V0 0V5 0V5 5</VertList><PrimList>LineClosed</PrimList></Shape>
<Shape Type="Text" CutIndex="1" Str="Hi" H="4" Ah="2"><XForm>1 0 0 1 0 0</XForm></Shape></LightBurnProject>"#;
    let whole = burin_files::import::lbrn::read(project.as_bytes(), 25.4).unwrap();
    assert!(whole.paths.len() == 6 && whole.texts.len() == 1, "whole, it reads");
    survives("laser project", project.as_bytes(), true, |b| {
        let _ = burin_files::import::lbrn::read(b, 25.4);
    });
}

#[test]
fn damaged_plotter_files() {
    let plt = "\x1b.(;\x1b.I81;;17:IN;IP0,0,4000,4000;SC0,100,0,100;SP1;PU10,10;PD20,10,20 20;PR;PD-10,0;PA;PU0,0;SC;SP2;\nPU2000,2000;CI400;PD;AA1600,2000,180,5;AR100,100,-90;PU;ER400,800;EA0,0;RR4,4;DT*;LBlabel*;PE<=_7;LT2;PU;SP0;";
    assert!(burin_files::import::hpgl::read(plt.as_bytes(), 25.4).unwrap().paths.len() >= 5, "whole, it reads");
    survives("plotter file", plt.as_bytes(), true, |b| {
        let _ = burin_files::import::hpgl::read(b, 25.4);
    });
}

/// Records of 16 or 32-bit values, each led by its size and number as the metafile of that width
/// has them.
fn metafile_records(records: &[(u32, Vec<i32>)], wide: bool) -> Vec<u8> {
    let mut out = Vec::new();
    for (kind, values) in records {
        if wide {
            out.extend(kind.to_le_bytes());
            out.extend((8 + 4 * values.len() as u32).to_le_bytes());
            values.iter().for_each(|v| out.extend(v.to_le_bytes()));
        } else {
            out.extend((3 + values.len() as u32).to_le_bytes());
            out.extend((*kind as u16).to_le_bytes());
            values.iter().for_each(|v| out.extend((*v as i16).to_le_bytes()));
        }
    }
    out
}

#[test]
fn damaged_metafiles() {
    // The header giving the box and units, the header, then pens, lines, shapes, arcs and a text.
    let mut wmf = vec![0xD7, 0xCD, 0xC6, 0x9A, 0, 0, 0, 0, 0, 0, 0xA0, 0x05, 0xD0, 0x02, 0xA0, 0x05, 0, 0, 0, 0, 0, 0];
    wmf.extend([1, 0, 9, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    wmf.extend(metafile_records(
        &[
            (0x020C, vec![100, 200]),
            (0x02FA, vec![0, 1, 0, 0xFF, 0]),
            (0x012D, vec![0]),
            (0x0214, vec![0, 0]),
            (0x0213, vec![50, 50]),
            (0x0538, vec![2, 3, 3, 0, 0, 10, 0, 10, 10, 20, 20, 30, 20, 30, 30]),
            (0x041B, vec![100, 200, 0, 0]),
            (0x061C, vec![9, 9, 100, 200, 0, 0]),
            (0x0817, vec![0, 0, 50, 200, 100, 200, 0, 0]),
            (0x001E, vec![]),
            (0x0127, vec![-1]),
            (0x0521, vec![2, 0x6968, 0, 0]),
            (0, vec![]),
        ],
        false,
    ));
    assert!(burin_files::import::metafile::read(&wmf, 25.4).unwrap().paths.len() >= 5, "whole, it reads");
    survives("16-bit metafile", &wmf, false, |b| {
        let _ = burin_files::import::metafile::read(b, 25.4);
    });
    let mut header = [0i32; 27];
    for (k, v) in
        [(0, 1), (1, 108), (4, 99), (5, 99), (8, 1000), (9, 1000), (10, 0x464D_4520), (18, 1000), (19, 1000), (20, 100), (21, 100)]
    {
        header[k] = v;
    }
    let world = [1.5f32, 0.2, 0.0, 1.0, 5.0, 0.0].map(|v| v.to_bits() as i32).to_vec();
    let emf = metafile_records(
        &[
            (1, header[2..].to_vec()),
            (17, vec![8]),
            (9, vec![10, 10]),
            (11, vec![100, 100]),
            (33, vec![]),
            (35, world),
            (38, vec![1, 0, 1, 0, 0x00FF]),
            (37, vec![1]),
            (86, vec![0, 0, 0, 0, 3, 0, 20, 20 << 16 | 20]),
            (91, vec![0, 0, 0, 0, 2, 6, 3, 3, 0, 20, 20 << 16 | 20, 40, 60, 60 << 16 | 60]),
            (59, vec![]),
            (27, vec![0, 0]),
            (88, vec![0, 0, 0, 0, 3, 0x0005_0005, 0x000A_0005, 0x000A_000A]),
            (61, vec![]),
            (60, vec![]),
            (63, vec![]),
            (34, vec![-1]),
            (44, vec![0, 0, 40, 30, 8, 8]),
            (47, vec![0, 0, 40, 40, 40, 20, 20, 0]),
            (55, vec![0, 0, 40, 40, 40, 20, 20, 0]),
            (84, vec![0; 12]),
            (14, vec![0, 0, 20]),
        ],
        true,
    );
    assert!(burin_files::import::metafile::read(&emf, 25.4).unwrap().paths.len() >= 5, "whole, it reads");
    survives("enhanced metafile", &emf, false, |b| {
        let _ = burin_files::import::metafile::read(b, 25.4);
    });
}

#[test]
fn damaged_embroidery_files() {
    // Stitches of three bytes: a jump, stitches every way, a change of thread, the end.
    let mut dst = b"LA:STAR".to_vec();
    dst.resize(512, b' ');
    dst.extend([
        0x05, 0x05, 0x83, 0x01, 0x00, 0x03, 0x80, 0x00, 0x03, 0x02, 0x08, 0x07, 0x40, 0x80, 0x23, 0x00, 0x00, 0xC3, 0x10, 0x04, 0x03,
    ]);
    dst.extend([0x01, 0x80, 0x03, 0x00, 0x00, 0xF3]);
    assert_eq!(burin_files::import::embroidery::read(&dst, 25.4).unwrap().paths.len(), 2, "whole, it reads");
    survives("stitch file", &dst, false, |b| {
        let _ = burin_files::import::embroidery::read(b, 25.4);
    });
    // The block of moves of one or two bytes, behind its header.
    let mut pes = b"#PES0001".to_vec();
    pes.extend(16u32.to_le_bytes());
    pes.resize(16 + 0x210, 0x20);
    pes.extend([0x90, 100, 0, 20, 0, 0, 20, 108, 0, 0xA0, 5, 0x8F, 0xFF, 0xFE, 0xB0, 1, 0, 98, 9, 9, 0xFF, 0x00]);
    assert_eq!(burin_files::import::embroidery::read(&pes, 25.4).unwrap().paths.len(), 2, "whole, it reads");
    survives("stitch block", &pes, false, |b| {
        let _ = burin_files::import::embroidery::read(b, 25.4);
    });
}

#[test]
fn damaged_circuit_board_files() {
    let drill =
        "M48\nMETRIC,TZ\nT1C0.800\nT2C3.0\n%\nG90\nG05\nT1\nX010000Y010000\nX020000Y010000\nR3X010000\nM25\nX1.0Y9.0\nM01\nM02X4.0\nG91\nX1.0\nG90\nT2\nX5.0Y5.0\nX1.0Y1.0G85X6.0Y1.0\nG00X1Y1\nM15\nG01X5Y5\nG02X9Y9A3\nM16\nM30\n";
    assert!(burin_files::import::pcbin::read("plate.drl", drill, 1.0).objects.len() >= 4, "whole, it reads");
    survives("drill file", drill.as_bytes(), true, |b| {
        burin_files::import::pcbin::read("plate.drl", &as_text(b), 1.0);
    });
    let gerber = "%FSLAX46Y46*%\n%MOMM*%\n%ADD10C,0.5*%\n%ADD11R,2.0X1.0X0.3*%\n%ADD12O,2X1*%\n%ADD13P,2X6X30*%\n%AMMINE*1,1,1.5,0,0*21,1,$1,1,0,0,45*4,1,3,0,0,1,0,1,1,0,0,0*%\n%ADD14MINE,2.0*%\n%LPD*%\nD10*\nX0Y0D02*\nG01X10000000Y0D01*\nG75*\nG03X20000000Y10000000I0J10000000D01*\nD11*\nX5000000Y5000000D03*\nD12*\nX7000000Y5000000D03*\nD13*\nX9000000Y5000000D03*\nD14*\nX1000000Y9000000D03*\n%SRX2Y2I30J30*%\nG36*\nX0Y0D02*\nG01X4000000D01*\nY4000000D01*\nX0Y0D01*\nG37*\n%SR*%\n%ABD15*%\nD10*\nX0Y0D03*\n%AB*%\n%LR30*%\nD15*\nX0Y0D03*\n%LPC*%\nD11*\nX2000000Y2000000D03*\nM02*\n";
    assert!(!burin_files::import::pcbin::read("plate.gbr", gerber, 1.0).objects.is_empty(), "whole, it reads");
    survives("Gerber file", gerber.as_bytes(), true, |b| {
        burin_files::import::pcbin::read("plate.gbr", &as_text(b), 1.0);
    });
}

#[test]
fn damaged_3d_models() {
    // An archive with one file that isn't packed, as the reader finds it: its head, then the list.
    let model = r#"<model><resources><object id="1"><mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="2" z="3"/></vertices><triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh></object></resources><build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 5 0 0"/></build></model>"#;
    let length = (model.len() as u32).to_le_bytes();
    let said = [&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0][..], &length, &length, &[7, 0, 0, 0]].concat();
    let mut file = [b"PK\x03\x04", &said[..], b"a.model", model.as_bytes()].concat();
    let start = (file.len() as u32).to_le_bytes();
    file.extend(
        [b"PK\x01\x02\x14\x00", &said[..], &[0; 14], b"a.model", b"PK\x05\x06\0\0\0\0\x01\0\x01\0\0\0\0\0", &start, &[0, 0]].concat(),
    );
    assert_eq!(burin_files::import::threemf::read(&file).map(|t| t.len()), Ok(1), "whole, it reads");
    survives("3MF model", &file, false, |b| {
        let _ = burin_files::import::threemf::read(b);
    });
}

#[test]
fn damaged_machine_files() {
    let gcode = "%\nO100\n(a comment)\nG21 G90 G17\nT1 M6\nS12000 M3\nG0 X10 Y5 Z5 ; there\nG1 Z-2 F300\nX20\nG2 X10 Y0 I10 J0\nG3 X0 Y10 R10 Z-1\nG18 G2 X5 Z-3 I2 K1\nG83 X5 Y5 Z-9 R2 Q1\nX9\nG80\nG91 G1 X5\n#1=5\nG1 X[#1+2]\nM30\n%";
    assert!(burin_cam::gcodein::read(gcode).moves.len() > 10, "whole, it reads");
    survives("machine file", gcode.as_bytes(), true, |b| {
        burin_cam::gcodein::read(&as_text(b));
    });
}

#[test]
fn damaged_job_files() {
    use burin_files::import::crv3d::tests::{material, sample_with_toolpath};
    let file = sample_with_toolpath(&material([0.0, -200.0, -13.0], [300.0, 0.0, 0.0], 3));
    assert!(burin_files::import::crv3d::read(&file).is_ok(), "whole, it reads");
    survives("job", &file, false, |b| {
        let _ = burin_files::import::crv3d::read(b);
    });
}

#[test]
fn damaged_pictures() {
    let picture = image::RgbaImage::from_fn(23, 17, |x, y| image::Rgba([x as u8 * 9, y as u8 * 11, (x * y) as u8, 255]));
    let picture = image::DynamicImage::ImageRgba8(picture);
    for (name, format) in [("PNG", image::ImageFormat::Png), ("JPEG", image::ImageFormat::Jpeg), ("BMP", image::ImageFormat::Bmp)] {
        let mut file = std::io::Cursor::new(Vec::new());
        let as_saved = if name == "JPEG" { image::DynamicImage::ImageRgb8(picture.to_rgb8()) } else { picture.clone() };
        as_saved.write_to(&mut file, format).unwrap();
        let file = file.into_inner();
        assert!(burin_cam::photo::Shades::decode(&file).is_ok(), "whole, it reads");
        survives(name, &file, false, |b| {
            let _ = burin_cam::photo::Shades::decode(b);
        });
    }
}

#[test]
fn damaged_sums_and_tables() {
    let context = burin_base::formula::Context::default();
    survives("sum", b"(1/2 + 3.5) * 2in - sqrt(9) / 4'6\" + -w", true, |b| {
        let _ = burin_base::formula::evaluate(&as_text(b), &context);
    });
    survives("table", "Name;Room\nAnna;\"12;3\"\nBob;7\n".as_bytes(), true, |b| {
        burin_base::formula::read_data(&as_text(b), true);
    });
}

/// Reads a tool library and adds what it holds to an empty list; None when it can't be read.
fn tools_in(file: &[u8]) -> Option<Vec<burin_cam::toolpath::Tool>> {
    let mut list = Vec::new();
    burin_files::import::tools::read(file, true).ok()?.add_to(&mut list);
    Some(list)
}

#[test]
fn damaged_tool_libraries() {
    let table = "N°;Nom;Type;Diamètre (mm);Angle;Dents;Passe;Pas;Avance;Plongée;Vitesse de broche;Unité\n\
                 1;\"Plate; 2 dents\";fraise droite;6,35;;2;3;40 %;1500;500;18000;mm\n\
                 2;V;fraise en V;12;90°;1;2;0,1;1200;400;16000;pouce\n\
                 3;Boule;boule;1/4;;2;1;10%;800;200;12000;\"in\"\n";
    assert_eq!(tools_in(table.as_bytes()).unwrap().len(), 3, "whole, it reads");
    survives("tool table", table.as_bytes(), true, |b| {
        tools_in(b);
    });
    let library = r#"{"tools": [{"type": "ball end mill", "unit": "millimeters", "description": "Round",
        "geometry": {"DC": 6, "NOF": 2, "LCF": 20, "TA": 0},
        "start-values": {"presets": [{"n": 18000, "v_f": 2000, "v_f_plunge": 600, "stepdown": 2, "stepover": 0.6}]}},
        {"type": "chamfer mill", "unit": "inches", "geometry": {"DC": 0.5, "TA": 45}}]}"#;
    assert_eq!(tools_in(library.as_bytes()).unwrap().len(), 2, "whole, it reads");
    survives("tool library", library.as_bytes(), true, |b| {
        tools_in(b);
    });
}
