use nativ::shader::{Instruction, Operand, decode, translate};

const PROGRAM: &[u8] = &[
    0x00, 0x03, 0x04, 0x7e, 0x00, 0x03, 0x04, 0x4a, 0x02, 0x03, 0x04, 0x3a, 0x00, 0x00, 0x81, 0xbf,
];

#[test]
fn decode_vector_arithmetic() {
    assert_eq!(
        decode(PROGRAM).unwrap(),
        [
            Instruction::Move {
                dst: 2,
                src: Operand::Vector(0)
            },
            Instruction::Add {
                dst: 2,
                lhs: Operand::Vector(0),
                rhs: 1
            },
            Instruction::Xor {
                dst: 2,
                lhs: Operand::Vector(2),
                rhs: 1
            },
            Instruction::End,
        ],
    );
}

#[test]
fn translate_vector_arithmetic() {
    let hlsl = translate(PROGRAM, 2).unwrap();

    assert_eq!(
        hlsl,
        concat!(
            "uint nativ_rdna(uint v0, uint v1)\n",
            "{\n",
            "    uint v2 = v0;\n",
            "    v2 = v0 + v1;\n",
            "    v2 = v2 ^ v1;\n",
            "    return v2;\n",
            "}\n",
        ),
    );

    println!("{hlsl}");
}

#[test]
fn reject_invalid_instruction_streams() {
    assert!(decode(&[]).is_err());
    assert!(decode(&PROGRAM[..3]).is_err());
    assert!(decode(&PROGRAM[..12]).is_err());
    assert!(decode(&[0xff; 4]).is_err());

    let mut trailing = PROGRAM.to_vec();
    trailing.extend_from_slice(&[0; 4]);

    assert!(decode(&trailing).is_err());
}

#[test]
fn reject_uninitialized_register() {
    assert!(translate(PROGRAM, 255).is_err());

    let code = [0x03, 0x03, 0x04, 0x7e, 0x00, 0x00, 0x81, 0xbf];

    assert!(translate(&code, 2).is_err());
}

#[test]
fn decode_inline_constants() {
    for (encoding, expected) in [
        (128u32, 0u32),
        (129, 1),
        (192, 64),
        (193, u32::MAX),
        (208, 0xffff_fff0),
    ] {
        let mut code = (0x7e04_0200u32 | encoding).to_le_bytes().to_vec();

        code.extend_from_slice(&0xbf81_0000u32.to_le_bytes());

        assert_eq!(
            decode(&code).unwrap(),
            [
                Instruction::Move {
                    dst: 2,
                    src: Operand::Immediate(expected),
                },
                Instruction::End,
            ],
        );
    }
}

#[test]
fn decode_literal_operand() {
    let code = [
        0xff, 0x02, 0x04, 0x7e, 0x78, 0x56, 0x34, 0x12, 0x00, 0x00, 0x81, 0xbf,
    ];

    assert_eq!(
        decode(&code).unwrap(),
        [
            Instruction::Move {
                dst: 2,
                src: Operand::Immediate(0x1234_5678),
            },
            Instruction::End,
        ],
    );

    assert!(
        translate(&code, 2)
            .unwrap()
            .contains("uint v2 = 0x12345678u;")
    );
}

#[test]
fn reject_truncated_literal() {
    assert!(decode(&[0xff, 0x02, 0x04, 0x7e]).is_err());
}

#[test]
fn literal_is_not_an_instruction() {
    let code = [
        0xff, 0x02, 0x04, 0x7e, 0x00, 0x00, 0x81, 0xbf, 0x00, 0x00, 0x81, 0xbf,
    ];

    assert_eq!(
        decode(&code).unwrap(),
        [
            Instruction::Move {
                dst: 2,
                src: Operand::Immediate(0xbf81_0000),
            },
            Instruction::End,
        ],
    );
}

#[test]
fn decode_scalar_registers() {
    let code = [
        0xff, 0x03, 0x80, 0xbe, 0x78, 0x56, 0x34, 0x12, 0x00, 0x03, 0xe9, 0xbe, 0x69, 0x00, 0x04,
        0x4a, 0x00, 0x00, 0x81, 0xbf,
    ];

    assert_eq!(
        decode(&code).unwrap(),
        [
            Instruction::ScalarMove {
                dst: 0,
                src: Operand::Immediate(0x1234_5678),
            },
            Instruction::ScalarMove {
                dst: 105,
                src: Operand::Scalar(0),
            },
            Instruction::Add {
                dst: 2,
                lhs: Operand::Scalar(105),
                rhs: 0,
            },
            Instruction::End,
        ],
    );

    let hlsl = translate(&code, 2).unwrap();

    assert!(hlsl.contains("uint s0 = 0x12345678u;"));
    assert!(hlsl.contains("uint s105 = s0;"));
    assert!(hlsl.contains("uint v2 = s105 + v0;"));
}

