# Nativ

**0.0.0.1**

Nativ is an independently developed compatibility runtime and
executable analysis toolkit for Windows x86-64.

Its architecture focuses on native CPU execution, runtime
interoperability, executable image preparation and hardware-accelerated
graphics. (& hopefully the ability to TP to Miami Florida)

## Capabilities

- Portable Executable inspection and validation.
- Static dependency auditing and dynamic import resolution.
- Executable image relocation, memory mapping and protection.
- Process module inspection.
- Native Windows application and host module execution.
- Direct3D 12 device, resource and pipeline management.
- Native graphics interoperability through C and C++ interfaces.
- Translation of supported RDNA machine instructions into HLSL.

## Requirements

- Windows 11, x86-64.
- Microsoft Visual C++ v14 Redistributable (x64).
- Direct3D 12 feature level 12_0 hardware for graphics functionality.

Microsoft Visual C++ Redistributable:
https://aka.ms/vc14/vc_redist.x64.exe

## Usage

Extract the release archive and open PowerShell in the extracted
directory.

    .\nativ-cli.exe --version
    .\nativ-cli.exe --help
    .\nativ-cli.exe doctor

Inspect an executable:

    .\nativ-cli.exe inspect .\nativ-cli.exe

Audit its dependencies:

    .\nativ-cli.exe audit-imports .\nativ-cli.exe

Prepare and verify its mapped image:

    .\nativ-cli.exe prepare-image .\nativ-cli.exe

## Building

An x64 MSVC development environment, Rust and the Windows SDK
are required.

    cargo build --locked --release

Build artifacts are available under target/release.

## Validation

Full validation requires Direct3D 12 hardware, an interactive
Windows desktop, MSVC, DXC and LLVM reference tooling.

    .\tools\test.ps1

Independent C and C++ reference applications can be built using:

    .\tools\build-reference.ps1

## Documentation

The documentation source is maintained in the docs directory.

To build and preview the documentation locally:

    cd docs
    pnpm install --frozen-lockfile
    pnpm build
    pnpm preview

## Current "limitations"

Independent executable startup, complete RDNA shader translation
and transparent console runtime compatibility are not implemented.

FYI: Nativ is not a security sandbox. Only execute trusted applications
and load trusted native modules or dependencies. Otherwise get fucked

## License

Nativ is source-available software licensed under the Apache License,
Version 2.0, subject to Commons Clause License Condition v1.0.

See LICENSE and NOTICE for the applicable terms.

Third-party components retain their respective licenses.
See THIRD_PARTY_NOTICES.md.

Copyright 2026 Yomorei.
