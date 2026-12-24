//! Choices that are all equally likely.
use bittery_crypto_core::generate_encryption_key;
use zeroize::Zeroizing;

/// The numbers that a pair of random bytes can be.
const PAIRS: u32 = 1 << 16;

/// Random bytes of the system, used up from the end.
#[derive(Default)]
pub(crate) struct Random(Zeroizing<Vec<u8>>);

impl Random {
    fn byte(&mut self) -> u8 {
        if self.0.is_empty() {
            let fresh = Zeroizing::new(generate_encryption_key());
            self.0.extend_from_slice(fresh.as_slice());
        }
        self.0.pop().expect("it was just filled")
    }

    /// A number below `limit`, which is no larger than 65,536 and not zero.
    pub(crate) fn below(&mut self, limit: usize) -> usize {
        loop {
            let pair = u16::from_be_bytes([self.byte(), self.byte()]);
            if let Some(number) = fold(pair, limit) {
                return number;
            }
        }
    }

    pub(crate) fn one_of<'a, T>(&mut self, choices: &'a [T]) -> &'a T {
        &choices[self.below(choices.len())]
    }
}

/// The numbers at the end that do not fill `limit` once more are thrown away, not folded into it.
fn fold(pair: u16, limit: usize) -> Option<usize> {
    let limit = u32::try_from(limit)
        .ok()
        .filter(|limit| (1..=PAIRS).contains(limit));
    let limit = limit.expect("there is something to choose from");
    let pair = u32::from(pair);
    (pair < PAIRS - PAIRS % limit).then_some((pair % limit) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pair of bytes once, so this is a proof and no sample.
    #[test]
    fn every_number_comes_up_equally_often() {
        for limit in [1, 2, 10, 24, 56, 68, 100, 7_776] {
            let mut times = vec![0_u32; limit];
            for number in (0..=u16::MAX).filter_map(|pair| fold(pair, limit)) {
                times[number] += 1;
            }
            assert!(times.iter().all(|it| *it == times[0] && *it > 0), "{limit}");
        }
    }
}
