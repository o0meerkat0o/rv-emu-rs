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

## 2026-12-16

- Added `Memory` as a `Vec<u8>`. Addresses are `u32` but indexing needs
  `usize`, so every access starts with `addr as usize`. That cast is fine here
  (it only widens), but it made me notice that `as` never complains about
  anything, so I'll be careful with it when I get to sign extension.
- Bytes are `u8`, so building a 16 bit value needs `as u16` before shifting.
  Shifting the `u8` directly by 8 overflows and the compiler rejected it.
- Out of range loads just panic from the slice index for now. Turning that
  into a proper error is further down the roadmap.

## 2026-12-17

- Wrote the field extraction for instruction words in `decode.rs`. The register
  numbers come back as `usize` because they index the `regs` array, while
  funct3/funct7 stay `u32`. That means an `as usize` after masking, and I
  made sure the mask comes first so the cast can't lose anything.
- `funct7` is just `inst >> 25` with no mask. That works because `inst` is
  `u32`, so the shift is logical and the top bit isn't smeared. If I had used
  `i32` it would sign extend. Added a test with `0xffff_ffff` to pin this down.
