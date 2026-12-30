use std::cell::UnsafeCell;
use std::ffi::{CStr, CString, OsStr};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::MetadataExt;
use std::time::Duration;

use uringo::{At, Completion, Ring, Tag};

use crate::args::Options;
use crate::natord;

const WINDOW: usize = 256;
const READ_CHUNK: usize = 64 << 10;
const ACCOUNTS_CHUNK: usize = 16 << 10;
const LINK_MAX: usize = 4096;
const TURN: Duration = Duration::from_secs(60);
const STAT_MASK: u32 =
    libc::STATX_MODE | libc::STATX_UID | libc::STATX_GID | libc::STATX_SIZE | libc::STATX_MTIME;

const DIRENT_HEADER: usize = 19;

const OPEN: u8 = 0;
const STAT: u8 = 1;
const ACCOUNTS_OPEN: u8 = 2;
const ACCOUNTS_READ: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Directory,
    File,
    Symlink,
    Fifo,
    Socket,
    Block,
    Character,
    Unknown,
}

impl Kind {
    fn from_dirent(kind: u8) -> Self {
        match kind {
            libc::DT_DIR => Self::Directory,
            libc::DT_REG => Self::File,
            libc::DT_LNK => Self::Symlink,
            libc::DT_FIFO => Self::Fifo,
            libc::DT_SOCK => Self::Socket,
            libc::DT_BLK => Self::Block,
            libc::DT_CHR => Self::Character,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Meta {
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub size: u64,
    pub seconds: i64,
    pub nanoseconds: u32,
}

impl Meta {
    pub fn is_executable(&self) -> bool {
        self.mode & 0o111 != 0
    }

    pub fn is_directory(&self) -> bool {
        self.mode & libc::S_IFMT == libc::S_IFDIR
    }
}

impl From<&libc::statx> for Meta {
    fn from(stat: &libc::statx) -> Self {
        Self {
            mode: u32::from(stat.stx_mode),
            uid: stat.stx_uid,
            gid: stat.stx_gid,
            size: stat.stx_size,
            seconds: stat.stx_mtime.tv_sec,
            nanoseconds: stat.stx_mtime.tv_nsec,
        }
    }
}

#[derive(Debug)]
pub struct Entry<'a> {
    pub name: &'a CStr,
    pub kind: Kind,
    pub meta: Meta,
    pub target: Option<Box<[u8]>>,
    pub broken: bool,
}

impl<'a> Entry<'a> {
    fn new(
        name: &'a CStr,
        kind: Kind,
    ) -> Self {
        Self {
            name,
            kind,
            meta: Meta::default(),
            target: None,
            broken: false,
        }
    }
}

pub struct Source {
    pub path: Vec<u8>,
    dir: OwnedFd,
    names: Names,
}

enum Names {
    Directory(Vec<u8>),
    Single(CString, Kind),
}

#[derive(Default)]
struct Accounts {
    file: Option<OwnedFd>,
    text: Vec<u8>,
    len: usize,
}

struct Slot {
    entry: usize,
    stat: UnsafeCell<libc::statx>,
}

pub struct Loader {
    ring: Ring,
    slots: Vec<Slot>,
    accounts: [Accounts; 2],
}

impl Loader {
    pub fn new() -> io::Result<Self> {
        Ok(Self {
            ring: Ring::new(u32::try_from(WINDOW).expect("small"))?,
            slots: Vec::new(),
            accounts: Default::default(),
        })
    }

    pub fn request_accounts(&mut self) {
        for (id, path) in [(0, c"/etc/passwd"), (1, c"/etc/group")] {
            let at = At {
                dir: libc::AT_FDCWD,
                path,
                flags: libc::O_CLOEXEC,
            };
            unsafe { self.ring.open_at(at, 0, Tag::new(ACCOUNTS_OPEN, id)) };
        }
    }

    pub fn accounts(&self) -> [&[u8]; 2] {
        self.accounts.each_ref().map(|a| &a.text[..a.len])
    }

    pub fn open(
        &mut self,
        path: &CStr,
    ) -> io::Result<Source> {
        let err = match self.open_directory(path) {
            Err(err) if err.raw_os_error() == Some(libc::ENOTDIR) => err,
            done => return done,
        };
        let (parent, name) = split_path(path.to_bytes());
        if name.is_empty() {
            return Err(err);
        }
        let trimmed = &path.to_bytes()[..path.to_bytes().len() - trailing_slashes(path.to_bytes())];
        let mode = std::fs::symlink_metadata(OsStr::from_bytes(trimmed))?.mode();
        let kind = u8::try_from((mode & libc::S_IFMT) >> 12).expect("four bits");
        let name = c_string(name.to_vec());
        Ok(Source {
            dir: self.open_fd(&c_string(parent.to_vec()))?,
            path: parent.to_vec(),
            names: Names::Single(name, Kind::from_dirent(kind)),
        })
    }

    pub fn open_directory(
        &mut self,
        path: &CStr,
    ) -> io::Result<Source> {
        let dir = self.open_fd(path)?;
        let names = Names::Directory(read_directory(&dir)?);
        Ok(Source {
            path: path.to_bytes().to_vec(),
            dir,
            names,
        })
    }

    fn open_fd(
        &mut self,
        path: &CStr,
    ) -> io::Result<OwnedFd> {
        let at = At {
            dir: libc::AT_FDCWD,
            path,
            flags: libc::O_DIRECTORY | libc::O_CLOEXEC,
        };
        unsafe { self.ring.open_at(at, 0, Tag::new(OPEN, 0)) };
        let mut opened = None;
        drive(&mut self.ring, &mut self.accounts, |_, done| {
            opened = Some(done.result);
        });
        let result = opened.expect("the open has completed");
        if result < 0 {
            return Err(io::Error::from_raw_os_error(-result));
        }
        Ok(unsafe { OwnedFd::from_raw_fd(result) })
    }

    pub fn entries<'s>(
        &mut self,
        source: &'s Source,
        options: &Options,
    ) -> Vec<Entry<'s>> {
        let mut entries = match &source.names {
            Names::Directory(raw) => parse_directory(raw, options),
            Names::Single(name, kind) => vec![Entry::new(name, *kind)],
        };
        if options.long {
            for entry in entries.iter_mut().filter(|e| e.kind == Kind::Symlink) {
                entry.target = read_link(&source.dir, entry.name);
            }
        }
        self.stat(source.dir.as_raw_fd(), &mut entries, options);
        sort(entries, options)
    }

