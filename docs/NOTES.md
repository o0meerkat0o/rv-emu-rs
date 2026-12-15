# Notes

Things I run into while learning Rust through this project.

## 2026-12-14

- Used `cargo init`. Edition is 2024. Still getting used to how `main.rs` and
  modules relate; `mod foo;` in main pulls in `foo.rs`.
- Plan: write it the straightforward way first (u32 everywhere, big `match`
  statements) and only then look at making it more idiomatic.

## 2026-12-14 (later)

- First real code: `Cpu` with `regs: [u32; 32]`. Arrays have a fixed size known
  at compile time, which is different from Python lists. Indexing past the end
  panics instead of silently doing something weird, so I wrote a test for it.
- `&self` vs `&mut self`: reading a register only needs `&self`, writing needs
  `&mut self`. The compiler wouldn't let me forget that.
