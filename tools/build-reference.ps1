param(
    [string]$Dxc = "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe"
)

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$directory = Join-Path $root "target\reference"
$release = Join-Path $root "target\release"

$cli = Join-Path $release "nativ-cli.exe"
$dll = Join-Path $release "nativ.dll"
$library = Join-Path $release "nativ.dll.lib"

Get-Command cargo -ErrorAction Stop | Out-Null
Get-Command cl.exe -ErrorAction Stop | Out-Null

if (-not (Test-Path -LiteralPath $Dxc -PathType Leaf)) {
    throw "DirectX Shader Compiler not found: $Dxc"
}

$Dxc = (Resolve-Path -LiteralPath $Dxc).Path

Push-Location $root

try {
    cargo build --locked --release

    if ($LASTEXITCODE -ne 0) {
        throw "Nativ build failed."
    }

    New-Item -ItemType Directory -Path $directory -Force |
        Out-Null

    Copy-Item -LiteralPath $dll -Destination $directory

    $translated = & $cli translate-shader `
        "$root\tests\fixtures\rdna_float.bin" 2

    if ($LASTEXITCODE -ne 0) {
        throw "Shader translation failed."
    }

    $entry = [System.IO.File]::ReadAllText(
        "$root\tests\fixtures\translated_float.hlsl"
    )

    [System.IO.File]::WriteAllText(
        "$directory\translated_shader.hlsl",
        ($translated -join "`n") + "`n" + $entry
    )

    Push-Location $directory

    try {
        cl.exe /nologo /TC /std:c17 /W4 /WX /O2 /MT `
            "$root\tests\fixtures\linked.c" `
            /link $library dxguid.lib /OUT:linked.exe

        if ($LASTEXITCODE -ne 0) {
            throw "C reference build failed."
        }

        & $Dxc `
            -T cs_6_0 `
            -E main `
            -O3 `
            -WX `
            -Fo translated_shader.dxil `
            -Fh translated_shader.h `
            -Vn g_shader `
            translated_shader.hlsl

        if ($LASTEXITCODE -ne 0) {
            throw "DXIL compilation failed."
        }

        cl.exe /nologo /TP /std:c++20 /EHsc /W4 /WX /O2 /MT `
            "/I$directory" `
            "$root\tests\fixtures\translated_compute.cpp" `
            /link $library dxguid.lib `
            /OUT:translated_compute.exe

        if ($LASTEXITCODE -ne 0) {
            throw "C++ reference build failed."
        }

        foreach ($name in @(
            "linked.exe",
            "translated_compute.exe"
        )) {
            Write-Host "`nReference: $name"

            & $cli run-native (Join-Path $directory $name)

            if ($LASTEXITCODE -ne 0) {
                throw "Reference failed: $name ($LASTEXITCODE)"
            }

            Write-Host "Exit code: 0"
        }
    }
    finally {
        Pop-Location
    }
}
finally {
    Pop-Location
}