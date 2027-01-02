use std::fmt;

#[derive(Debug, PartialEq)]
pub enum EmuError {
    MisalignedPc(u32),
    UnknownOpcode { opcode: u32, pc: u32 },
    BadFunct3 { kind: &'static str, funct3: u32 },
    UnsupportedEcall(u32),
    NotEcallOrEbreak(u32),
    AlreadyHalted,
    OutOfBounds(u32),
}

impl fmt::Display for EmuError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            EmuError::MisalignedPc(pc) => write!(f, "misaligned pc {:#x}", pc),
            EmuError::UnknownOpcode { opcode, pc } => {
                write!(f, "unknown opcode {:#x} at pc {:#x}", opcode, pc)
            }
            EmuError::BadFunct3 { kind, funct3 } => {
                write!(f, "bad {} funct3 {}", kind, funct3)
            }
            EmuError::UnsupportedEcall(num) => write!(f, "unsupported ecall {}", num),
            EmuError::NotEcallOrEbreak(inst) => {
                write!(f, "not ecall or ebreak: {:#x}", inst)
            }
            EmuError::AlreadyHalted => write!(f, "cpu is already halted"),
            EmuError::OutOfBounds(addr) => write!(f, "address {:#x} is outside memory", addr),
        }
    }
}
