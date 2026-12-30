use crate::listing::{Entry, Kind};
use crate::perfect_map::perfect_map;
use crate::style::{BLUE, CYAN, FG, GREEN, PURPLE, YELLOW};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Icon {
    pub glyph: &'static str,
    pub color: &'static str,
}

const fn icon(
    glyph: &'static str,
    color: &'static str,
) -> Icon {
    Icon { glyph, color }
}

const DIRECTORY: Icon = icon("󰉋", BLUE);
const DOT_GIT: Icon = icon("", BLUE);
const DOT_GITHUB: Icon = icon("", BLUE);
const DRIVE: Icon = icon("󰋊", BLUE);
const FILE: Icon = icon("󰈤", FG);
const PIPE: Icon = icon("󰟥", FG);
const SYMLINK: Icon = icon("", FG);
const SYMLINK_DIR: Icon = icon("", BLUE);
const EXECUTABLE: Icon = icon("", GREEN);
const IMAGE: Icon = icon("", YELLOW);
const VIDEO: Icon = icon("󰸬", YELLOW);
const CSS: Icon = icon("", "\x1b[38:2:50:167:220m");
const GO: Icon = icon("󰟓", BLUE);
const HTML: Icon = icon("", "\x1b[38:2:229:76:33m");
const JAVASCRIPT: Icon = icon("", "\x1b[38:2:233:212:77m");
const JSON: Icon = icon("", BLUE);
const LUA: Icon = icon("󰢱", BLUE);
const MARKDOWN: Icon = icon("", "");
const NIX: Icon = icon("󱄅", "\x1b[38:2:127:185:228m");
const PYTHON: Icon = icon("", YELLOW);
const RUST: Icon = icon("", "");
const GIT: Icon = icon("󰊢", FG);
const TYPESCRIPT: Icon = icon("", BLUE);
const ZIG: Icon = icon("", "\x1b[38:2:247:164:29m");
const CMAKE: Icon = icon("", "\x1b[38;2;33;153;72m");
const YAML: Icon = icon("", "\x1b[38;2;204;25;31m");
const MAKEFILE: Icon = icon("", "\x1b[38;2;227;121;51m");
const JAVA: Icon = icon("", "\x1b[38;2;0;115;150m");
const SQL: Icon = icon("", "\x1b[38;2;229;101;54m");
const GENTOO: Icon = icon("", FG);
const DOCKER: Icon = icon("", BLUE);
const C: Icon = icon("", "\x1b[38;2;127;139;153m");
const C_H: Icon = icon("", "");
const CPP_H: Icon = icon("", "");
const CPP: Icon = icon("", "\x1b[38;2;127;139;153m");
const C_SHARP: Icon = icon("󰌛", "\x1b[38;2;0;89;159m");
const LINUX: Icon = icon("", "\x1b[38;2;127;139;153m");
const MAC: Icon = icon("", "\x1b[38;2;255;255;255m");
const CLANGD: Icon = icon("󱁻", FG);
const CONFIG: Icon = icon("", BLUE);
const HOME: Icon = icon("󱂵", BLUE);
const SRC: Icon = icon("󰣞", BLUE);
const BUILD: Icon = icon("󱧼", BLUE);
const GITLAB_CI: Icon = icon("", FG);
const TODO: Icon = icon("", GREEN);
const FISH: Icon = icon("", CYAN);
const CODE_OF_CONDUCT: Icon = icon("", PURPLE);
const DOCUMENTS: Icon = icon("󰲂", BLUE);
const DOWNLOAD: Icon = icon("󰉍", BLUE);
const PKG: Icon = icon("", BLUE);
const INTERNAL: Icon = icon("󱇧", BLUE);

