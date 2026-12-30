const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;
const EMPTY: u8 = 0xFF;
const MAX_BITS: u32 = 12;
const TRIES: usize = 4096;
const FIRST_MULT: u64 = 0x2545_F491_4F6C_DD1D;

#[derive(Debug)]
pub struct PerfectMap<V: 'static, const N: usize, const SIZE: usize> {
    table: [u8; SIZE],
    entries: [(&'static str, V); N],
    mult: u64,
    shift: u32,
}

impl<V: Copy, const N: usize, const SIZE: usize> PerfectMap<V, N, SIZE> {
    pub const fn new(entries: [(&'static str, V); N]) -> Self {
        let bits = SIZE.trailing_zeros();
        assert!(SIZE == 1 << bits, "table size must be a power of two");
        let shift = 64 - bits;
        let mut mult = FIRST_MULT;
        let mut try_no = 0;
        while try_no < TRIES {
            mult = next_mult(mult);
            if let Some(table) = place::<V, N, SIZE>(&entries, mult | 1, shift) {
                return Self {
                    table,
                    entries,
                    mult: mult | 1,
                    shift,
                };
            }
            try_no += 1;
        }
        panic!("no collision free multiplier for this table size");
    }

    #[inline]
    pub fn get(
        &self,
        key: &[u8],
    ) -> Option<V> {
        let slot = mix(key, self.mult, self.shift);
        assert!(slot < SIZE, "slot {slot} out of a {SIZE} table");
        let (name, value) = self.entries.get(usize::from(self.table[slot]))?;
        (name.as_bytes() == key).then_some(*value)
    }
}

macro_rules! perfect_map {
    ($vis:vis static $name:ident: $v:ty = [$(($k:literal, $val:expr)),+ $(,)?];) => {
        $vis static $name: $crate::perfect_map::PerfectMap<
            $v,
            { [$($k),+].len() },
            { $crate::perfect_map::table_size(&[$($k),+]) },
        > = $crate::perfect_map::PerfectMap::new([$(($k, $val)),+]);
    };
}
pub(crate) use perfect_map;

pub const fn table_size<const N: usize>(names: &[&str; N]) -> usize {
    assert!(N > 0, "perfect map needs at least one key");
    assert!(N < EMPTY as usize, "perfect map holds fewer than 255 keys");
    let mut bits = usize::BITS - N.leading_zeros() + 1;
    while bits <= MAX_BITS {
        if fits(names, bits) {
            return 1 << bits;
        }
        bits += 1;
    }
    panic!("duplicate key or no collision free multiplier up to 4096 slots");
}

const fn fits<const N: usize>(
    names: &[&str; N],
    bits: u32,
) -> bool {
    let mut mult = FIRST_MULT;
    let mut try_no = 0;
    while try_no < TRIES {
        mult = next_mult(mult);
        let mut used = [false; 1 << MAX_BITS];
        let mut i = 0;
        while i < N {
            let slot = mix(names[i].as_bytes(), mult | 1, 64 - bits);
            if used[slot] {
                break;
            }
            used[slot] = true;
            i += 1;
        }
        if i == N {
            return true;
        }
        try_no += 1;
    }
    false
}

const fn place<V: Copy, const N: usize, const SIZE: usize>(
    entries: &[(&'static str, V); N],
    mult: u64,
    shift: u32,
) -> Option<[u8; SIZE]> {
    let mut table = [EMPTY; SIZE];
    let mut i = 0;
    while i < N {
        let slot = mix(entries[i].0.as_bytes(), mult, shift);
        if table[slot] != EMPTY {
            return None;
        }
        table[slot] = index_byte(i);
        i += 1;
    }
    Some(table)
}

const fn next_mult(mult: u64) -> u64 {
    mult.wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the shift leaves at most 12 bits"
)]
#[inline]
const fn mix(
    key: &[u8],
    mult: u64,
    shift: u32,
) -> usize {
    let len = key.len();
    let (lo, hi) = if let (Some(a), Some(b)) = (key.first_chunk(), key.last_chunk()) {
        (u64::from_le_bytes(*a), u64::from_le_bytes(*b))
    } else if let (Some(a), Some(b)) = (key.first_chunk(), key.last_chunk()) {
        let (a, b) = (u32::from_le_bytes(*a), u32::from_le_bytes(*b));
        (a as u64 | ((b as u64) << 32), 0)
    } else if len > 0 {
        let (a, b, c) = (key[0], key[len / 2], key[len - 1]);
        (a as u64 | ((b as u64) << 8) | ((c as u64) << 16), 0)
    } else {
        (0, 0)
    };
    let x = lo ^ hi.wrapping_mul(GOLDEN) ^ len as u64;
    (x.wrapping_mul(mult) >> shift) as usize
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "table_size keeps N below 255"
)]
const fn index_byte(i: usize) -> u8 {
    i as u8
}

#[cfg(test)]
mod tests {
    perfect_map! {
        static WORDS: u8 = [
            ("a", 1),
            ("ab", 2),
            ("abc", 3),
            ("Makefile", 4),
            ("makefile", 5),
            ("package.accept_keywords", 6),
        ];
    }

    #[test]
    fn finds_exact_keys_and_nothing_else() {
        assert_eq!(WORDS.get(b"a"), Some(1));
        assert_eq!(WORDS.get(b"ab"), Some(2));
        assert_eq!(WORDS.get(b"abc"), Some(3));
        assert_eq!(WORDS.get(b"Makefile"), Some(4));
        assert_eq!(WORDS.get(b"makefile"), Some(5));
        assert_eq!(WORDS.get(b"package.accept_keywords"), Some(6));
        for miss in [
            &b""[..],
            b"A",
            b"MAKEFILE",
            b"abcd",
            b"package.Xccept_keywords",
        ] {
            assert_eq!(WORDS.get(miss), None, "{miss:?}");
        }
    }
}
