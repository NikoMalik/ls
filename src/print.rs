use std::io::{self, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::args::{Layout, Options};
use crate::clock::{Clock, Date};
use crate::icons::Icon;
use crate::listing::{Entry, Kind, Loader, Source, c_string, join, split_path};
use crate::style;
use crate::users::Names;

const DEFAULT_WIDTH: usize = 80;
const ICON_WIDTH: usize = 2;
const GAP: usize = 2;
const YEAR_WIDTH: usize = 5;
const NO_SIZE: &str = "-";
const SPACES: [u8; 64] = [b' '; 64];
const YEAR_SECONDS: i64 = 365 * 24 * 60 * 60;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const UNITS: [(u32, &str); 4] = [(40, "TB"), (30, "GB"), (20, "MB"), (10, "KB")];

pub struct Printer<'o, W> {
    pub out: W,
    pub options: &'o Options,
    pub width: Option<usize>,
}

impl<W: Write> Printer<'_, W> {
    pub fn short(
        &mut self,
        entries: &[Entry<'_>],
        base: &[u8],
    ) -> io::Result<()> {
        let widths = match self.options.layout {
            Layout::Columns => column_widths(
                entries,
                self.icon_width(),
                self.width.unwrap_or(DEFAULT_WIDTH),
            ),
            Layout::OneLine => Vec::new(),
        };
        if widths.len() <= 1 {
            for entry in entries {
                self.name(entry, base)?;
                self.out.write_all(b"\r\n")?;
            }
            return Ok(());
        }
        let columns = split_columns(entries, widths.len());
        for row in 0..entries.len().div_ceil(widths.len()) {
            for (i, (column, width)) in columns.iter().zip(&widths).enumerate() {
                let Some(entry) = column.get(row) else {
                    continue;
                };
                self.name(entry, base)?;
                if i + 1 < columns.len() {
                    let used = self.icon_width() + display_width(entry);
                    self.pad(width + GAP - used)?;
                }
            }
            self.out.write_all(b"\r\n")?;
        }
        Ok(())
    }

    pub fn long(
        &mut self,
        entries: &[Entry<'_>],
        base: &[u8],
        accounts: [&[u8]; 2],
    ) -> io::Result<()> {
        let [users, groups] = accounts.map(Names::parse);
        let (my_user, my_group) = unsafe { (libc::geteuid(), libc::getegid()) };
        let mut clock = Clock::new();
        let mut digits = itoa::Buffer::new();
        let year_ago = now() - YEAR_SECONDS;
        let (mut user_max, mut group_max, mut size_max, mut unit_max) = (0, 0, 0, 0);
        for entry in entries {
            user_max = user_max.max(users.get(entry.meta.uid).len());
            group_max = group_max.max(groups.get(entry.meta.gid).len());
            if let Some(size) = Size::of(entry) {
                size_max = size_max.max(size.width(&mut digits));
                unit_max = unit_max.max(size.unit.len());
            } else {
                unit_max = unit_max.max(NO_SIZE.len());
            }
        }
        for entry in entries {
            let user = users.get(entry.meta.uid);
            let group = groups.get(entry.meta.gid);
            self.mode(entry)?;
            self.out.write_all(b" ")?;
            self.owner(&user, entry.meta.uid, my_user)?;
            self.pad(user_max - user.len() + 1)?;
            self.owner(&group, entry.meta.gid, my_group)?;
            self.pad(group_max - group.len() + 1)?;
            let unit = match Size::of(entry) {
                Some(size) => {
                    self.pad(size_max - size.width(&mut digits))?;
                    self.size(&size, &mut digits)?;
                    size.unit
                }
                None => {
                    self.pad(size_max)?;
                    NO_SIZE
                }
            };
            self.out.write_all(b" ")?;
            self.out.write_all(unit.as_bytes())?;
            self.pad(unit_max - unit.len() + 1)?;
            let recent = entry.meta.seconds > year_ago;
            self.time(clock.local(entry.meta.seconds), recent)?;
            self.name(entry, base)?;
            if entry.kind == Kind::Symlink {
                self.target(entry)?;
            }
            self.out.write_all(b"\r\n")?;
        }
        Ok(())
    }

    pub fn tree(
        &mut self,
        loader: &mut Loader,
        source: Source,
        depth: usize,
    ) -> io::Result<()> {
        let mut prefix = String::new();
        let (_, name) = split_path(&source.path);
        if name == b"." {
            let here = std::env::current_dir()?;
            let name = here.file_name().unwrap_or_default();
            self.out.write_all(name.as_encoded_bytes())?;
        } else {
            self.out.write_all(name)?;
        }
        self.out.write_all(b"\n")?;
        self.branch(loader, source, &mut prefix, depth)
    }

    fn branch(
        &mut self,
        loader: &mut Loader,
        source: Source,
        prefix: &mut String,
        depth: usize,
    ) -> io::Result<()> {
        let entries = loader.entries(&source, self.options);
        for (i, entry) in entries.iter().enumerate() {
            let last = i + 1 == entries.len();
            self.out.write_all(prefix.as_bytes())?;
            let corner = if last { "└── " } else { "├── " };
            self.out.write_all(corner.as_bytes())?;
            self.name(entry, &source.path)?;
            self.out.write_all(b"\r\n")?;
            if entry.kind != Kind::Directory || depth == 0 {
                continue;
            }
            let path = c_string(join(&source.path, entry.name.to_bytes()));
            let Ok(child) = loader.open_directory(&path) else {
                continue;
            };
            let len = prefix.len();
            prefix.push_str(if last { "    " } else { "│   " });
            self.branch(loader, child, prefix, depth - 1)?;
            prefix.truncate(len);
        }
        Ok(())
    }

    fn name(
        &mut self,
        entry: &Entry<'_>,
        base: &[u8],
    ) -> io::Result<()> {
        if self.options.icons {
            let icon = Icon::of(entry);
            self.color(icon.color)?;
            self.out.write_all(icon.glyph.as_bytes())?;
            self.color(style::RESET)?;
            self.out.write_all(b" ")?;
        }
        match entry.kind {
            Kind::Directory => self.color(style::DIRECTORY)?,
            Kind::Symlink => self.color(style::SYMLINK)?,
            Kind::File
            | Kind::Fifo
            | Kind::Socket
            | Kind::Block
            | Kind::Character
            | Kind::Unknown => {
                if entry.meta.is_executable() {
                    self.color(style::EXECUTABLE)?;
                }
            }
        }
        let name = entry.name.to_bytes();
        if self.options.hyperlinks {
            self.link(&join(base, name), name)?;
        } else {
            self.out.write_all(name)?;
        }
        self.color(style::RESET)
    }

    fn target(
        &mut self,
        entry: &Entry<'_>,
    ) -> io::Result<()> {
        self.out.write_all(b" -> ")?;
        let missing = entry.broken || entry.target.is_none();
        let target = entry.target.as_deref().unwrap_or(b"[missing]");
        if missing {
            self.color(style::SYMLINK_MISSING)?;
        } else {
            self.color(style::SYMLINK_TARGET)?;
        }
        if self.options.hyperlinks && !missing {
            self.link(target, target)?;
        } else {
            self.out.write_all(target)?;
        }
        self.color(style::RESET)
    }

    fn link(
        &mut self,
        path: &[u8],
        text: &[u8],
    ) -> io::Result<()> {
        self.out.write_all(b"\x1b]8;;file://")?;
        self.out.write_all(path)?;
        self.out.write_all(b"\x1b\\")?;
        self.out.write_all(text)?;
        self.out.write_all(b"\x1b]8;;\x1b\\")
    }

    fn mode(
        &mut self,
        entry: &Entry<'_>,
    ) -> io::Result<()> {
        let text = mode(entry);
        if !self.options.color {
            return self.out.write_all(&text);
        }
        let [kind, rights @ ..] = text;
        self.color(mode_color(kind))?;
        self.out.write_all(&[kind])?;
        self.color(style::RESET)?;
        let mut last = "";
        for letter in rights {
            let color = mode_color(letter);
            if color != last {
                self.color(color)?;
                last = color;
            }
            self.out.write_all(&[letter])?;
        }
        self.color(style::RESET)
    }

    fn owner(
        &mut self,
        name: &[u8],
        id: u32,
        mine: u32,
    ) -> io::Result<()> {
        self.color(owner_color(id, mine))?;
        self.out.write_all(name)?;
        self.color(style::RESET)
    }

    fn size(
        &mut self,
        size: &Size,
        digits: &mut itoa::Buffer,
    ) -> io::Result<()> {
        self.out.write_all(digits.format(size.whole).as_bytes())?;
        match size.tenth {
            Some(tenth) => self.out.write_all(&[b'.', b'0' + tenth]),
            None => Ok(()),
        }
    }

    fn time(
        &mut self,
        date: Date,
        recent: bool,
    ) -> io::Result<()> {
        let month = usize::try_from(date.month - 1).expect("a month starts from one");
        assert!(month < MONTHS.len(), "month {month}");
        self.out.write_all(&two_digits(date.day, b' '))?;
        self.out.write_all(b" ")?;
        self.out.write_all(MONTHS[month].as_bytes())?;
        self.out.write_all(b" ")?;
        if recent {
            self.out.write_all(&two_digits(date.hour, b' '))?;
            self.out.write_all(b":")?;
            self.out.write_all(&two_digits(date.minute, b'0'))?;
        } else {
            let mut digits = itoa::Buffer::new();
            let year = digits.format(date.year);
            self.pad(YEAR_WIDTH.saturating_sub(year.len()))?;
            self.out.write_all(year.as_bytes())?;
        }
        self.out.write_all(b" ")
    }

    fn color(
        &mut self,
        code: &str,
    ) -> io::Result<()> {
        if self.options.color {
            self.out.write_all(code.as_bytes())?;
        }
        Ok(())
    }

    fn pad(
        &mut self,
        count: usize,
    ) -> io::Result<()> {
        let mut left = count;
        while left > 0 {
            let chunk = left.min(SPACES.len());
            self.out.write_all(&SPACES[..chunk])?;
            left -= chunk;
        }
        Ok(())
    }

    fn icon_width(&self) -> usize {
        if self.options.icons { ICON_WIDTH } else { 0 }
    }
}

fn display_width(entry: &Entry<'_>) -> usize {
    let bytes = entry.name.to_bytes();
    bytes.iter().filter(|&&b| b & 0xC0 != 0x80).count()
}

fn split_columns<'e, 'n>(
    entries: &'e [Entry<'n>],
    count: usize,
) -> Vec<&'e [Entry<'n>]> {
    assert!(count > 0, "at least one column");
    let rows = entries.len().div_ceil(count);
    let short = count * rows - entries.len();
    let mut rest = entries;
    (0..count)
        .map(|i| {
            let (column, tail) = rest.split_at(rows - usize::from(i + short >= count));
            rest = tail;
            column
        })
        .collect()
}