    fn stat(
        &mut self,
        dir: RawFd,
        entries: &mut [Entry<'_>],
        options: &Options,
    ) {
        let every = options.long || options.by_time;
        let files = options.color || options.icons;
        let mut wanted = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| every || (files && e.kind != Kind::Directory))
            .map(|(i, e)| (i, e.name))
            .collect::<Vec<_>>()
            .into_iter();
        let Self {
            ring,
            slots,
            accounts,
        } = self;
        while slots.len() < wanted.len().min(WINDOW) {
            slots.push(Slot {
                entry: 0,
                stat: UnsafeCell::new(unsafe { std::mem::zeroed() }),
            });
        }
        for (id, slot) in slots.iter_mut().enumerate() {
            let Some((entry, name)) = wanted.next() else {
                break;
            };
            slot.entry = entry;
            queue_stat(
                ring,
                slot,
                At {
                    dir,
                    path: name,
                    flags: 0,
                },
                id,
            );
        }
        drive(ring, accounts, |ring, done| {
            let id = usize::try_from(done.tag.id()).expect("a slot number");
            let slot = &mut slots[id];
            let entry = &mut entries[slot.entry];
            if done.result == 0 {
                entry.meta = Meta::from(&*slot.stat.get_mut());
            } else if !entry.broken {
                entry.broken = true;
                let at = At {
                    dir,
                    path: entry.name,
                    flags: libc::AT_SYMLINK_NOFOLLOW,
                };
                queue_stat(ring, slot, at, id);
                return;
            }
            if let Some((next, name)) = wanted.next() {
                slot.entry = next;
                queue_stat(
                    ring,
                    slot,
                    At {
                        dir,
                        path: name,
                        flags: 0,
                    },
                    id,
                );
            }
        });
    }
}

