use std::fmt;

const FAST_DIGITS_MAX: usize = 19;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    EmptyString,
    InvalidCharacter,
    Overflow,
}

impl fmt::Display for ParseError {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.write_str(match self {
            Self::EmptyString => "empty string",
            Self::InvalidCharacter => "invalid character",
            Self::Overflow => "number overflows",
        })
    }
}

impl std::error::Error for ParseError {}

pub fn parse<T: TryFrom<u64>>(buf: &[u8]) -> Result<T, ParseError> {
    let value = parse_uint(buf)?;
    T::try_from(value).map_err(|_| ParseError::Overflow)
}

pub fn parse_uint(buf: &[u8]) -> Result<u64, ParseError> {
    if buf.is_empty() {
        return Err(ParseError::EmptyString);
    }
    if buf.len() <= FAST_DIGITS_MAX {
        return parse_uint_fast(buf);
    }
    parse_uint_slow(buf)
}

fn parse_8_digits_swar(chunk: &[u8; 8]) -> Option<u64> {
    let loaded = u64::from_le_bytes(*chunk);
    if loaded & 0xF0F0_F0F0_F0F0_F0F0 != 0x3030_3030_3030_3030 {
        return None;
    }
    let low = loaded & 0x0F0F_0F0F_0F0F_0F0F;
    if low.wrapping_add(0x0606_0606_0606_0606) & 0xF0F0_F0F0_F0F0_F0F0 != 0 {
        return None;
    }
    let mut lo = low & 0x00FF_00FF_00FF_00FF;
    let mut hi = (low >> 8) & 0x00FF_00FF_00FF_00FF;
    let mut value = lo.wrapping_mul(10).wrapping_add(hi);
    lo = value & 0x0000_FFFF_0000_FFFF;
    hi = (value >> 16) & 0x0000_FFFF_0000_FFFF;
    value = lo.wrapping_mul(100).wrapping_add(hi);
    lo = value & 0x0000_0000_FFFF_FFFF;
    hi = value >> 32;
    Some(lo.wrapping_mul(10_000).wrapping_add(hi))
}

fn parse_uint_fast(buf: &[u8]) -> Result<u64, ParseError> {
    assert!(
        buf.len() <= FAST_DIGITS_MAX,
        "fast path got {} digits",
        buf.len()
    );
    let mut value: u64 = 0;
    let mut rest = buf;
    while let Some((chunk, tail)) = rest.split_first_chunk::<8>() {
        let chunk_value = parse_8_digits_swar(chunk).ok_or(ParseError::InvalidCharacter)?;
        value = value.wrapping_mul(100_000_000).wrapping_add(chunk_value);
        rest = tail;
    }
    for &byte in rest {
        if !byte.is_ascii_digit() {
            return Err(ParseError::InvalidCharacter);
        }
        value = value.wrapping_mul(10).wrapping_add(u64::from(byte - b'0'));
    }
    Ok(value)
}

fn parse_uint_slow(buf: &[u8]) -> Result<u64, ParseError> {
    let mut value: u64 = 0;
    for &byte in buf {
        if !byte.is_ascii_digit() {
            return Err(ParseError::InvalidCharacter);
        }
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add(u64::from(byte - b'0')))
            .ok_or(ParseError::Overflow)?;
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_std_on_every_length() {
        let digits = "18446744073709551615";
        for len in 1..=digits.len() {
            let text = &digits[..len];
            assert_eq!(parse_uint(text.as_bytes()), Ok(text.parse().unwrap()));
        }
        assert_eq!(
            parse_uint(b"18446744073709551616"),
            Err(ParseError::Overflow)
        );
        assert_eq!(parse_uint(b"000000000000000000000042"), Ok(42));
    }

    #[test]
    fn a_bad_byte_at_any_place_is_an_error() {
        for len in 1..=21 {
            for at in 0..len {
                for bad in [b'/', b':', b'-', b'+', b' ', 0xFF] {
                    let mut text = vec![b'1'; len];
                    text[at] = bad;
                    assert_eq!(parse_uint(&text), Err(ParseError::InvalidCharacter));
                }
            }
        }
        assert_eq!(parse_uint(b""), Err(ParseError::EmptyString));
    }

    #[test]
    fn a_narrow_type_reports_overflow() {
        assert_eq!(parse::<u32>(b"4294967295"), Ok(u32::MAX));
        assert_eq!(parse::<u32>(b"4294967296"), Err(ParseError::Overflow));
    }
}
