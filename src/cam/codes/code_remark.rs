//! `CodeRemark`: what is worth knowing about a code before it is cut.

use super::{Code, CodeKind};
use crate::base::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeRemark {
    /// `{a}` or `##column##` is still to be filled in: cut now, the code would say just that.
    Unfilled,
    /// The tool is too wide for some of the code.
    TooFine,
    /// Turned over as in a mirror, which readers can't make out.
    Mirrored,
    /// Nothing at hand could read this kind of code back.
    Unverified,
}

impl CodeRemark {
    pub fn text(self) -> &'static str {
        match self {
            CodeRemark::Unfilled => {
                tr("A code still holds {a} or ##name##, which the reader would read as it is: fill it in with copies or plates first.")
            }
            CodeRemark::TooFine => tr("The tool is too wide for the smallest parts of the code: it wouldn't be read."),
            CodeRemark::Mirrored => tr("The code is mirrored: many readers can't make it out."),
            CodeRemark::Unverified => tr("To be checked with your reader before engraving a series."),
        }
    }
}

impl Code {
    /// What is worth knowing about it whatever tool cuts it.
    pub fn remarks(&self, mirrored: bool) -> Vec<CodeRemark> {
        let all = [
            (self.has_marks(), CodeRemark::Unfilled),
            (mirrored && !self.kind.reads_mirrored(), CodeRemark::Mirrored),
            (!self.kind.is_read_back(), CodeRemark::Unverified),
        ];
        all.into_iter().filter(|(is, _)| *is).map(|(_, remark)| remark).collect()
    }
}

impl CodeKind {
    /// Whether a reader reads it mirrored: bars read as well from one end as from the other.
    fn reads_mirrored(self) -> bool {
        use CodeKind::*;
        let one_way = [Pharmacode, Pharmacode2, DataBarStacked, DataBarStackedOmni, DataBarExpandedStacked];
        self.is_bars() && !one_way.contains(&self) && !self.is_of_tall_and_short_bars()
    }

    /// Post codes say what they say by the heights of their bars.
    fn is_of_tall_and_short_bars(self) -> bool {
        use CodeKind::*;
        matches!(self, Postnet | Planet | IntelligentMail | RoyalMail | Kix | Mailmark | AustraliaPost | JapanPost)
    }

    /// Whether a reader was seen to read it back. The others were only compared with those another
    /// program draws.
    fn is_read_back(self) -> bool {
        use CodeKind::*;
        let compared =
            [MicroPdf417, HanXin, DotCode, Gs1DotCode, Code11, Msi, Plessey, Industrial25, Iata25, Matrix25, Telepen, Pharmacode];
        !compared.contains(&self) && !matches!(self, Pharmacode2 | Ean2 | Ean5) && !self.is_of_tall_and_short_bars()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_says_what_is_to_be_known() {
        let says = |kind, text: &str, mirrored| Code::new(kind, text, 30.0).remarks(mirrored);
        assert_eq!(says(CodeKind::Qr, "A-1", false), []);
        assert_eq!(says(CodeKind::Qr, "A-{a}", true), [CodeRemark::Unfilled, CodeRemark::Mirrored]);
        assert_eq!(says(CodeKind::Ean13, "4006381333931", true), [], "bars read both ways");
        assert_eq!(says(CodeKind::Msi, "123", false), [CodeRemark::Unverified]);
        assert_eq!(says(CodeKind::Kix, "2500GG30", true), [CodeRemark::Mirrored, CodeRemark::Unverified]);
        assert_eq!(CodeKind::ALL.iter().filter(|kind| !kind.is_read_back()).count(), 23);
    }
}
