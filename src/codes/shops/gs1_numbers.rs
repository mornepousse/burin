//! The numbers of the GS1 standard that say what a piece of data is (its application identifiers),
//! from the GS1 General Specifications.

/// What a piece of data is made of: so many digits, then more.
#[derive(Clone, Copy)]
pub(super) struct KindOfData {
    pub(super) digits: usize,
    /// The last of these digits checks the others.
    pub(super) checked: bool,
    /// These digits are a year, a month and a day.
    pub(super) is_date: bool,
    pub(super) more: More,
}

/// What follows the digits: from so many to so many.
#[derive(Clone, Copy)]
pub(super) enum More {
    None,
    Digits(usize, usize),
    /// One of these numbers of digits.
    DigitsOf(&'static [usize]),
    Letters(usize, usize),
}

/// What the data after this number is made of; `None` when the standard has no such number.
pub(super) fn kind_of_data(number: &str) -> Option<KindOfData> {
    let in_range = |(first, last, _): &&(&str, &str, KindOfData)| first.len() == number.len() && (*first..=*last).contains(&number);
    NUMBERS.iter().find(in_range).map(|(_, _, kind)| *kind)
}

const fn digits(digits: usize) -> KindOfData {
    KindOfData { digits, checked: false, is_date: false, more: More::None }
}

const fn checked(digits: usize) -> KindOfData {
    KindOfData { digits, checked: true, is_date: false, more: More::None }
}

const fn up_to(most: usize) -> KindOfData {
    KindOfData { digits: 0, checked: false, is_date: false, more: More::Digits(1, most) }
}

const fn text(most: usize) -> KindOfData {
    KindOfData { digits: 0, checked: false, is_date: false, more: More::Letters(1, most) }
}

const fn letters(least: usize, most: usize) -> KindOfData {
    KindOfData { digits: 0, checked: false, is_date: false, more: More::Letters(least, most) }
}

const DATE: KindOfData = KindOfData { digits: 6, checked: false, is_date: true, more: More::None };

impl KindOfData {
    const fn then(self, more: More) -> KindOfData {
        KindOfData { more, ..self }
    }
}

/// From which number to which, and what their data is. In numbers of four digits that are sizes
/// or prices, the last digit says where the decimal point is.
const NUMBERS: &[(&str, &str, KindOfData)] = &[
    ("00", "00", checked(18)),
    ("01", "03", checked(14)),
    ("10", "10", text(20)),
    ("11", "13", DATE),
    ("15", "17", DATE),
    ("20", "20", digits(2)),
    ("21", "22", text(20)),
    ("30", "30", up_to(8)),
    ("37", "37", up_to(8)),
    ("90", "90", text(30)),
    ("91", "99", text(90)),
    ("235", "235", text(28)),
    ("240", "241", text(30)),
    ("242", "242", up_to(6)),
    ("243", "243", text(20)),
    ("250", "251", text(30)),
    ("253", "253", checked(13).then(More::Letters(0, 17))),
    ("254", "254", text(20)),
    ("255", "255", checked(13).then(More::Digits(0, 12))),
    ("400", "401", text(30)),
    ("402", "402", checked(17)),
    ("403", "403", text(30)),
    ("410", "417", checked(13)),
    ("420", "420", text(20)),
    ("421", "421", digits(3).then(More::Letters(1, 9))),
    ("422", "422", digits(3)),
    ("423", "423", digits(3).then(More::DigitsOf(&[0, 3, 6, 9, 12]))),
    ("424", "424", digits(3)),
    ("425", "425", digits(3).then(More::DigitsOf(&[0, 3, 6, 9, 12]))),
    ("426", "426", digits(3)),
    ("427", "427", text(3)),
    ("710", "717", text(20)),
    ("3100", "3105", digits(6)),
    ("3110", "3115", digits(6)),
    ("3120", "3125", digits(6)),
    ("3130", "3135", digits(6)),
    ("3140", "3145", digits(6)),
    ("3150", "3155", digits(6)),
    ("3160", "3165", digits(6)),
    ("3200", "3205", digits(6)),
    ("3210", "3215", digits(6)),
    ("3220", "3225", digits(6)),
    ("3230", "3235", digits(6)),
    ("3240", "3245", digits(6)),
    ("3250", "3255", digits(6)),
    ("3260", "3265", digits(6)),
    ("3270", "3275", digits(6)),
    ("3280", "3285", digits(6)),
    ("3290", "3295", digits(6)),
    ("3300", "3305", digits(6)),
    ("3310", "3315", digits(6)),
    ("3320", "3325", digits(6)),
    ("3330", "3335", digits(6)),
    ("3340", "3345", digits(6)),
    ("3350", "3355", digits(6)),
    ("3360", "3365", digits(6)),
    ("3370", "3375", digits(6)),
    ("3400", "3405", digits(6)),
    ("3410", "3415", digits(6)),
    ("3420", "3425", digits(6)),
    ("3430", "3435", digits(6)),
    ("3440", "3445", digits(6)),
    ("3450", "3455", digits(6)),
    ("3460", "3465", digits(6)),
    ("3470", "3475", digits(6)),
    ("3480", "3485", digits(6)),
    ("3490", "3495", digits(6)),
    ("3500", "3505", digits(6)),
    ("3510", "3515", digits(6)),
    ("3520", "3525", digits(6)),
    ("3530", "3535", digits(6)),
    ("3540", "3545", digits(6)),
    ("3550", "3555", digits(6)),
    ("3560", "3565", digits(6)),
    ("3570", "3575", digits(6)),
    ("3600", "3605", digits(6)),
    ("3610", "3615", digits(6)),
    ("3620", "3625", digits(6)),
    ("3630", "3635", digits(6)),
    ("3640", "3645", digits(6)),
    ("3650", "3655", digits(6)),
    ("3660", "3665", digits(6)),
    ("3670", "3675", digits(6)),
    ("3680", "3685", digits(6)),
    ("3690", "3695", digits(6)),
    ("3900", "3909", up_to(15)),
    ("3910", "3919", digits(3).then(More::Digits(1, 15))),
    ("3920", "3929", up_to(15)),
    ("3930", "3939", digits(3).then(More::Digits(1, 15))),
    ("3940", "3943", digits(4)),
    ("3950", "3955", digits(6)),
    ("4300", "4301", text(35)),
    ("4302", "4306", text(70)),
    ("4307", "4307", letters(2, 2)),
    ("4308", "4308", text(30)),
    ("4309", "4309", digits(20)),
    ("4310", "4311", text(35)),
    ("4312", "4316", text(70)),
    ("4317", "4317", letters(2, 2)),
    ("4318", "4318", text(20)),
    ("4319", "4319", text(30)),
    ("4320", "4320", text(35)),
    ("4321", "4323", digits(1)),
    ("4324", "4325", digits(10)),
    ("4326", "4326", digits(6)),
    ("4330", "4333", digits(6).then(More::Letters(0, 1))),
    ("7001", "7001", digits(13)),
    ("7002", "7002", text(30)),
    ("7003", "7003", digits(10)),
    ("7004", "7004", up_to(4)),
    ("7005", "7005", text(12)),
    ("7006", "7006", digits(6)),
    ("7007", "7007", digits(6).then(More::DigitsOf(&[0, 6]))),
    ("7008", "7008", text(3)),
    ("7009", "7009", text(10)),
    ("7010", "7010", text(2)),
    ("7011", "7011", digits(6).then(More::DigitsOf(&[0, 4]))),
    ("7020", "7022", text(20)),
    ("7023", "7023", letters(2, 30)),
    ("7030", "7039", digits(3).then(More::Letters(1, 27))),
    ("7040", "7040", letters(4, 4)),
    ("7041", "7041", text(4)),
    ("7230", "7239", letters(3, 30)),
    ("7240", "7240", text(20)),
    ("7241", "7241", digits(2)),
    ("7242", "7242", text(25)),
    ("7250", "7250", digits(8)),
    ("7251", "7251", digits(12)),
    ("7252", "7252", digits(1)),
    ("7253", "7254", text(40)),
    ("7255", "7255", text(10)),
    ("7256", "7256", text(90)),
    ("7257", "7257", text(70)),
    ("7258", "7258", letters(3, 3)),
    ("7259", "7259", text(40)),
    ("8001", "8001", digits(14)),
    ("8002", "8002", text(20)),
    ("8003", "8003", checked(14).then(More::Letters(0, 16))),
    ("8004", "8004", letters(2, 30)),
    ("8005", "8005", digits(6)),
    ("8006", "8006", checked(14).then(More::Digits(4, 4))),
    ("8007", "8007", letters(5, 34)),
    ("8008", "8008", digits(8).then(More::DigitsOf(&[0, 2, 4]))),
    ("8009", "8009", text(50)),
    ("8010", "8010", letters(2, 30)),
    ("8011", "8011", up_to(12)),
    ("8012", "8012", text(20)),
    ("8013", "8014", letters(2, 25)),
    ("8017", "8018", checked(18)),
    ("8019", "8019", up_to(10)),
    ("8020", "8020", text(25)),
    ("8026", "8026", checked(14).then(More::Digits(4, 4))),
    ("8030", "8030", text(90)),
    ("8040", "8041", digits(15)),
    ("8042", "8042", digits(32)),
    ("8043", "8043", digits(18).then(More::Digits(0, 2))),
    ("8110", "8110", letters(21, 70)),
    ("8111", "8111", digits(4)),
    ("8112", "8112", letters(21, 36)),
    ("8200", "8200", text(70)),
];
