---
title: Capabilities
description: Implemented functionality and current compatibility boundaries.
---

This page describes the functionality available in Nativ 0.0.0.1.

## Executable analysis

| Capability | Status |
| --- | --- |
| x86-64 PE executable inspection | Implemented |
| Section and entry-point validation | Implemented |
| Named and ordinal import inspection | Implemented |
| Delay-loaded import inspection | Implemented |
| Static dependency auditing | Implemented |
| Dynamic import resolution | Implemented |
| Process module inspection | Implemented |

## Image preparation

Nativ can prepare an executable image at an alternative memory address,
apply supported base relocations, establish page protections and verify
the contents of readable mapped regions.

Ordinary import address table slots can be enumerated.

Import binding into independently mapped images and executable startup
are not implemented.

## Graphics

| Capability | Status |
| --- | --- |
| Direct3D 12 device initialization | Implemented |
| GPU buffer creation and transfers | Implemented |
| Command queue and fence synchronization | Implemented |
| Compute execution | Implemented |
| DXGI presentation | Implemented |
| Swap-chain resizing | Implemented |
| Frame-latency management | Implemented |

## Instruction translation

Nativ translates a limited subset of RDNA instructions into HLSL.

Supported operations include register movement, integer arithmetic,
exclusive OR, floating-point addition and multiplication, and limited
forward control flow.

Complete shader containers, general control flow, wave operations,
texture sampling and arbitrary commercial shaders are not supported.

## Interoperability

Native applications can consume selected Nativ graphics functionality
through the exported C ABI.

Nativ also supports trusted modules compiled specifically against its
host interfaces.

These interfaces do not constitute transparent binary compatibility
with third-party console runtime libraries.