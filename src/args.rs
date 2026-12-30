use std::ffi::{CString, OsString};
use std::os::unix::ffi::OsStringExt;

use crate::ascii;
use crate::perfect_map::perfect_map;
use crate::strconv;

pub const USAGE: &str = r#"Usage:
  lsr [options] [path...]

  --help                           Print this message and exit
  --version                        Print the version string

DISPLAY OPTIONS
  -1, --oneline                    Print entries one per line
  -a, --all                        Show files that start with a dot (ASCII 0x2E)
  -A, --almost-all                 Like --all, but skips implicit "." and ".." directories
  -C, --columns                    Print the output in columns
      --color=WHEN                 When to use colors (always, auto, never)
      --group-directories-first    Print all directories before printing regular files
      --hyperlinks=WHEN            When to use OSC 8 hyperlinks (always, auto, never)
      --icons=WHEN                 When to display icons (always, auto, never)
  -l, --long                       Display extended file metadata
  -r, --reverse                    Reverse the sort order
  -t, --time                       Sort the entries by modification time, most recent first
      --tree[=DEPTH]               Display entries in a tree format (optional limit depth)
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Columns,
    OneLine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub all: bool,
    pub almost_all: bool,
    pub long: bool,
    pub by_time: bool,
    pub reverse: bool,
    pub directories_first: bool,
    pub color: bool,
    pub hyperlinks: bool,
    pub icons: bool,
    pub layout: Layout,
    pub tree: Option<usize>,
    pub paths: Vec<CString>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    List(Options),
    Help,
    Version,
}

#[derive(Debug, Clone, Copy)]
enum Flag {
    All,
    AlmostAll,
    Color,
    Columns,
    DirectoriesFirst,
    Help,
    HumanReadable,
    Hyperlinks,
    Icons,
    Long,
    OneLine,
    Reverse,
    Time,
    Tree,
    Version,
}

perfect_map! {
    static FLAGS: Flag = [
        ("all", Flag::All),
        ("almost-all", Flag::AlmostAll),
        ("color", Flag::Color),
        ("columns", Flag::Columns),
        ("group-directories-first", Flag::DirectoriesFirst),
        ("help", Flag::Help),
        ("human-readable", Flag::HumanReadable),
        ("hyperlinks", Flag::Hyperlinks),
        ("icons", Flag::Icons),
        ("long", Flag::Long),
        ("oneline", Flag::OneLine),
        ("reverse", Flag::Reverse),
        ("time", Flag::Time),
        ("tree", Flag::Tree),
        ("version", Flag::Version),
    ];
}

pub fn parse(
    args: impl IntoIterator<Item = OsString>,
    terminal: bool,
) -> Result<Command, String> {
    let mut options = Options {
        all: false,
        almost_all: false,
        long: false,
        by_time: false,
        reverse: false,
        directories_first: true,
        color: terminal,
        hyperlinks: terminal,
        icons: terminal,
        layout: layout(terminal),
        tree: None,
        paths: Vec::new(),
    };
    for arg in args {
        let arg = arg.into_vec();
        if let Some(long) = arg.strip_prefix(b"--") {
            let (name, value) = match long.iter().position(|&b| b == b'=') {
                Some(at) => (&long[..at], &long[at + 1..]),
                None => (long, &b""[..]),
            };
            match FLAGS.get(name) {
                Some(Flag::Help) => return Ok(Command::Help),
                Some(Flag::Version) => return Ok(Command::Version),
                Some(flag) => options.set(flag, value, terminal)?,
                None => return Err(invalid("opt", name)),
            }
        } else if let Some(letters) = arg.strip_prefix(b"-") {
            for &letter in letters {
                options.set_short(letter)?;
            }
        } else {
            options
                .paths
                .push(CString::new(arg).expect("the kernel ends an argument at the first nul"));
        }
    }
    if options.paths.is_empty() {
        options.paths.push(c".".to_owned());
    }
    Ok(Command::List(options))
}

impl Options {
    fn set_short(
        &mut self,
        letter: u8,
    ) -> Result<(), String> {
        match letter {
            b'1' => self.layout = Layout::OneLine,
            b'A' => self.almost_all = true,
            b'C' => self.layout = Layout::Columns,
            b'a' => self.all = true,
            b'h' => {}
            b'l' => self.long = true,
            b'r' => self.reverse = true,
            b't' => self.by_time = true,
            _ => return Err(invalid("opt", &[letter])),
        }
        Ok(())
    }

