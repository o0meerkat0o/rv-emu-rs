# Roadmap

- [x] cargo project, README, notes file
- [x] CPU struct with 32 registers and a pc (x0 always reads 0)
- [x] Memory: byte array with little-endian load/store of 8/16/32 bits
- [ ] Decode: split an instruction word into opcode, rd, rs1, rs2, funct3, funct7
- [ ] Immediate decoding for I, S, B, U, J formats (sign extension)
- [ ] Execute ALU ops (add, sub, and, or, xor, shifts, slt, sltu) and OP-IMM
- [ ] Loads and stores (lb, lh, lw, lbu, lhu, sb, sh, sw)
- [ ] Branches, jal, jalr, lui, auipc
- [ ] ecall / ebreak so a program can exit
- [ ] Load a raw .bin file from the command line
- [ ] Replace the big match statements with enums for decoded instructions
- [ ] Proper error type instead of panics (Result and ?)
- [ ] Run the riscv-tests rv32ui suite
- [ ] Small assembler for writing test programs
- [ ] Compare behavior against rv32-sim on the same programs