fn queue_stat(
    ring: &mut Ring,
    slot: &Slot,
    at: At<'_>,
    id: usize,
) {
    let tag = Tag::new(STAT, id as u64);
    unsafe { ring.statx(at, STAT_MASK, slot.stat.get(), tag) };
}

fn drive(
    ring: &mut Ring,
    accounts: &mut [Accounts; 2],
    mut handle: impl FnMut(&mut Ring, Completion),
) {
    while !ring.is_idle() {
        if let Err(err) = ring.wait(TURN) {
            eprintln!("lsr: io_uring: {err}");
            std::process::exit(1);
        }
        while let Some(done) = ring.next_completion() {
            match done.tag.kind() {
                OPEN | STAT => handle(ring, done),
                kind @ (ACCOUNTS_OPEN | ACCOUNTS_READ) => {
                    let id = usize::from(done.tag.id() == 1);
                    accounts[id].advance(ring, kind, done);
                }
                kind => unreachable!("no operation has the kind {kind}"),
            }
        }
    }
}

impl Accounts {
    fn advance(
        &mut self,
        ring: &mut Ring,
        kind: u8,
        done: Completion,
    ) {
        let Ok(result) = usize::try_from(done.result) else {
            return;
        };
        if kind == ACCOUNTS_OPEN {
            self.file = Some(unsafe { OwnedFd::from_raw_fd(done.result) });
        } else {
            self.len += result;
            if self.len < self.text.len() {
                return;
            }
        }
        self.text.resize(self.len + ACCOUNTS_CHUNK, 0);
        let file = self.file.as_ref().expect("opened before the read");
        let tag = Tag::new(ACCOUNTS_READ, done.tag.id());
        let offset = self.len as u64;
        unsafe { ring.read(file.as_raw_fd(), &mut self.text[self.len..], offset, tag) };
    }
}

fn read_directory(dir: &OwnedFd) -> io::Result<Vec<u8>> {
    let mut raw = Vec::new();
    loop {
        if raw.capacity() - raw.len() < READ_CHUNK / 2 {
            raw.reserve(READ_CHUNK);
        }
        let room = raw.spare_capacity_mut();
        let read = unsafe {
            libc::syscall(
                libc::SYS_getdents64,
                dir.as_raw_fd(),
                room.as_mut_ptr(),
                room.len(),
            )
        };
        match usize::try_from(read) {
            Ok(0) => return Ok(raw),
            Ok(read) => {
                assert!(read <= room.len(), "getdents wrote {read} bytes");
                unsafe { raw.set_len(raw.len() + read) };
            }
            Err(_) => return Err(io::Error::last_os_error()),
        }
    }
}

fn parse_directory<'a>(
    raw: &'a [u8],
    options: &Options,
) -> Vec<Entry<'a>> {
    let hidden = options.all || options.almost_all;
    let mut entries = Vec::new();
    if options.all && options.tree.is_none() {
        entries.push(Entry::new(c".", Kind::Directory));
        entries.push(Entry::new(c"..", Kind::Directory));
    }
    let mut rest = raw;
    while let Some(header) = rest.first_chunk::<DIRENT_HEADER>() {
        let len = usize::from(u16::from_ne_bytes([header[16], header[17]]));
        assert!(
            len > DIRENT_HEADER && len <= rest.len(),
            "a directory record of {len} bytes"
        );
        let (record, tail) = rest.split_at(len);
        rest = tail;
        let name = CStr::from_bytes_until_nul(&record[DIRENT_HEADER..])
            .expect("the kernel ends names with a nul");
        let bytes = name.to_bytes();
        if bytes == b"." || bytes == b".." || (!hidden && bytes.starts_with(b".")) {
            continue;
        }
        entries.push(Entry::new(name, Kind::from_dirent(header[18])));
    }
    entries
}

