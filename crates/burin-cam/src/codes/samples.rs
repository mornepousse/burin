//! A text each kind of code takes, to show what the code looks like.

use super::CodeKind;

impl CodeKind {
    /// A text that makes a code of this kind.
    pub fn sample(self) -> &'static str {
        use CodeKind::*;
        match self {
            Gs1Qr | Gs1DataMatrix | Gs1DotCode | Gs1_128 | DataBarExpanded | DataBarExpandedStacked => "(01)09501101530003",
            Ean13 => "4006381333931",
            Ean8 => "73513537",
            UpcA => "036000291452",
            UpcE => "0123456",
            Ean2 => "12",
            Ean5 => "54321",
            Isbn => "978-0-306-40615-7",
            Issn => "2049-3630",
            Ismn => "979-0-060-11561-5",
            Sscc => "106141411234567897",
            Itf14 => "15400141288763",
            DataBar | DataBarStacked | DataBarStackedOmni | DataBarLimited => "0950110153000",
            Vin => "1M8GDM9AXKP042788",
            Codabar => "A12345B",
            Code11 => "123-45",
            Msi | Itf | Industrial25 | Iata25 | Matrix25 => "123456",
            Plessey | Pharmacode => "1234",
            Pharmacode2 => "117480",
            AztecRune => "25",
            Code32 => "02608901",
            Pzn => "2758089",
            Hibc39 | Hibc128 | HibcDataMatrix | HibcQr => "A123BJC5D6E71",
            Postnet => "12345",
            Planet => "12345678901",
            IntelligentMail => "01234567094987654321-01234",
            RoyalMail => "SN34RD1A",
            Kix => "2500GG30250",
            Mailmark => "41038422416563762EF61AH8T",
            AustraliaPost => "96184209",
            JapanPost => "263-0023",
            Leitcode => "2134807501640",
            Identcode => "56310243031",
            ParcelNumber => "EE876543216CH",
            Qr | RectQr | DataMatrix | DataMatrixRect | Aztec | Pdf417 | MicroPdf417 | MaxiCode | HanXin | DotCode | MicroQr | Code128
            | Code39 | Code39Full | Logmars | Code93 | Telepen => "A-0007",
        }
    }
}
