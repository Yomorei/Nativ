---
title: Quick start
description: Run Nativ and inspect your first executable.
---

The following examples use a PowerShell session opened in a directory
containing `nativ-cli.exe`.

## Check the installed version

```powershell
.\nativ-cli.exe --version
```

## Display the command reference

```powershell
.\nativ-cli.exe --help
```

## Inspect host graphics capabilities

```powershell
.\nativ-cli.exe doctor
```

This initializes the graphics backend and reports information about
the selected host device.

## Inspect an executable

```powershell
.\nativ-cli.exe inspect .\nativ-cli.exe
```

The inspection output describes executable metadata, sections and
imported symbols.

## Audit dependencies

```powershell
.\nativ-cli.exe audit-imports .\nativ-cli.exe
```

This inspects dependency candidates without executing the target
application.

## Prepare an executable image

```powershell
.\nativ-cli.exe prepare-image .\nativ-cli.exe
```

Nativ maps the executable into memory, applies supported relocations,
establishes memory protections and verifies mapped contents.

The mapped entry point is not executed.

## Security

Only launch trusted applications or load trusted modules and
dependencies. Nativ is not a security sandbox.