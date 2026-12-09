---
title: Building from source
description: Compile Nativ and its independent reference applications.
---

Open an x64 MSVC Developer PowerShell in the Nativ repository.

## Build the runtime

```powershell
cargo build --locked --release
```

The standard release output directory is `target\release`.

| Artifact | Purpose |
| --- | --- |
| `nativ-cli.exe` | Command-line interface |
| `nativ.dll` | Native dynamic library |
| `nativ.dll.lib` | MSVC import library |

The public C headers are located in `include`.

## Check the build

```powershell
.\target\release\nativ-cli.exe --version
.\target\release\nativ-cli.exe doctor
```

## Build reference applications

```powershell
.\tools\build-reference.ps1
```

An alternative DXC installation can be specified with the `-Dxc`
parameter.

The reference build generates HLSL and compiled DXIL, builds independent
C and C++ applications and executes both through the native process
launcher.

Generated files are stored under `target\reference`.