    fn set(
        &mut self,
        flag: Flag,
        value: &[u8],
        terminal: bool,
    ) -> Result<(), String> {
        match flag {
            Flag::All => self.all = boolean(value)?,
            Flag::AlmostAll => self.almost_all = boolean(value)?,
            Flag::Color => self.color = when("color", value, terminal)?,
            Flag::Columns => self.layout = layout(boolean(value)?),
            Flag::DirectoriesFirst => self.directories_first = boolean(value)?,
            Flag::HumanReadable => {}
            Flag::Hyperlinks => self.hyperlinks = when("hyperlinks", value, terminal)?,
            Flag::Icons => self.icons = when("icons", value, terminal)?,
            Flag::Long => self.long = boolean(value)?,
            Flag::OneLine => self.layout = layout(!boolean(value)?),
            Flag::Reverse => self.reverse = boolean(value)?,
            Flag::Time => self.by_time = boolean(value)?,
            Flag::Tree if value.is_empty() => self.tree = Some(usize::MAX),
            Flag::Tree => {
                let depth = strconv::parse(value).map_err(|_| invalid("tree depth", value))?;
                self.tree = Some(depth);
            }
            Flag::Help | Flag::Version => unreachable!("handled by the caller"),
        }
        Ok(())
    }
}

fn layout(columns: bool) -> Layout {
    if columns {
        Layout::Columns
    } else {
        Layout::OneLine
    }
}

fn boolean(value: &[u8]) -> Result<bool, String> {
    let is = |word: &str| ascii::eq_ignore_case(value, word.as_bytes());
    if value.is_empty() || is("true") || is("1") {
        Ok(true)
    } else if is("false") || is("0") {
        Ok(false)
    } else {
        Err(invalid("boolean", value))
    }
}

fn when(
    option: &str,
    value: &[u8],
    terminal: bool,
) -> Result<bool, String> {
    match value {
        b"always" => Ok(true),
        b"auto" => Ok(terminal),
        b"never" => Ok(false),
        _ => Err(invalid(&format!("{option} option"), value)),
    }
}

fn invalid(
    what: &str,
    value: &[u8],
) -> String {
    format!("Invalid {what}: '{}'", String::from_utf8_lossy(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Command, String> {
        parse(args.iter().map(OsString::from), false)
    }

    fn list(args: &[&str]) -> Options {
        match run(args) {
            Ok(Command::List(options)) => options,
            other => panic!("{args:?} gave {other:?}"),
        }
    }

    #[test]
    fn short_letters_combine_and_the_last_layout_wins() {
        let options = list(&["-lahtr", "-C1", "x", "y"]);
        assert!(options.long && options.all && options.by_time && options.reverse);
        assert_eq!(options.layout, Layout::OneLine);
        assert_eq!(options.paths, [c"x".to_owned(), c"y".to_owned()]);
        assert_eq!(list(&[]).paths, [c".".to_owned()]);
    }

    #[test]
    fn long_options_take_values() {
        let options = list(&[
            "--color=always",
            "--all=FALSE",
            "--group-directories-first=0",
            "--columns",
        ]);
        assert!(options.color && !options.all && !options.directories_first);
        assert_eq!(options.layout, Layout::Columns);
        assert_eq!(list(&["--tree"]).tree, Some(usize::MAX));
        assert_eq!(list(&["--tree=2"]).tree, Some(2));
    }

    #[test]
    fn bad_input_names_the_value() {
        for (arg, want) in [
            ("-z", "Invalid opt: 'z'"),
            ("--nope", "Invalid opt: 'nope'"),
            ("--long=maybe", "Invalid boolean: 'maybe'"),
            ("--icons=x", "Invalid icons option: 'x'"),
            ("--tree=x", "Invalid tree depth: 'x'"),
        ] {
            assert_eq!(run(&[arg]), Err(want.to_owned()));
        }
        assert_eq!(run(&["--help", "-z"]), Ok(Command::Help));
        assert_eq!(run(&["--version"]), Ok(Command::Version));
    }
}
