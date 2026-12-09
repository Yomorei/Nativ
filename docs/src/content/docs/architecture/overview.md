---
title: Architecture
description: Responsibilities and boundaries of the Nativ implementation.
---

Nativ separates executable analysis, runtime services, instruction
translation and native graphics functionality.

These components are independently testable and do not depend on
a graphical user interface.

## Executable infrastructure

The PE subsystem validates executable layouts, prepares relocated
images, calculates memory protections and enumerates ordinary
import address slots.

The import subsystem provides static dependency analysis and
dynamic symbol resolution.

These capabilities establish part of the foundation for independent
loading but do not currently provide complete application startup.

## Runtime and memory

The memory subsystem manages native virtual memory allocation.

The runtime subsystem exposes selected host services to trusted
modules, including memory allocation and high-resolution timing.

## Graphics backend

The graphics backend uses the native Windows Direct3D 12 and
DXGI interfaces.

It provides device initialization, buffer management, command
submission, synchronization, frame scheduling and presentation.

The graphics host exposes selected functionality to external
C and C++ applications through native interfaces.

## Instruction translation

The shader subsystem decodes supported RDNA instructions and
produces corresponding HLSL expressions.

Shader compilation is a separate operation. The current CLI
translator does not directly produce executable GPU bytecode.

## Trust model

Native application execution, dynamically loaded dependencies and
host modules execute within ordinary Windows security boundaries.

Nativ does not provide process isolation or containment of
untrusted native code.