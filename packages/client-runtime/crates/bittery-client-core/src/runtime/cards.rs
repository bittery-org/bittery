//! Who issued a card. Its first digits say so.

/// The name of the brand as people know it.
pub(super) fn brand(digits: &str) -> Option<&'static str> {
    let start = |length: usize| digits.get(..length)?.parse::<u16>().ok();
    let (one, two, three) = (start(1)?, start(2), start(3));
    Some(match (one, two, three, start(4)) {
        (4, ..) => "Visa",
        (_, Some(51..=55 | 22..=27), ..) => "Mastercard",
        (_, Some(34 | 37), ..) => "American Express",
        (_, Some(65), ..) | (_, _, Some(644..=649 | 622), _) | (.., Some(6011)) => "Discover",
        (_, Some(36 | 38), ..) | (_, _, Some(300..=305), _) => "Diners Club",
        (_, Some(35), ..) => "JCB",
        (_, Some(62), ..) => "UnionPay",
        _ => return None,
    })
}