perfect_map! {
    static BY_NAME: Icon = [
        ("Documents", DOCUMENTS),
        ("grandle", JAVA),
        ("grandle.properties", JAVA),
        ("gradlew", JAVA),
        ("gradlew.bat", JAVA),
        ("Downloads", DOWNLOAD),
        ("flake.lock", NIX),
        ("go.mod", GO),
        ("go.sum", GO),
        ("go.work", GO),
        ("go.work.sum", GO),
        ("Makefile", MAKEFILE),
        ("makefile", MAKEFILE),
        ("build.gradle", JAVA),
        (".gitattributes", GIT),
        (".gitconfig", GIT),
        (".gitignore", GIT),
        (".gitmodules", GIT),
        (".gitignore_global", GIT),
        ("TODO", TODO),
        ("TODO.md", TODO),
        ("CMakeCache.txt", CMAKE),
        ("CMakeLists.txt", CMAKE),
        ("make.conf", GENTOO),
        ("package.accept_keywords", GENTOO),
        ("package.license", GENTOO),
        ("Dockerfile", DOCKER),
        ("dockerfile", DOCKER),
        ("CODE_OF_CONDUCT", CODE_OF_CONDUCT),
        ("CODE_OF_CONDUCT.md", CODE_OF_CONDUCT),
        ("compose.yaml", DOCKER),
        ("compose.yml", DOCKER),
        ("docker-compose.yaml", DOCKER),
        (".dockerignore", DOCKER),
        ("docker-compose.yml", DOCKER),
        (".CFUserTextEncoding", MAC),
        ("clang-tidy", CLANGD),
        ("clang-format", CLANGD),
        (".DS_Store", MAC),
        ("localized", MAC),
        (".gitlab-ci.yml", GITLAB_CI),
    ];
}

perfect_map! {
    static DIRECTORIES: Icon = [
        (".git", DOT_GIT),
        (".github", DOT_GITHUB),
        ("config", CONFIG),
        ("configs", CONFIG),
        ("etc", CONFIG),
        ("include", CONFIG),
        ("home", HOME),
        ("src", SRC),
        ("pkg", PKG),
        ("internal", INTERNAL),
        ("build", BUILD),
    ];
}

perfect_map! {
    static BY_EXTENSION: Icon = [
        ("cjs", JAVASCRIPT),
        ("cs", C_SHARP),
        ("c", C),
        ("h", C_H),
        ("h++", CPP_H),
        ("hpp", CPP_H),
        ("cpp", CPP),
        ("fish", FISH),
        ("cp", CPP),
        ("a", LINUX),
        ("so", LINUX),
        ("ko", LINUX),
        ("cxx", CPP),
        ("cc", CPP),
        ("java", JAVA),
        ("git", GIT),
        ("ebuild", GENTOO),
        ("sql", SQL),
        ("yaml", YAML),
        ("yml", YAML),
        ("css", CSS),
        ("drv", NIX),
        ("go", GO),
        ("html", HTML),
        ("cmake", CMAKE),
        ("gif", IMAGE),
        ("jpeg", IMAGE),
        ("jpg", IMAGE),
        ("js", JAVASCRIPT),
        ("jsx", JAVASCRIPT),
        ("json", JSON),
        ("lua", LUA),
        ("md", MARKDOWN),
        ("mjs", JAVASCRIPT),
        ("mkv", VIDEO),
        ("mp4", VIDEO),
        ("nar", NIX),
        ("nix", NIX),
        ("png", IMAGE),
        ("py", PYTHON),
        ("rs", RUST),
        ("ts", TYPESCRIPT),
        ("tsx", TYPESCRIPT),
        ("webp", IMAGE),
        ("zig", ZIG),
        ("zon", ZIG),
    ];
}

impl Icon {
    pub fn of(entry: &Entry<'_>) -> Self {
        let name = entry.name.to_bytes();
        if let Some(icon) = BY_NAME.get(name) {
            return icon;
        }
        match entry.kind {
            Kind::Directory => DIRECTORIES.get(name).unwrap_or(DIRECTORY),
            Kind::Block | Kind::Character => DRIVE,
            Kind::Fifo | Kind::Socket => PIPE,
            Kind::Symlink if entry.meta.is_directory() => SYMLINK_DIR,
            Kind::Symlink => SYMLINK,
            Kind::File => match extension(name).and_then(|ext| BY_EXTENSION.get(ext)) {
                Some(icon) => icon,
                None if entry.meta.is_executable() => EXECUTABLE,
                None => FILE,
            },
            Kind::Unknown => FILE,
        }
    }
}

fn extension(name: &[u8]) -> Option<&[u8]> {
    match name.iter().rposition(|&b| b == b'.') {
        None | Some(0) => None,
        Some(dot) => name.get(dot + 1..),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_ignores_a_leading_dot() {
        assert_eq!(extension(b"a.tar.gz"), Some(&b"gz"[..]));
        assert_eq!(extension(b"a."), Some(&b""[..]));
        assert_eq!(extension(b".bashrc"), None);
        assert_eq!(extension(b"plain"), None);
    }
}
