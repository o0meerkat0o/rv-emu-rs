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

## 2026-12-19

- Immediates for the five formats are in `decode.rs`, returned as `i32`. For
  sign extension I cast the instruction to `i32` first and then use `>>`,
  because on a signed type the shift copies the top bit. For the B and J
  formats the sign bit is shifted down with `(inst as i32) >> 31`, which gives
  all ones or all zeros, and that gets shifted back up into place.
- My first `imm_i(LW)` test failed because I wrote 16 instead of 8 for
  `lw x10, 8(x2)`. The code was right, the expected value was wrong. Checking
  encodings by hand is slow, so I used words I could check against the spec.

## 2026-12-20

- Added `exec_alu` for the OP and OP-IMM instructions. In Rust `a << 32` on a
  u32 panics in debug builds (shift overflow), so I mask the shift amount with
  `& 0x1f` first. That is also what the spec says the hardware does.
- For sra I cast to `i32` before `>>` and cast back, same trick as the
  immediates. `add`/`sub` use `wrapping_add`/`wrapping_sub` because plain `+`
  would panic on overflow in debug.
- One of my tests failed again because of my own expected value: I wrote
  `slti x, 0, -1` as giving 1, but 0 is not less than -1. Swapped the operands.

## 2026-12-21

- Added `exec_load` and `exec_store` in `cpu.rs`. For lb and lh the sign
  extension needs two casts: `mem.load8(addr) as i8 as i32 as u32`. If I go
  straight from `u8` to `u32` the cast zero extends, which is what lbu wants
  but not lb. The `as i8` step is what reinterprets the top bit as a sign.
- The address is `base.wrapping_add(imm as u32)`. With a plain `+` a negative
  offset would panic in debug builds, since `imm as u32` is a huge number.
- `exec_load` takes `&Memory` and `exec_store` takes `&mut Memory`, so the
  compiler checks that loads can't change memory. Misaligned accesses just
  work for now because memory is a byte array. Out of range addresses still
  panic from the slice index.

## 2026-12-23

- Added branches, jal, jalr, lui and auipc. The branch compares were the
  first place I had to pick signed or unsigned on purpose: blt/bge cast both
  sides to `i32`, bltu/bgeu compare the `u32`s directly. A test with
  0xffffffff vs 1 shows the difference.
- For jalr I had to read rs1 into a local before writing rd. When rd and rs1
  are the same register (`jalr x1, 0(x1)`) writing first would jump to the
  link address instead. I also compute the target as `& !1`, which clears the
  low bit, and `!` on an integer is bitwise not in Rust, not a boolean not.
- Jump targets use `wrapping_add` with `imm as u32`, so a negative offset
  from pc 0 wraps instead of panicking in debug.

## 2026-12-23 (later)

- Added ecall and ebreak as `exec_system`. The exit code is an `Option<u32>`
  because ebreak halts without one, and I didn't want to pick a fake number
  like 0 for it. The tests compare against `Some(7)` and `None`, which works
  because `Option<u32>` implements `PartialEq` and `Debug`.
- I match on the whole instruction word (`0x00000073`, `0x00100073`) instead of
  pulling out fields, so any other SYSTEM word (nonzero rd, CSR ops) falls into
  the `_ => panic!` arm. The compiler made me add that arm anyway since a match
  on a `u32` has to cover every value.

## 2026-12-25

- Added `Cpu::step` and `Cpu::run` so a raw .bin can actually execute, and
  `Memory::load_bytes` to copy the file in. `load_bytes` takes `&[u8]` and
  uses `copy_from_slice`, which panics if the two slices differ in length,
  so I slice the destination to exactly `data.len()` first. I also check the
  end against the memory size myself so the message says what went wrong.
- `step` has to pass `mem` to the load and store helpers. It takes
  `&mut Memory`, and I can still hand it to `exec_load` as `&Memory` because a
  mutable reference reborrows as a shared one for the call.
- The binary needed `size()` again because rustc warned it was unused after I
  deleted the old demo code in main, so main now checks the file fits.

## 2026-12-26