#[test]
fn reject_uninitialized_scalar_register() {
    let code = [0x00, 0x02, 0x04, 0x7e, 0x00, 0x00, 0x81, 0xbf];

    assert!(translate(&code, 2).is_err());
}

#[test]
fn reject_special_scalar_registers() {
    let destination = [0x80, 0x03, 0xea, 0xbe, 0x00, 0x00, 0x81, 0xbf];

    let source = [0x6a, 0x03, 0x80, 0xbe, 0x00, 0x00, 0x81, 0xbf];

    assert!(decode(&destination).is_err());
    assert!(decode(&source).is_err());
}

#[test]
fn decode_float_arithmetic() {
    let code = include_bytes!("fixtures/rdna_float.bin");

    assert_eq!(
        decode(code).unwrap(),
        [
            Instruction::FloatAdd {
                dst: 2,
                lhs: Operand::Vector(0),
                rhs: 1,
            },
            Instruction::FloatMul {
                dst: 2,
                lhs: Operand::Immediate(0.5f32.to_bits()),
                rhs: 2,
            },
            Instruction::FloatAdd {
                dst: 2,
                lhs: Operand::Immediate(0.75f32.to_bits()),
                rhs: 2,
            },
            Instruction::End,
        ],
    );

    let hlsl = translate(code, 2).unwrap();

    assert!(hlsl.contains("precise float"));
    assert!(hlsl.contains("asfloat(v0) + asfloat(v1)"));
    assert!(hlsl.contains("asfloat(0x3f000000u)"));
    assert!(hlsl.contains("asfloat(0x3f400000u)"));
    assert!(hlsl.contains("asuint("));

    println!("{hlsl}");
}

#[test]
fn translate_forward_branch() {
    let code = include_bytes!("fixtures/rdna_branch.bin");

    assert_eq!(
        decode(code).unwrap(),
        [
            Instruction::Move {
                dst: 2,
                src: Operand::Vector(0),
            },
            Instruction::Branch { target: 3 },
            Instruction::Move {
                dst: 2,
                src: Operand::Immediate(0x1234_5678),
            },
            Instruction::Add {
                dst: 2,
                lhs: Operand::Vector(2),
                rhs: 1,
            },
            Instruction::End,
        ],
    );

    let hlsl = translate(code, 2).unwrap();

    assert!(hlsl.contains("uint v2 = v0;"));
    assert!(hlsl.contains("v2 = v2 + v1;"));
    assert!(!hlsl.contains("12345678"));

    println!("{hlsl}");
}

#[test]
fn reject_invalid_branch_destinations() {
    let programs: &[&[u32]] = &[
        &[0xbf82_0001, 0xbf81_0000],
        &[0xbf82_ffff, 0xbf81_0000],
        &[0xbf82_0001, 0x7e04_02ff, 0x1234_5678, 0xbf81_0000],
    ];

    for program in programs {
        let bytes: Vec<u8> = program.iter().flat_map(|word| word.to_le_bytes()).collect();

        assert!(decode(&bytes).is_err());
    }
}

#[test]
fn translate_conditional_branches() {
    let code = include_bytes!("fixtures/rdna_conditional.bin");
    let hlsl = translate(code, 2).unwrap();

    assert!(hlsl.contains("uint s0 = 0x12345678u;"));
    assert!(hlsl.contains("uint v2 = v0;"));
    assert!(hlsl.contains("v2 = v2 + v1;"));
    assert!(!hlsl.contains("0x00000000u"));
    assert!(!hlsl.contains("0x00000001u"));

    println!("{hlsl}");
}

#[test]
fn reject_uninitialized_condition_code() {
    let code = [0x00, 0x00, 0x84, 0xbf, 0x00, 0x00, 0x81, 0xbf];

    assert!(decode(&code).is_ok());
    assert!(translate(&code, 0).is_err());
}
