use std::{
    io::Write,
    process::{Command, Stdio},
};

use nativ::shader::{Instruction, Operand, decode};

#[test]
#[ignore = "requires WSL with LLVM 18 and AMDGPU support"]
fn llvm_reference_encodings() {
    let mut child = Command::new("wsl.exe")
        .args([
            "--exec",
            "llvm-mc-18",
            "-triple=amdgcn",
            "-mcpu=gfx1010",
            "-show-encoding",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            b"v_mov_b32_e32 v2, v0\n\
          v_add_nc_u32_e32 v2, v2, v1\n\
          v_xor_b32_e32 v2, v2, v1\n\
          s_endpgm\n",
        )
        .unwrap();

    let output = child.wait_with_output().unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr),
    );

    let assembly = String::from_utf8(output.stdout).unwrap();
    let mut bytes = Vec::new();

    for line in assembly.lines() {
        if let Some((_, encoding)) = line.split_once("encoding:") {
            let encoding = encoding
                .trim()
                .strip_prefix('[')
                .unwrap()
                .strip_suffix(']')
                .unwrap();

            for byte in encoding.split(',') {
                bytes
                    .push(u8::from_str_radix(byte.trim().strip_prefix("0x").unwrap(), 16).unwrap());
            }
        }
    }

    assert_eq!(
        bytes,
        [
            0x00, 0x03, 0x04, 0x7e, 0x02, 0x03, 0x04, 0x4a, 0x02, 0x03, 0x04, 0x3a, 0x00, 0x00,
            0x81, 0xbf,
        ],
    );

    assert_eq!(
        decode(&bytes).unwrap(),
        [
            Instruction::Move {
                dst: 2,
                src: Operand::Vector(0)
            },
            Instruction::Add {
                dst: 2,
                lhs: Operand::Vector(2),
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

    println!("{assembly}");
    println!("Independent LLVM instruction validation passed");
}
