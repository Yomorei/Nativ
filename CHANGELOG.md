# Changelog

## 0.0.0.1

First public release.

### Executable infrastructure

- x86-64 PE executable inspection and layout validation.
- Named, ordinal and delay-loaded import inspection.
- Static dependency auditing and dynamic import resolution.
- Image preparation with DIR64 base relocations.
- Native virtual memory mapping and page protection.
- Mapped image content verification.
- Ordinary import address table inventory.
- Loaded process module inspection.

### Runtime

- Native Windows application launching.
- Application argument and exit-status forwarding.
- Native host module interoperability.
- Page allocation and high rez timing services.

### Graphics

- Native Direct3D 12 device initialization.
- GPU buffer allocation and transfers.
- Command queues, fences and frame scheduling.
- Graphics and compute pipeline creation.
- DXGI presentation, resizing and frame-latency management.
- Exported native graphics interfaces.

### Shader translation (mid asf for now)

- Supported RDNA instruction decoding and HLSL generation.
- Register movement and immediate operands.
- Integer addition and exclusive OR.
- Floating point addition and multiplication. (What's 6x1 + 7x1??)
- Limited forward branches and scalar condition evaluation.

### Validation and distribution

- Automated Rust integration tests.
- Native C and C++ interoperability tests.
- Hardware backed graphics and compute verification.
- Independent LLVM instruction encoding validation.
- External translated compute reference application.
- Reproducible build and validation tooling.
- Starlight documentation.
- Project licensing and third-party attribution.

### "Limitations" Aka Fyi's

- Independently mapped executables cannot be started.
- Complete shader containers are not supported.
- Transparent console application compatibility is not implemented.