fn column_widths(
    entries: &[Entry<'_>],
    icon_width: usize,
    window: usize,
) -> Vec<usize> {
    for count in (2..=window.min(entries.len())).rev() {
        let mut free = window.checked_sub((count - 1) * GAP + icon_width * count);
        let mut widths = Vec::with_capacity(count);
        if free.is_none() {
            continue;
        }
        for column in split_columns(entries, count) {
            let width = column.iter().map(display_width).max().unwrap_or(0);
            free = free.and_then(|free| free.checked_sub(width));
            if free.is_none() {
                break;
            }
            widths.push(width + icon_width);
        }
        if free.is_some() {
            return widths;
        }
    }
    Vec::new()
}

fn mode(entry: &Entry<'_>) -> [u8; 10] {
    let mut text = *b"-rwxrwxrwx";
    text[0] = match entry.kind {
        Kind::Block => b'b',
        Kind::Character => b'c',
        Kind::Directory => b'd',
        Kind::Fifo => b'p',
        Kind::Symlink => b'l',
        Kind::File | Kind::Socket | Kind::Unknown => b'-',
    };
    for (i, letter) in text[1..].iter_mut().enumerate() {
        if entry.meta.mode & (0o400 >> i) == 0 {
            *letter = b'-';
        }
    }
    text
}

fn mode_color(letter: u8) -> &'static str {
    match letter {
        b'd' => style::DIRECTORY,
        b'l' => style::SYMLINK,
        b'r' | b'b' | b'c' | b'p' => style::YELLOW,
        b'w' => style::RED,
        b'x' => style::GREEN,
        _ => style::GRAY,
    }
}

