use std::{
    fmt::Write,
    io::{Error, ErrorKind, Result},
};

use super::{Instruction, Operand, decode};

fn require_register(registers: &[bool; 256], index: u8) -> Result<()> {
    if !registers[usize::from(index)] {
        return Err(Error::new(
            ErrorKind::InvalidData,
            format!("Read from uninitialized register v{index}"),
        ));
    }

    Ok(())
}

fn operand_expression(
    registers: &[bool; 256],
    scalars: &[Option<u32>; 106],
    operand: Operand,
) -> Result<String> {
    match operand {
        Operand::Scalar(index) => {
            if !scalars.get(usize::from(index)).is_some_and(Option::is_some) {
                return Err(Error::new(
                    ErrorKind::InvalidData,
                    format!("Read from uninitialized scalar register s{index}"),
                ));
            }

            Ok(format!("s{index}"))
        }
        Operand::Vector(index) => {
            require_register(registers, index)?;
            Ok(format!("v{index}"))
        }
        Operand::Immediate(value) => Ok(format!("0x{value:08x}u")),
    }
}

fn scalar_value(values: &[Option<u32>; 106], operand: Operand) -> Result<u32> {
    match operand {
        Operand::Immediate(value) => Ok(value),
        Operand::Scalar(index) => values
            .get(usize::from(index))
            .copied()
            .flatten()
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::InvalidData,
                    format!("Uninitialized scalar register s{index}"),
                )
            }),
        Operand::Vector(_) => Err(Error::new(
            ErrorKind::InvalidData,
            "Vector operand in scalar instruction",
        )),
    }
}

pub fn translate(code: &[u8], output: u8) -> Result<String> {
    let instructions = decode(code)?;
    let mut registers = [false; 256];
    let mut scalars = [None; 106];
    let mut scc = None;

    registers[0] = true;
    registers[1] = true;

    let mut hlsl = String::from("uint nativ_rdna(uint v0, uint v1)\n{\n");

    let mut next = 0;

    for (index, instruction) in instructions.into_iter().enumerate() {
        if index < next {
            continue;
        }
        let (dst, expression) = match instruction {
            Instruction::ScalarMove { dst, src } => {
                let expression = operand_expression(&registers, &scalars, src)?;

                let value = scalar_value(&scalars, src)?;
                let slot = &mut scalars[usize::from(dst)];
                let declaration = if slot.is_some() { "" } else { "uint " };

                writeln!(hlsl, "    {declaration}s{dst} = {expression};").unwrap();

                *slot = Some(value);

                continue;
            }
            Instruction::Move { dst, src } => {
                let src = operand_expression(&registers, &scalars, src)?;
                (dst, src)
            }
            Instruction::Add { dst, lhs, rhs } => {
                let lhs = operand_expression(&registers, &scalars, lhs)?;
                require_register(&registers, rhs)?;
                (dst, format!("{lhs} + v{rhs}"))
            }
            Instruction::Xor { dst, lhs, rhs } => {
                let lhs = operand_expression(&registers, &scalars, lhs)?;
                require_register(&registers, rhs)?;
                (dst, format!("{lhs} ^ v{rhs}"))
            }
            Instruction::FloatAdd { dst, lhs, rhs } | Instruction::FloatMul { dst, lhs, rhs } => {
                let lhs = operand_expression(&registers, &scalars, lhs)?;

                require_register(&registers, rhs)?;

                let operator = if matches!(instruction, Instruction::FloatAdd { .. }) {
                    "+"
                } else {
                    "*"
                };

                writeln!(
                    hlsl,
                    "    precise float fp{index} = asfloat({lhs}) {operator} asfloat(v{rhs});"
                )
                .unwrap();

                (dst, format!("asuint(fp{index})"))
            }
            Instruction::CompareEqual { lhs, rhs } => {
                scc = Some(scalar_value(&scalars, lhs)? == scalar_value(&scalars, rhs)?);

                continue;
            }
            Instruction::ConditionalBranch { target, when } => {
                let condition = scc.ok_or_else(|| {
                    Error::new(
                        ErrorKind::InvalidData,
                        "Uninitialized scalar condition code",
                    )
                })?;

                if condition == when {
                    next = target;
                }

                continue;
            }
            Instruction::Branch { target } => {
                next = target;
                continue;
            }
            Instruction::End => break,
        };

        let initialized = &mut registers[usize::from(dst)];

        let declaration = if *initialized { "" } else { "uint " };

        writeln!(hlsl, "    {declaration}v{dst} = {expression};").unwrap();

        *initialized = true;
    }

    require_register(&registers, output)?;

    writeln!(hlsl, "    return v{output};\n}}").unwrap();

    Ok(hlsl)
}
