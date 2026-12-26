# rv-emu-rs

A RISC-V (RV32I) emulator written in Rust. I already wrote a simulator in Python
([rv32-sim](https://github.com/o0meerkat0o/rv32-sim))
This is a learning project. I'll clean early code up as I learn more idiomatic ways to do things. What I figure
out along the way goes in [docs/NOTES.md](docs/NOTES.md).

## Status

Just started. See [ROADMAP.md](ROADMAP.md).

## Running

```
cargo run -- program.bin   # raw little-endian RV32I words, loaded at address 0
cargo test
```