fn owner_color(
    id: u32,
    mine: u32,
) -> &'static str {
    if id == 0 {
        style::RED
    } else if id == mine {
        style::CYAN
    } else {
        style::YELLOW
    }
}

struct Size {
    whole: u64,
    tenth: Option<u8>,
    unit: &'static str,
}

impl Size {
    fn of(entry: &Entry<'_>) -> Option<Self> {
        if entry.kind == Kind::Directory {
            return None;
        }
        let bytes = entry.meta.size;
        for (shift, unit) in UNITS {
            if bytes >> shift > 0 {
                let tenths = (u128::from(bytes) * 10 + (1 << (shift - 1))) >> shift;
                return Some(Self {
                    whole: u64::try_from(tenths / 10).expect("not more than the size"),
                    tenth: Some(u8::try_from(tenths % 10).expect("one digit")),
                    unit,
                });
            }
        }
        Some(Self {
            whole: bytes,
            tenth: None,
            unit: "B",
        })
    }

    fn width(
        &self,
        digits: &mut itoa::Buffer,
    ) -> usize {
        digits.format(self.whole).len() + if self.tenth.is_some() { 2 } else { 0 }
    }
}

fn two_digits(
    number: i64,
    lead: u8,
) -> [u8; 2] {
    let number = u8::try_from(number).expect("a part of a date");
    assert!(number < 100, "{number} has more than two digits");
    let tens = if number < 10 {
        lead
    } else {
        b'0' + number / 10
    };
    [tens, b'0' + number % 10]
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listing::Meta;

    fn file(size: u64) -> Entry<'static> {
        Entry {
            name: c"x",
            kind: Kind::File,
            meta: Meta {
                size,
                ..Meta::default()
            },
            target: None,
            broken: false,
        }
    }

    #[test]
    fn sizes_round_half_up_to_one_digit() {
        for (bytes, want) in [
            (0, ("0", "B")),
            (1023, ("1023", "B")),
            (1024, ("1.0", "KB")),
            (1280, ("1.3", "KB")),
            (5_000_000, ("4.8", "MB")),
            (3 << 30, ("3.0", "GB")),
            (u64::MAX, ("16777216.0", "TB")),
        ] {
            let size = Size::of(&file(bytes)).expect("a file has a size");
            let number = match size.tenth {
                Some(tenth) => format!("{}.{tenth}", size.whole),
                None => size.whole.to_string(),
            };
            assert_eq!(size.width(&mut itoa::Buffer::new()), number.len());
            assert_eq!((number.as_str(), size.unit), want, "{bytes}");
        }
    }

    #[test]
    fn root_is_red_even_for_root() {
        assert_eq!(owner_color(0, 1000), style::RED);
        assert_eq!(owner_color(0, 0), style::RED);
        assert_eq!(owner_color(1000, 1000), style::CYAN);
        assert_eq!(owner_color(1001, 1000), style::YELLOW);
    }

    #[test]
    fn columns_never_pass_the_window_and_keep_every_entry() {
        for total in 1..40 {
            let entries: Vec<_> = (0..total).map(|_| file(0)).collect();
            for window in 0..50 {
                let widths = column_widths(&entries, ICON_WIDTH, window);
                if widths.is_empty() {
                    continue;
                }
                let line = widths.iter().sum::<usize>() + (widths.len() - 1) * GAP;
                assert!(line <= window, "{line} in {window}");
                let columns = split_columns(&entries, widths.len());
                assert_eq!(columns.iter().map(|c| c.len()).sum::<usize>(), total);
            }
        }
    }
}
