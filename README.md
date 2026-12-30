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

## License

Apache-2.0
