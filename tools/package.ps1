param(
    [string]$Dxc = "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe"
)

$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
$release = Join-Path $root "target\release"
$reference = Join-Path $root "target\reference"
$output = Join-Path $root "target\distribution"

Get-Command cargo -ErrorAction Stop | Out-Null
Get-Command cl.exe -ErrorAction Stop | Out-Null

function Invoke-Checked {
    param(
        [string]$Executable,
        [string[]]$Arguments,
        [string]$Expected
    )

    $result = & $Executable @Arguments
    $code = $LASTEXITCODE

    if ($code -ne 0) {
        throw "Execution failed ($code): $Executable $Arguments"
    }

    if ($Expected -and (($result -join "`n") -notmatch $Expected)) {
        throw "Unexpected output: $Executable $Arguments"
    }

    Write-Host "Verified: $(Split-Path -Leaf $Executable) $Arguments"
}

Push-Location $root

try {
    & "$PSScriptRoot\test.ps1" -Dxc $Dxc

    $cli = Join-Path $release "nativ-cli.exe"

    $versionText = (& $cli --version) -join "`n"

    if ($LASTEXITCODE -ne 0) {
        throw "Version inspection failed."
    }

    if ($versionText.Trim() -notmatch '^Nativ (\d+\.\d+\.\d+\.\d+)$') {
        throw "Invalid release version: $versionText"
    }

    $version = $Matches[1]
    $name = "Nativ-$version-win-x64"

    $archive = Join-Path $output "$name.zip"
    $checksum = "$archive.sha256"

    foreach ($path in @($archive, $checksum)) {
        if (Test-Path -LiteralPath $path) {
            throw "Release artifact already exists: $path"
        }
    }

    $files = [ordered]@{
        'nativ-cli.exe' = "$release\nativ-cli.exe"
        'nativ.dll' = "$release\nativ.dll"
        'nativ.dll.lib' = "$release\nativ.dll.lib"
        'include\nativ.h' = "$root\include\nativ.h"
        'include\nativ_graphics.h' = "$root\include\nativ_graphics.h"
        'README.md' = "$root\README.md"
        'CHANGELOG.md' = "$root\CHANGELOG.md"
        'LICENSE' = "$root\LICENSE"
        'NOTICE' = "$root\NOTICE"
        'THIRD_PARTY_NOTICES.md' = "$root\THIRD_PARTY_NOTICES.md"
    }

    foreach ($file in $files.Values) {
        if (-not (Test-Path -LiteralPath $file -PathType Leaf)) {
            throw "Missing distribution file: $file"
        }

        if ((Get-Item -LiteralPath $file).Length -eq 0) {
            throw "Empty distribution file: $file"
        }
    }

    New-Item -ItemType Directory -Path $output -Force | Out-Null

    $workspace = Join-Path $output (
        [Guid]::NewGuid().ToString("N")
    )

    $staging = Join-Path $workspace "package"
    $extracted = Join-Path $workspace "extracted"
    $temporaryArchive = Join-Path $workspace "$name.zip"

    New-Item -ItemType Directory -Path $staging -Force | Out-Null

    try {
        foreach ($entry in $files.GetEnumerator()) {
            $destination = Join-Path $staging $entry.Key

            New-Item -ItemType Directory `
                -Path (Split-Path -Parent $destination) `
                -Force | Out-Null

            Copy-Item -LiteralPath $entry.Value -Destination $destination
        }

        $items = @(
            Get-ChildItem -LiteralPath $staging |
                Select-Object -ExpandProperty FullName
        )

        Compress-Archive `
            -LiteralPath $items `
            -DestinationPath $temporaryArchive `
            -CompressionLevel Optimal

        Expand-Archive `
            -LiteralPath $temporaryArchive `
            -DestinationPath $extracted

        $actual = @(
            Get-ChildItem -LiteralPath $extracted -Recurse -File
        )

        if ($actual.Count -ne $files.Count) {
            throw "Unexpected extracted file count."
        }

        foreach ($entry in $files.GetEnumerator()) {
            $destination = Join-Path $extracted $entry.Key

            $originalHash = (
                Get-FileHash -LiteralPath $entry.Value -Algorithm SHA256
            ).Hash

            $extractedHash = (
                Get-FileHash -LiteralPath $destination -Algorithm SHA256
            ).Hash

            if ($originalHash -cne $extractedHash) {
                throw "File integrity verification failed: $($entry.Key)"
            }
        }

        Write-Host "`nArchive integrity: $($files.Count)/$($files.Count) files verified"

        Push-Location $extracted

        try {
            $cli = Join-Path $extracted "nativ-cli.exe"
            $escapedVersion = [regex]::Escape("Nativ $version")

            Invoke-Checked $cli @("--version") "^$escapedVersion$"
            Invoke-Checked $cli @("--help") "COMMANDS"
            Invoke-Checked $cli @("doctor") "Direct3D 12 queue: initialized"
            Invoke-Checked $cli @("inspect", $cli) "Architecture:"
            Invoke-Checked $cli @("audit-imports", $cli) "Audited imports:"
            Invoke-Checked $cli @("prepare-image", $cli) "Image prepared; entry point not executed."

            $shader = Join-Path $root "tests\fixtures\rdna_float.bin"

            Invoke-Checked $cli @(
                "translate-shader",
                $shader,
                "2"
            ) "uint nativ_rdna"

            foreach ($application in @(
                "linked.exe",
                "translated_compute.exe"
            )) {
                Copy-Item `
                    -LiteralPath (Join-Path $reference $application) `
                    -Destination $extracted
            }

            Invoke-Checked $cli @(
                "run-native",
                (Join-Path $extracted "linked.exe")
            )

            Invoke-Checked $cli @(
                "run-native",
                (Join-Path $extracted "translated_compute.exe")
            ) "GPU results verified: 256/256"
        }
        finally {
            Pop-Location
        }

        $hash = (
            Get-FileHash -LiteralPath $temporaryArchive -Algorithm SHA256
        ).Hash.ToLowerInvariant()

        $temporaryChecksum = "$temporaryArchive.sha256"

        [IO.File]::WriteAllText(
            $temporaryChecksum,
            "$hash  $name.zip`n",
            [Text.UTF8Encoding]::new($false)
        )

        Move-Item -LiteralPath $temporaryArchive -Destination $archive
        Move-Item -LiteralPath $temporaryChecksum -Destination $checksum

        Write-Host "`nRelease package validated successfully."
        Write-Host "Archive: $archive"
        Write-Host "Checksum: $checksum"
        Write-Host "SHA-256: $hash"
    }
    finally {
        Remove-Item -LiteralPath $workspace -Recurse -Force
    }
}
finally {
    Pop-Location
}