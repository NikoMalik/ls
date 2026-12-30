use std::borrow::Cow;

use probemap::HashMap;

use crate::strconv;

pub struct Names<'a>(HashMap<u32, &'a [u8]>);

impl<'a> Names<'a> {
    pub fn parse(text: &'a [u8]) -> Self {
        let mut names = HashMap::new();
        for line in text.split(|&b| b == b'\n') {
            if line.starts_with(b"#") {
                continue;
            }
            let mut fields = line.split(|&b| b == b':');
            let (Some(name), Some(id)) = (fields.next(), fields.nth(1)) else {
                continue;
            };
            if let Ok(id) = strconv::parse(id)
                && !names.contains_key(&id)
            {
                names.insert(id, name);
            }
        }
        Self(names)
    }

    pub fn get(
        &self,
        id: u32,
    ) -> Cow<'a, [u8]> {
        match self.0.get(&id) {
            Some(&name) => Cow::Borrowed(name),
            None => Cow::Owned(itoa::Buffer::new().format(id).as_bytes().to_vec()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_name_wins_and_bad_lines_are_skipped() {
        let names =
            Names::parse(b"# c:x:9\nroot:x:0:0::/:/bin/sh\n\nbad\nb:x:-1:\ntoor:x:0:\nme:x:1000");
        assert_eq!(&*names.get(0), b"root");
        assert_eq!(&*names.get(1000), b"me");
        assert_eq!(&*names.get(9), b"9");
        assert_eq!(&*names.get(4_294_967_295), b"4294967295");
    }
}