- Started on the enums item with just loads and stores. `LoadOp` and
  `StoreOp` come from `from_funct3`, which returns `Option` because some
  funct3 values are not instructions. In `exec_load` I still panic on `None`,
  but now the `match op` on the enum has no catch-all arm, so if I add a
  variant later the compiler tells me every place that needs updating.
- Added `#[derive(Debug, PartialEq)]` because `assert_eq!` needs both to
  compare and print `Option<LoadOp>`.

## 2026-12-28

- Branches got the same treatment as loads: a `BranchOp` enum with
  `from_funct3`. This time I also put the comparison on the enum as
  `taken(self, a, b)`, so the signed/unsigned difference lives in one `match`.
  `Blt` and `Bge` cast to `i32` with `as` before comparing; the bits don't
  change, only how `<` reads them, which the `0xFFFFFFFF` vs `1` test shows.
- funct3 2 and 3 are not branches, so `from_funct3` gives `None` for them and
  `exec_branch` still panics there. `taken` takes `self` by value, which is
  fine because I derived `Copy` on the enum.

## 2026-12-28 (later)

- Finished the enums item with the ALU ops. `AluOp::from_funct3(f3, alt)`
  returns a plain `AluOp`, not an `Option`, because every 3-bit funct3 is a
  valid ALU op. I still need a `_ => panic!` arm though: funct3 is a `u32` so
  rustc can't know it is only 3 bits wide.
- The old code picked sub with `opcode == 0x33 && alt`. When I moved it I
  nearly broke `addi` with an immediate like 0x400, since those bits look like
  funct7 = 0x20. Added a test for it.
- `(a as i32) < (b as i32)` is a `bool`, and `as u32` on a bool gives 0 or 1,
  so slt got shorter.

## 2026-12-29

- Started the error type item, not finished. Added `EmuError` in `src/error.rs`
  and changed `step`, `run` and the load/store/branch execs to return
  `Result`. `step` uses `?` on those three, so a bad funct3 now travels up to
  `main` instead of killing the program with a panic.
- `?` only works if the function returns a `Result` with a compatible error
  type, so I had to change `step` and `run` first. The compiler also warned
  about unused `Result`s until I added `.unwrap()` in the tests (and
  `assert_eq!` against `Err(...)` in the new ones). `EmuError` needs
  `PartialEq` for that comparison.
- The rest (alu, jal, jalr, system, memory bounds) still panic. I left them
  alone on purpose so this stays one small step, and the roadmap box stays
  unchecked.

## 2026-12-30

- Moved `exec_system` over to `Result`. The three panics (already halted,
  ecall with a7 other than 93, not an exact ecall/ebreak word) are now
  `AlreadyHalted`, `UnsupportedEcall(u32)` and `NotEcallOrEbreak(u32)`.
- Once `step` had a `?` on it the `match` arms all had type `()` again, which
  is why I had to put `?` on that arm and not just call it. Forgetting it gives
  an "unused Result" warning, not an error, so I checked `cargo build` for
  warnings by hand.
- The old `#[should_panic]` tests became `assert_eq!(.., Err(..))`, which
  also lets me check that a failed ecall leaves `halted` false. Still panicking:
  alu, jal, jalr, upper and the memory bounds checks.

## 2027-01-01

- Memory loads and stores now return `Result` too. There is a new
  `EmuError::OutOfBounds(addr)`, and every access goes through one private
  `check(addr, len)` that compares `addr + len` with the length of the Vec.
  `step` uses `?` on the instruction fetch, and the load/store execs use it on
  each access.
- The check happens before anything is written, so a `sw` that hangs over the
  end of memory leaves the bytes before the edge alone. I added a test for that
  because with the old indexing code it would have written two bytes and then
  panicked on the third.
- `addr as usize` is fine here because usize is 64 bits on this machine, so
  `addr + len` can't overflow for a u32 address. It would not be safe on a
  32-bit target, so I'll keep that in mind if this ever gets built for one.
- Still panicking: alu, jal, jalr, upper and `load_bytes`, so the roadmap box
  stays unchecked.
