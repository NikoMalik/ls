mod args;
mod ascii;
mod clock;
mod icons;
mod listing;
mod natord;
mod perfect_map;
mod print;
mod strconv;
mod style;
mod users;

use std::ffi::CStr;
use std::io::{self, BufWriter, Write};
use std::mem::ManuallyDrop;

use crate::args::{Command, Options};
use crate::listing::Loader;
use crate::print::Printer;

const FAILURE: i32 = 1;
const OUT_BUFFER: usize = 64 << 10;

fn main() -> ! {
    std::process::exit(run())
}

fn run() -> i32 {
    let width = terminal_width();
    let command = args::parse(std::env::args_os().skip(1), width.is_some());
    let done = match command {
        Ok(Command::List(options)) => list(&options, width),
        Ok(Command::Help) => print_text(args::USAGE),
        Ok(Command::Version) => print_text(concat!("lsr v", env!("CARGO_PKG_VERSION"), "\r\n")),
        Err(message) => {
            eprintln!("{message}");
            return FAILURE;
        }
    };
    match done {
        Ok(code) => code,
        Err(err) if err.kind() == io::ErrorKind::BrokenPipe => 0,
        Err(err) => {
            eprintln!("lsr: {err}");
            FAILURE
        }
    }
}

fn print_text(text: &str) -> io::Result<i32> {
    io::stdout().write_all(text.as_bytes())?;
    Ok(0)
}

fn list(
    options: &Options,
    width: Option<usize>,
) -> io::Result<i32> {
    let mut code = 0;
    let mut loader = ManuallyDrop::new(Loader::new()?);
    let mut printer = Printer {
        out: BufWriter::with_capacity(OUT_BUFFER, io::stdout().lock()),
        options,
        width,
    };
    if options.long && options.tree.is_none() {
        loader.request_accounts();
    }
    let mut printed = false;
    for path in &options.paths {
        match print_path(&mut loader, &mut printer, path, printed) {
            Ok(()) => printed = true,
            Err(Failure::Path(err)) => {
                report(path, &err);
                code = FAILURE;
            }
            Err(Failure::Output(err)) => return Err(err),
        }
    }
    printer.out.flush()?;
    Ok(code)
}

enum Failure {
    Path(io::Error),
    Output(io::Error),
}

impl From<io::Error> for Failure {
    fn from(err: io::Error) -> Self {
        Self::Output(err)
    }
}

fn print_path<W: Write>(
    loader: &mut Loader,
    printer: &mut Printer<'_, W>,
    path: &CStr,
    separate: bool,
) -> Result<(), Failure> {
    let options = printer.options;
    let mut source = loader.open(path).map_err(Failure::Path)?;
    if options.hyperlinks {
        source.resolve();
    }
    if separate {
        printer.out.write_all(b"\r\n")?;
    }
    if let Some(depth) = options.tree {
        return Ok(printer.tree(loader, source, depth)?);
    }
    if options.paths.len() > 1 {
        printer.out.write_all(path.to_bytes())?;
        printer.out.write_all(b":\r\n")?;
    }
    let entries = loader.entries(&source, options);
    if options.long {
        printer.long(&entries, &source.path, loader.accounts())?;
    } else {
        printer.short(&entries, &source.path)?;
    }
    Ok(())
}

fn report(
    path: &CStr,
    err: &io::Error,
) {
    let path = path.to_string_lossy();
    let reason = match err.raw_os_error() {
        Some(libc::ENOENT) => "No such file or directory",
        Some(libc::EACCES) => "Permission denied",
        _ => &err.to_string(),
    };
    eprintln!("cannot access '{path}': {reason}");
}

fn terminal_width() -> Option<usize> {
    let mut size = unsafe { std::mem::zeroed::<libc::winsize>() };
    let done = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &raw mut size) };
    (done == 0).then_some(usize::from(size.ws_col))
}
