---
title: Command reference
description: Available Nativ commands, arguments and behavior.
---

## General syntax

```text
nativ-cli <command> [arguments]
```

Paths containing spaces must be quoted.

## Current Commands

| Command | Arguments |
| --- | --- |
| `help` | None |
| `version` | None |
| `doctor` | None |
| `inspect` | Executable path |
| `prepare-image` | Executable path |
| `audit-imports` | Executable path |
| `check-imports` | Executable path |
| `check-app-imports` | Executable path |
| `modules` | Process ID and executable path |
| `run-native` | Executable path and optional arguments |
| `run-module` | Module path |
| `run-graphics-module` | Module path |
| `translate-shader` | Binary instruction stream and output register |

## Help and version

`help`, `--help` and `-h` display the command reference.

`version`, `--version` and `-V` report the Nativ version.

Invoking Nativ without arguments displays help.

## Host diagnostics

`doctor` initializes the graphics backend and reports host graphics
capabilities.

## Executable inspection

`inspect` reads PE executable metadata, sections, libraries and
imported symbols.

Ordinary and delay-loaded imports are distinguished in the output.

## Image preparation

`prepare-image` validates and maps an executable, applies supported
relocations and establishes its memory protection layout.

The command reports the preferred and mapped base addresses, entry
RVA, applied relocations, memory regions and ordinary import slots.

The current CLI image-size limit is 256 MiB.

Preparation does not bind imports or transfer execution to the image.

## Dependency auditing

`audit-imports` statically examines dependency candidates in the
application directory and Windows system directory.

It distinguishes direct exports, forwarded exports, API-set imports,
missing candidates and missing symbols.

It is not a complete reproduction of Windows loader search behavior
or recursive dependency resolution.

## Dynamic import checks

`check-imports` resolves imported symbols against system libraries.

`check-app-imports` additionally considers application-local
dependencies.

Dynamic resolution can load executable DLL code. These commands
must only be used with trusted dependencies.

## Process module inspection

`modules` accepts a process ID and executable path for inspecting
the modules loaded by an existing process.

The target process must be accessible to the caller.

## Native execution

`run-native` starts an executable through the standard Windows
process mechanism and forwards application arguments.

The target application exit status is preserved. Selected Windows
failure statuses are identified in diagnostic output.

This command does not use an independent executable loader.

## Host modules

`run-module` loads a trusted DLL implementing the Nativ host ABI.

`run-graphics-module` loads a trusted DLL implementing the graphics
host ABI.

These commands are intended for modules explicitly developed against
Nativ's interfaces, not arbitrary DLLs.

## Shader translation

`translate-shader` accepts a raw supported RDNA instruction stream
and an output vector register.

Generated HLSL is written to standard output.

Consult the shader translation guide for the current instruction
and execution boundaries.