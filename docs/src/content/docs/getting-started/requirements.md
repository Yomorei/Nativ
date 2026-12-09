---
title: System requirements
description: Runtime and development environment requirements.
---

## Runtime

Nativ currently targets 64-bit Windows on x86-64 processors.

Graphics functionality requires a compatible Direct3D 12 device and
appropriate graphics drivers.

Executable analysis does not require successful GPU initialization.

Windows 11 is the current development and validation environment.
Other Windows versions have not been comprehensively validated.

## Building from source

The development environment requires:

- Rust with Cargo, rustfmt and Clippy.
- An x64 MSVC development environment.
- A compatible Windows SDK.

Full validation additionally requires Direct3D 12 hardware, an
interactive Windows desktop and the DirectX Shader Compiler.

LLVM tooling is used when producing or independently checking RDNA
instruction fixtures.

The desktop Microsoft GDK is required for GDK-specific reference tests,
not for ordinary use of the Nativ command-line interface.

## Documentation development

The documentation uses Astro, Starlight, Node.js and pnpm.

These tools are independent of the native Rust runtime, naturally.. lol :3