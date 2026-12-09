use std::io::{Error, ErrorKind, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operand {
    Scalar(u8),
    Vector(u8),
    Immediate(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instruction {
    CompareEqual { lhs: Operand, rhs: Operand },
    ConditionalBranch { target: usize, when: bool },
    Branch { target: usize },
    FloatAdd { dst: u8, lhs: Operand, rhs: u8 },
    FloatMul { dst: u8, lhs: Operand, rhs: u8 },
    ScalarMove { dst: u8, src: Operand },
    Move { dst: u8, src: Operand },
    Add { dst: u8, lhs: Operand, rhs: u8 },
    Xor { dst: u8, lhs: Operand, rhs: u8 },
    End,
}

fn invalid(message: &str) -> Error {
    Error::new(ErrorKind::InvalidData, message)
}

fn source_operand<'a>(
    source: u32,
    words: &mut impl Iterator<Item = (usize, &'a [u8; 4])>,
) -> Result<Operand> {
    match source {
        0..=105 => Ok(Operand::Scalar(source as u8)),
        128..=192 => Ok(Operand::Immediate(source - 128)),
        193..=208 => Ok(Operand::Immediate((192i32 - source as i32) as u32)),
        240 => Ok(Operand::Immediate(0x3f00_0000)),
        241 => Ok(Operand::Immediate(0xbf00_0000)),
        242 => Ok(Operand::Immediate(0x3f80_0000)),
        243 => Ok(Operand::Immediate(0xbf80_0000)),
        244 => Ok(Operand::Immediate(0x4000_0000)),
        245 => Ok(Operand::Immediate(0xc000_0000)),
        246 => Ok(Operand::Immediate(0x4080_0000)),
        247 => Ok(Operand::Immediate(0xc080_0000)),
        248 => Ok(Operand::Immediate(0x3e22_f983)),
        255 => {
            let (_, bytes) = words
                .next()
                .ok_or_else(|| invalid("Missing literal operand"))?;

            Ok(Operand::Immediate(u32::from_le_bytes(*bytes)))
        }
        256..=511 => Ok(Operand::Vector((source - 256) as u8)),
        _ => Err(invalid("Unsupported source operand")),
    }
}

pub fn decode(code: &[u8]) -> Result<Vec<Instruction>> {
    if code.is_empty() || !code.len().is_multiple_of(4) {
        return Err(invalid("Invalid instruction stream length"));
    }

    let mut instructions = Vec::new();
    let mut offsets = Vec::new();

    let mut words = code.as_chunks::<4>().0.iter().enumerate();

    while let Some((index, bytes)) = words.next() {
        let word = u32::from_le_bytes(*bytes);

        offsets.push(index);

        let instruction = if word == 0xbf81_0000 {
            if (index + 1) * 4 != code.len() {
                return Err(invalid("Unexpected data after program termination"));
            }

            Instruction::End
        } else if matches!(word >> 16, 0xbf82 | 0xbf84 | 0xbf85) {
            let displacement = word as i16;

            if displacement < 0 {
                return Err(invalid("Unsupported backward branch"));
            }

            let target = index
                .checked_add(1 + displacement as usize)
                .ok_or_else(|| invalid("Branch target overflow"))?;

            match word >> 16 {
                0xbf82 => Instruction::Branch { target },
                0xbf84 => Instruction::ConditionalBranch {
                    target,
                    when: false,
                },
                0xbf85 => Instruction::ConditionalBranch { target, when: true },
                _ => unreachable!(),
            }
        } else if word & 0xff80_0000 == 0xbf00_0000 {
            let opcode = (word >> 16) & 0x7f;

            if opcode != 6 {
                return Err(invalid("Unsupported SOPC instruction"));
            }

            let lhs = source_operand(word & 0xff, &mut words)?;

            let rhs = if word & 0xffff == 0xffff {
                lhs
            } else {
                source_operand((word >> 8) & 0xff, &mut words)?
            };

            Instruction::CompareEqual { lhs, rhs }
        } else if word & 0xff80_0000 == 0xbe80_0000 {
            let opcode = (word >> 8) & 0xff;
            let dst = ((word >> 16) & 0x7f) as u8;

            if opcode != 3 {
                return Err(invalid("Unsupported SOP1 instruction"));
            }

            if dst > 105 {
                return Err(invalid("Unsupported scalar destination"));
            }

            Instruction::ScalarMove {
                dst,
                src: source_operand(word & 0xff, &mut words)?,
            }
        } else if word & 0xfe00_0000 == 0x7e00_0000 {
            let opcode = (word >> 9) & 0xff;

            if opcode != 1 {
                return Err(invalid("Unsupported VOP1 instruction"));
            }

            Instruction::Move {
                dst: ((word >> 17) & 0xff) as u8,
                src: source_operand(word & 0x1ff, &mut words)?,
            }
        } else if word & 0x8000_0000 == 0 {
            let opcode = (word >> 25) & 0x3f;
            let dst = ((word >> 17) & 0xff) as u8;
            let lhs = source_operand(word & 0x1ff, &mut words)?;
            let rhs = ((word >> 9) & 0xff) as u8;

            match opcode {
                3 => Instruction::FloatAdd { dst, lhs, rhs },
                8 => Instruction::FloatMul { dst, lhs, rhs },
                37 => Instruction::Add { dst, lhs, rhs },
                29 => Instruction::Xor { dst, lhs, rhs },
                _ => return Err(invalid("Unsupported VOP2 instruction")),
            }
        } else {
            return Err(Error::new(
                ErrorKind::InvalidData,
                format!("Unsupported instruction 0x{word:08x} at byte {}", index * 4),
            ));
        };

        instructions.push(instruction);
    }

    if instructions.last() != Some(&Instruction::End) {
        return Err(invalid("Missing program termination"));
    }

    for instruction in &mut instructions {
        if let Instruction::Branch { target } | Instruction::ConditionalBranch { target, .. } =
            instruction
        {
            *target = offsets
                .binary_search(target)
                .map_err(|_| invalid("Invalid branch destination"))?;
        }
    }

    Ok(instructions)
}
