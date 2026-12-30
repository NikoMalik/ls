# lsr

`ls(1)` but with io_uring,written in Rust,inspired by [lsr](https://github.com/rockorager/lsr)

needs Linux 6.1 or newer

## Install

the binary is static,glibc is linked in

with nix

```fish
nix run github:NikoMalik/ls -- -la
nix profile install github:NikoMalik/ls
```

or from a clone,the binary is in `result/bin/lsr`

```fish
nix build
```

with cargo,needs the static glibc (`libc.a`)

```fish
cargo install --path .
mkdir -p ~/.local/share/man/man1
scdoc < docs/lsr.1.scd > ~/.local/share/man/man1/lsr.1
```

## Usage

```
lsr [options] [path...]
```

all options are in `lsr --help`

## Benchmarks

median time in ms from [hyperfine](https://github.com/sharkdp/hyperfine),less is better,files are in the page cache,output goes to `/dev/null`

`-la`

| | 10 files | 1000 files | 10000 files | syscalls on 1000 files |
|---|---|---|---|---|
| **lsr** | **0.36** | **1.80** | **13.8** | **90** |
| busybox 1.37.0 | 0.58 | 3.78 | 32.9 | 2107 |
| GNU coreutils 9.12 | 0.82 | 3.65 | 28.8 | 2176 |
| toybox 0.8.15 | 0.73 | 8.27 | 75.8 | 8295 |
| uutils (rust coreutils) 0.12.0 | 2.22 | 5.40 | 35.8 | 3294 |
| eza 0.23.5 | 2.71 | 6.88 | 41.1 | 5186 |
| lsd 1.2.0 | 2.31 | 13.4 | 110 | 5327 |

`-1`

| | 10 files | 1000 files | 10000 files | syscalls on 1000 files |
|---|---|---|---|---|
| **lsr** | **0.26** | **0.54** | **3.14** | **50** |
| busybox 1.37.0 | 0.52 | 1.71 | 13.7 | 1070 |
| GNU coreutils 9.12 | 0.68 | 1.28 | 5.29 | 109 |
| toybox 0.8.15 | 0.56 | 1.83 | 14.5 | 1219 |
| uutils (rust coreutils) 0.12.0 | 1.39 | 2.32 | 9.81 | 128 |
| eza 0.23.5 | 1.93 | 4.58 | 26.0 | 2265 |
| lsd 1.2.0 | 2.22 | 8.99 | 69.4 | 5271 |

size and peak memory (RSS) in MiB

| | binary | shared libs it loads | `-la`,10 files | `-la`,1000 files | `-la`,10000 files |
|---|---|---|---|---|---|
| **lsr** | 1.20 | **0** | **1.2** | **1.7** | **2.6** |
| busybox 1.37.0 * | 1.18 | 4.2 | 3.5 | 3.7 | 5.4 |
| GNU coreutils 9.12 * | 1.63 | 3.7 | 4.7 | 5.1 | 7.1 |
| toybox 0.8.15 * | **0.47** | 4.3 | 4.0 | 4.2 | 6.3 |
| uutils (rust coreutils) 0.12.0 * | 13.6 | 4.3 | 10.4 | 10.7 | 14.9 |
| eza 0.23.5 | 2.12 | 16.0 | 8.8 | 10.1 | 26.9 |
| lsd 1.2.0 | 3.15 | 14.7 | 7.9 | 8.6 | 18.2 |

\* one binary with many tools inside,not only `ls`

to check it yourself

```fish
mkdir /tmp/b; and touch /tmp/b/file(seq 1000)
hyperfine -N 'lsr -la /tmp/b' 'ls -la /tmp/b' 'eza -la /tmp/b' 'lsd -la /tmp/b'
```

## License

Apache-2.0
