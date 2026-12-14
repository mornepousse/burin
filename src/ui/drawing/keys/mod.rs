//! Butterfly keys: bow-tie keys across the joint of two boards, their pockets cut into the boards and
//! the keys themselves drawn beside the sheet, to cut from another board.

use crate::i18n::tr;
use crate::keys::KeyProblem;
use crate::ui::app::*;
use crate::ui::drawing::box_maker::pocket_now;

mod key_form;
mod window;

pub(crate) use key_form::KeyForm;

/// How far apart the keys drawn beside the sheet are, in key widths.
const KEY_GAP: f64 = 0.5;

impl ShapeWindows {
    /// Opens the window for keys across the line chosen, or says to choose one.
    pub(in crate::ui) fn open_keys(&mut self, work: &mut Work) {
        let joint = work.chosen_vectors().next().and_then(|v| v.paths.first()).and_then(|p| Some([*p.pts.first()?, *p.pts.last()?]));
        match joint.filter(|[a, b]| (a[0] - b[0]).hypot(a[1] - b[1]) > 0.0) {
            Some(joint) => self.keys = Some(KeyForm::new(&work.doc, joint)),
            None => work.notices.status = tr("Select the line where the two boards meet first.").into(),
        }
    }
}

/// Puts the pockets across the joint and the keys beside the sheet, and pockets them now; the pockets
/// are chosen after.
pub(in crate::ui) fn make_keys(work: &mut Work, f: &KeyForm) -> Result<(), String> {
    f.key.check().map_err(said)?;
    if !(f.depth.is_finite() && f.depth > 0.0) || f.count == 0 {
        return Err(said(KeyProblem::NotASize));
    }
    let [a, b] = f.joint;
    let long = (b[0] - a[0]).hypot(b[1] - a[1]);
    let way = [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
    // Across the joint.
    let across = [-way[1], way[0]];
    work.checkpoint();
    let layer = work.doc.layer_called(&[tr("Butterfly keys")]);
    let before = work.doc.active_layer;
    work.doc.active_layer = layer;
    let mut pockets = Vec::with_capacity(f.count);
    let (right, width) = (work.doc.job.width(), f.key.width);
    for i in 0..f.count {
        let share = (i as f64 + 0.5) / f.count as f64;
        let at = [a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share];
        pockets.push(work.doc.add_vector(vec![crate::geom::Path::closed(f.key.pocket(at, across))], crate::project::Prim::Free));
        // The key, standing up beside the sheet's right edge.
        let beside = [right + width * (1.0 + KEY_GAP) + i as f64 * width * (1.0 + KEY_GAP), f.key.length / 2.0 + width * KEY_GAP];
        work.doc.add_vector(vec![crate::geom::Path::closed(f.key.key(beside, [0.0, 1.0]))], crate::project::Prim::Free);
    }
    work.doc.active_layer = before;
    let mut status = tn!(f.count, "{} key made", "{} keys made", f.count);
    status = format!(
        "{status}: {}",
        tr("their pockets cross the joint, and the keys are beside the sheet: move them onto the board you cut them from.")
    );
    if let Err(why) = pocket_now(work, tr("Butterfly key pockets"), f.key.cutter, f.depth, &pockets) {
        status = format!("{status} {}", tf!("The pockets could not be worked out: {}", why));
    }
    work.selection.shapes = pockets;
    work.notices.status = status;
    Ok(())
}

/// Why the keys can't be made, in words.
fn said(problem: KeyProblem) -> String {
    match problem {
        KeyProblem::NotASize => tr("Every size must be more than zero.").into(),
        KeyProblem::NoWaist => tr("The waist must be narrower than the ends, or the key won't hold.").into(),
        KeyProblem::TooNarrowForTheCutter => {
            tr("The waist or the length is too small for the cutter: make the key bigger or take a smaller cutter.").into()
        }
    }
}
