---
title: Testing and validation
description: Reproduce Nativ's automated and hardware integration tests.
---

Nativ uses unit tests, executable integration tests, native ABI
tests and hardware-backed graphics tests.

## Standard validation

From an x64 MSVC Developer PowerShell:

```powershell
.\tools\test.ps1
```

The validation script checks formatting, compilation and Clippy
diagnostics, builds release binaries and executes the automated
test suite and independent reference applications.

Hardware-dependent tests are included in full validation.

## Individual checks

```powershell
cargo fmt --all -- --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
cargo test --locked --release -- --include-ignored --nocapture
```

Build the release binaries before running integration tests that
link against the generated Nativ DLL and import library.

## Reference applications

```powershell
.\tools\build-reference.ps1
```

The independent C application validates Nativ graphics
interoperability and GPU buffer transfers.

The independent C++ application consumes translated RDNA
computations compiled to DXIL and verifies GPU readback results.

## Reporting failures

So just include the Nativ version, operating system, GPU, driver version,
exact command, expected behavior and relevant diagnostic output.

I am keeping this analog for now since this project is still so so young, there will be better automated processes for reporting issuess.

Do not include proprietary application binaries, restricted SDK
materials, credentials or confidential data.

## Interpreting results

Passing reference workloads establish correctness for the
specific behaviors tested.

They do not establish compatibility with arbitrary executables,
complete console runtime interfaces or commercial games.
