---
title: Shader translation
description: Translate supported RDNA instruction streams into HLSL.
---

Nativ contains a decoder and translator for a limited subset of
RDNA machine instructions.

## Translate a reference fixture

From the repository root:

```powershell
.\target\release\nativ-cli.exe translate-shader `
    .\tests\fixtures\rdna_float.bin 2
```

The second argument selects the vector register returned by the
generated HLSL function.

## Save generated source

Windows PowerShell 5.1 uses an unsuitable default encoding for
some redirected text output. Write UTF-8 explicitly:

```powershell
$hlsl = & .\target\release\nativ-cli.exe translate-shader `
    .\tests\fixtures\rdna_float.bin 2

if ($LASTEXITCODE -ne 0) {
    throw "Shader translation failed."
}

[IO.File]::WriteAllText(
    "$PWD\translated.hlsl",
    ($hlsl -join "`n"),
    [Text.UTF8Encoding]::new($false)
)
```

## Translation contract

The input is a raw, little-endian instruction stream, not a
complete console shader container.

The current translator generates an HLSL function whose inputs
represent initial vector register values.

Register values are represented using 32-bit unsigned integers.
Floating-point operations reinterpret those values as floating-point
bit patterns when required.

Unsupported instructions and uninitialized register reads are
rejected rather than silently approximated.

The command-line input limit is 64 KiB.

## GPU execution

The generated function must be integrated into an appropriate HLSL
entry point before compilation and GPU execution.

The independent C++ reference application demonstrates this process:

1. Translate the RDNA instruction fixture into HLSL.
2. Combine the generated function with a compute entry point.
3. Compile the shader to DXIL using DXC.
4. Create a graphics device through `nativ.dll`.
5. Dispatch the computation using Direct3D 12.
6. Read back and independently verify the output.

The floating-point reference workload has verified all 256 GPU
results on the development system.

This validates the reference workload, not general RDNA shader
compatibility.

## Implementation

The decoder and translator are located under `src/shader`.

The reference shader inputs and integration sources are located
under `tests/fixtures`.