fn read_link(
    dir: &OwnedFd,
    name: &CStr,
) -> Option<Box<[u8]>> {
    let mut target = [0u8; LINK_MAX];
    let len = unsafe {
        libc::readlinkat(
            dir.as_raw_fd(),
            name.as_ptr(),
            target.as_mut_ptr().cast(),
            LINK_MAX,
        )
    };
    let len = usize::try_from(len).ok()?;
    target.get(..len).map(Box::from)
}

#[derive(Clone, Copy)]
struct SortKey {
    directory: bool,
    seconds: i64,
    nanoseconds: u32,
    prefix: u64,
    start: usize,
    end: usize,
    entry: usize,
}

fn sort<'a>(
    entries: Vec<Entry<'a>>,
    options: &Options,
) -> Vec<Entry<'a>> {
    let mut text = Vec::new();
    let mut keys: Vec<SortKey> = Vec::with_capacity(entries.len());
    for (i, entry) in entries.iter().enumerate() {
        let start = text.len();
        natord::push_key(entry.name.to_bytes(), &mut text);
        let time = if options.by_time {
            entry.meta
        } else {
            Meta::default()
        };
        keys.push(SortKey {
            directory: options.directories_first && entry.kind == Kind::Directory,
            seconds: time.seconds,
            nanoseconds: time.nanoseconds,
            prefix: prefix(&text[start..]),
            start,
            end: text.len(),
            entry: i,
        });
    }
    keys.sort_unstable_by(|a, b| {
        (b.directory, b.seconds, b.nanoseconds)
            .cmp(&(a.directory, a.seconds, a.nanoseconds))
            .then_with(|| a.prefix.cmp(&b.prefix))
            .then_with(|| text[a.start..a.end].cmp(&text[b.start..b.end]))
            .then_with(|| entries[a.entry].name.cmp(entries[b.entry].name))
    });
    if options.reverse {
        keys.reverse();
    }
    let mut entries: Vec<_> = entries.into_iter().map(Some).collect();
    keys.iter()
        .map(|key| entries[key.entry].take().expect("every entry has one key"))
        .collect()
}

fn prefix(key: &[u8]) -> u64 {
    let mut head = [0u8; 8];
    let len = key.len().min(head.len());
    head[..len].copy_from_slice(&key[..len]);
    u64::from_be_bytes(head)
}

fn trailing_slashes(path: &[u8]) -> usize {
    path.iter().rev().take_while(|&&b| b == b'/').count()
}

pub fn split_path(path: &[u8]) -> (&[u8], &[u8]) {
    let trimmed = &path[..path.len() - trailing_slashes(path)];
    match trimmed.iter().rposition(|&b| b == b'/') {
        Some(0) => (b"/", &trimmed[1..]),
        Some(at) => (&trimmed[..at], &trimmed[at + 1..]),
        None => (b".", trimmed),
    }
}

pub fn join(
    base: &[u8],
    name: &[u8],
) -> Vec<u8> {
    let slash: &[u8] = if base.ends_with(b"/") { b"" } else { b"/" };
    [base, slash, name].concat()
}

pub fn c_string(path: Vec<u8>) -> CString {
    CString::new(path).expect("paths come from C strings")
}

impl Source {
    pub fn resolve(&mut self) {
        let link = format!("/proc/self/fd/{}", self.dir.as_raw_fd());
        if let Ok(path) = std::fs::read_link(link) {
            self.path = path.into_os_string().into_vec();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_path_edges() {
        for (path, parent, name) in [
            ("a", ".", "a"),
            ("a/b//", "a", "b"),
            ("/a", "/", "a"),
            ("/", ".", ""),
        ] {
            assert_eq!(
                split_path(path.as_bytes()),
                (parent.as_bytes(), name.as_bytes()),
                "{path}"
            );
        }
        assert_eq!(join(b"/", b"a"), b"/a");
        assert_eq!(join(b"x", b"a"), b"x/a");
    }
}
