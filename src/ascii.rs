pub const UPPER: [u8; 256] = table(b'a', b'z', b'A');
pub const LOWER: [u8; 256] = table(b'A', b'Z', b'a');

const fn table(
    first: u8,
    last: u8,
    to: u8,
) -> [u8; 256] {
    let mut out = [0u8; 256];
    let mut b: u8 = 0;
    loop {
        out[b as usize] = if b >= first && b <= last {
            b - first + to
        } else {
            b
        };
        if b == u8::MAX {
            return out;
        }
        b += 1;
    }
}

#[inline]
pub const fn to_upper(c: u8) -> u8 {
    UPPER[c as usize]
}

#[inline]
pub const fn to_lower(c: u8) -> u8 {
    LOWER[c as usize]
}

pub fn eq_ignore_case(
    a: &[u8],
    b: &[u8],
) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(&a, &b)| to_lower(a) == to_lower(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_std_for_every_byte_and_pair() {
        for a in 0..=255u8 {
            assert_eq!(to_upper(a), a.to_ascii_uppercase(), "byte {a}");
            assert_eq!(to_lower(a), a.to_ascii_lowercase(), "byte {a}");
            for b in 0..=255u8 {
                assert_eq!(eq_ignore_case(&[a], &[b]), a.eq_ignore_ascii_case(&b));
            }
        }
        assert!(!eq_ignore_case(b"tru", b"true"));
    }
}
