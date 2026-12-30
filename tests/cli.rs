use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("lsr-{name}-{}", std::process::id()));
        fs::create_dir_all(&path).expect("dir");
        Self(path)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).expect("cleanup");
    }
}

fn run(
    dir: &Path,
    args: &[&str],
) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lsr"))
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run lsr")
}

fn text(
    dir: &Path,
    args: &[&str],
) -> String {
    let out = run(dir, args);
    assert!(out.status.success(), "{args:?}: {out:?}");
    String::from_utf8(out.stdout).expect("utf-8")
}

#[test]
fn sorts_naturally_with_directories_first_and_hides_dotfiles() {
    let dir = Dir::new("sort");
    fs::create_dir(dir.0.join("zdir")).expect("dir");
    for name in ["a10", "A2", "a1", ".hidden"] {
        fs::write(dir.0.join(name), b"").expect("file");
    }
    assert_eq!(text(&dir.0, &[]), "zdir\r\na1\r\nA2\r\na10\r\n");
    assert_eq!(text(&dir.0, &["-r"]), "a10\r\nA2\r\na1\r\nzdir\r\n");
    assert_eq!(
        text(&dir.0, &["-a"]),
        ".\r\n..\r\nzdir\r\n.hidden\r\na1\r\nA2\r\na10\r\n"
    );
    assert_eq!(text(&dir.0, &["-C"]), "zdir  a1  A2  a10\r\n");
    assert_eq!(text(&dir.0, &[".hidden"]), ".hidden\r\n");
}

#[test]
fn every_entry_gets_its_own_metadata_past_the_ring_size() {
    let dir = Dir::new("meta");
    let modes = [0o644, 0o600, 0o755, 0o400];
    for i in 0..1000usize {
        let path = dir.0.join(format!("f{i}"));
        fs::write(&path, vec![0u8; i]).expect("file");
        fs::set_permissions(&path, fs::Permissions::from_mode(modes[i % 4])).expect("mode");
    }
    let out = text(&dir.0, &["-l"]);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 1000);
    for (i, line) in lines.iter().enumerate() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let want = ["-rw-r--r--", "-rw-------", "-rwxr-xr-x", "-r--------"][i % 4];
        assert_eq!(fields[0], want, "{line}");
        assert_eq!(fields[3..5], [i.to_string().as_str(), "B"], "{line}");
        assert_eq!(*fields.last().expect("name"), format!("f{i}"));
    }
}

#[test]
fn links_show_the_target_and_mark_a_broken_one() {
    let dir = Dir::new("links");
    fs::write(dir.0.join("file"), b"12345").expect("file");
    symlink("file", dir.0.join("good")).expect("link");
    symlink("nowhere", dir.0.join("bad")).expect("link");
    let out = text(&dir.0, &["-l", "--color=always"]);
    assert!(
        out.contains("\x1b[1m\x1b[36mfile\x1b[m") && out.contains("\x1b[1m\x1b[31mnowhere\x1b[m"),
        "{out}"
    );
}

#[test]
fn newest_first_also_inside_a_tree() {
    let dir = Dir::new("time");
    fs::create_dir(dir.0.join("sub")).expect("dir");
    for (name, day) in [("sub/a", 1), ("sub/b", 3), ("sub/c", 2)] {
        let file = fs::File::create(dir.0.join(name)).expect("file");
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(day * 86400);
        file.set_modified(time).expect("mtime");
    }
    assert_eq!(text(&dir.0, &["-t", "sub"]), "b\r\nc\r\na\r\n");
    let tree = text(&dir.0, &["-t", "--tree", "sub"]);
    assert_eq!(tree, "sub\n├── b\r\n├── c\r\n└── a\r\n");
    let nested = text(&dir.0, &["--tree"]);
    assert!(nested.ends_with("└── sub\r\n    ├── a\r\n    ├── b\r\n    └── c\r\n"));
    assert!(text(&dir.0, &["--tree=0"]).ends_with("└── sub\r\n"));
}

#[test]
fn a_bad_path_is_reported_and_the_rest_is_printed() {
    let dir = Dir::new("bad");
    fs::write(dir.0.join("file"), b"").expect("file");
    let out = run(&dir.0, &["none", "file"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(out.stdout, b"file:\r\nfile\r\n");
    assert_eq!(
        out.stderr,
        b"cannot access 'none': No such file or directory\n"
    );
    assert_eq!(run(&dir.0, &["-z"]).status.code(), Some(1));
}

#[test]
fn hyperlinks_carry_the_real_path() {
    let dir = Dir::new("href");
    fs::write(dir.0.join("file"), b"").expect("file");
    let real = fs::canonicalize(&dir.0).expect("path");
    let want = format!(
        "\x1b]8;;file://{}/file\x1b\\file\x1b]8;;\x1b\\\r\n",
        real.display()
    );
    assert_eq!(text(&dir.0, &["--hyperlinks=always"]), want);
}

#[test]
fn local_time_follows_the_zone() {
    let dir = Dir::new("zone");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("after 1970")
        .as_secs();
    let hour_ago = now / 3600 * 3600 - 3600;
    for (name, seconds) in [
        ("a", 1_710_054_000 - 1),
        ("b", 1_710_054_000),
        ("c", 1_709_269_199),
        ("d", hour_ago),
    ] {
        let file = fs::File::create(dir.0.join(name)).expect("file");
        let time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
        file.set_modified(time).expect("mtime");
    }
    let out = Command::new(env!("CARGO_BIN_EXE_lsr"))
        .env("TZ", "XXX-3:30")
        .arg("-l")
        .arg(&dir.0)
        .output()
        .expect("run lsr");
    let out = String::from_utf8(out.stdout).expect("utf-8");
    let dates: Vec<&str> = out
        .lines()
        .map(|l| l.split_once("B ").expect("size").1)
        .collect();
    assert_eq!(
        dates[..3],
        ["10 Mar  2024 a", "10 Mar  2024 b", " 1 Mar  2024 c"]
    );
    let minutes = (hour_ago + 3 * 3600 + 1800) % 86400 / 60;
    let want = format!("{:>2}:{:02} d", minutes / 60, minutes % 60);
    assert!(dates[3].ends_with(&want), "{} is not {want}", dates[3]);
}

#[test]
fn mode_letters_are_colored_only_when_asked() {
    use std::os::unix::fs::PermissionsExt;

    let dir = Dir::new("mode");
    fs::create_dir(dir.0.join("d")).expect("directory");
    fs::write(dir.0.join("f"), "").expect("file");
    for (name, mode) in [("d", 0o755), ("f", 0o640)] {
        let mode = fs::Permissions::from_mode(mode);
        fs::set_permissions(dir.0.join(name), mode).expect("mode");
    }
    let plain = text(&dir.0, &["-l", "--color=never"]);
    assert!(plain.starts_with("drwxr-xr-x "), "{plain}");
    assert!(!plain.contains('\x1b'), "{plain}");
    let colored = text(&dir.0, &["-l", "--color=always"]);
    let (r, w, x, no) = ("\x1b[33mr", "\x1b[31mw", "\x1b[32mx", "\x1b[90m-");
    let directory = format!("\x1b[1m\x1b[34md\x1b[m{r}{w}{x}{r}{no}{x}{r}{no}{x}\x1b[m ");
    let file = format!("{no}\x1b[m{r}{w}{no}{r}{no}----\x1b[m ");
    assert!(colored.contains(&directory), "{colored:?}");
    assert!(colored.contains(&file), "{colored:?}");
}
