use crate::ascii;

const END_OF_ZERO_RUN: u8 = 1;
const PLAIN_NUMBER: u8 = b'1';

pub fn push_key(
    name: &[u8],
    out: &mut Vec<u8>,
) {
    let mut rest = name;
    while let Some((&byte, tail)) = rest.split_first() {
        if !byte.is_ascii_digit() {
            if !byte.is_ascii_whitespace() {
                out.push(ascii::to_upper(byte));
            }
            rest = tail;
            continue;
        }
        let end = rest.iter().position(|b| !b.is_ascii_digit());
        let (digits, tail) = rest.split_at(end.unwrap_or(rest.len()));
        rest = tail;
        if byte == b'0' {
            out.extend_from_slice(digits);
            out.push(END_OF_ZERO_RUN);
        } else {
            let len = u8::try_from(digits.len()).expect("a file name is at most 255 bytes");
            out.extend_from_slice(&[PLAIN_NUMBER, len]);
            out.extend_from_slice(digits);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::*;

    fn by_key(
        a: &[u8],
        b: &[u8],
    ) -> Ordering {
        let (mut key_a, mut key_b) = (Vec::new(), Vec::new());
        push_key(a, &mut key_a);
        push_key(b, &mut key_b);
        key_a.cmp(&key_b)
    }

    fn compare_ignore_case(
        a: &[u8],
        b: &[u8],
    ) -> Ordering {
        let (mut a, mut b) = (a, b);
        loop {
            a = a.trim_ascii_start();
            b = b.trim_ascii_start();
            let (Some((&ca, rest_a)), Some((&cb, rest_b))) = (a.split_first(), b.split_first())
            else {
                return a.len().cmp(&b.len());
            };
            let order = if ca.is_ascii_digit() && cb.is_ascii_digit() {
                let (num_a, tail_a) = split_digits(a);
                let (num_b, tail_b) = split_digits(b);
                (a, b) = (tail_a, tail_b);
                compare_numbers(num_a, num_b)
            } else {
                (a, b) = (rest_a, rest_b);
                ca.to_ascii_uppercase().cmp(&cb.to_ascii_uppercase())
            };
            if order.is_ne() {
                return order;
            }
        }
    }

    fn split_digits(text: &[u8]) -> (&[u8], &[u8]) {
        let end = text.iter().position(|b| !b.is_ascii_digit());
        text.split_at(end.unwrap_or(text.len()))
    }

    fn compare_numbers(
        a: &[u8],
        b: &[u8],
    ) -> Ordering {
        if a.starts_with(b"0") || b.starts_with(b"0") {
            return a.cmp(b);
        }
        a.len().cmp(&b.len()).then_with(|| a.cmp(b))
    }

    fn check(want: &[&str]) {
        for (i, a) in want.iter().enumerate() {
            for (j, b) in want.iter().enumerate() {
                let got = by_key(a.as_bytes(), b.as_bytes());
                assert!(
                    got == i.cmp(&j) || got.is_eq(),
                    "{a:?} and {b:?} gave {got:?}"
                );
            }
        }
    }

    #[test]
    fn numbers_and_leading_zeros() {
        check(&["item1", "item10", "item100"]);
        check(&["item000", "item001", "item010", "item100", "item999"]);
        check(&["a99999999999999999998", "a99999999999999999999"]);
        assert!(by_key(b"a2", b"A10").is_lt());
        assert!(by_key(b"readme", b"README").is_eq());
        assert!(by_key(b"a", b"ab").is_lt());
    }

    #[test]
    fn dates_and_fractions() {
        check(&[
            "1999-3-3",
            "1999-12-25",
            "2000-1-2",
            "2000-1-10",
            "2000-3-23",
        ]);
        check(&["1.002.01", "1.002.08", "1.009.02", "1.009.10", "1.010.12"]);
    }

    #[test]
    fn words_from_the_original_natsort() {
        check(&[
            "1-02",
            "1-2",
            "1-20",
            "10-20",
            "fred",
            "jane",
            "pic01",
            "pic02",
            "pic02a",
            "pic02000",
            "pic05",
            "pic2",
            "pic3",
            "pic4",
            "pic 4 else",
            "pic 5",
            "pic 5 ",
            "pic 5 something",
            "pic 6",
            "pic   7",
            "pic100",
            "pic100a",
            "pic120",
            "pic121",
            "tom",
            "x2-g8",
            "x2-y08",
            "x2-y7",
            "x8-y8",
        ]);
    }

    #[test]
    fn keys_sort_like_a_direct_compare() {
        let parts = [
            "a", "B", "0", "00", "1", "9", "10", "01", " ", "-", ".", "/", ":", "_", "\x01", "ж",
            "",
        ];
        let mut names = Vec::new();
        for a in parts {
            for b in parts {
                for c in parts {
                    names.push(format!("{a}{b}{c}"));
                }
            }
        }
        for a in names.iter().step_by(101) {
            for b in &names {
                let (a, b) = (a.as_bytes(), b.as_bytes());
                assert_eq!(by_key(a, b), compare_ignore_case(a, b), "{a:?} {b:?}");
            }
        }
    }
}
