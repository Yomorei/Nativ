---
title: Roadmap
description: The technical direction and planned development of Nativ.
---

Nativ is developed incrementally, as I don't have all the time in the world anymore.

## Executable loading

The existing image preparation infrastructure provides a foundation for
a more complete executable loader.

Remaining work includes:

- Import address table binding.
- Dependency lifetime management.
- Thread-local storage initialization.
- Exception and unwind integration.
- Controlled executable startup.
- Reference application execution without the standard process loader.

## Graphics compatibility

Future development will investigate how application-facing graphics
interfaces can be mapped onto the existing Direct3D 12 backend.

The objective is to retain native GPU execution while reproducing the
behavior required by supported applications.

## Shader translation

The translator will require broader instruction coverage, resource
access, general control flow, execution-mask semantics and support for
additional shader stages.

Each supported instruction family should be independently validated
against documented instruction semantics and hardware results.

## Application compatibility

Compatibility claims will be based on reproducible execution results.

Support for individual applications depends on executable formats,
runtime interfaces, shader semantics and other platform requirements.

No application support or completion date is guaranteed.
