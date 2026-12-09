param(
    [switch]$SkipCargoBuild
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot

try {
    # Read version from workspace Cargo.toml
    $CargoToml = Get-Content -Raw (Join-Path $RepoRoot "Cargo.toml")
    if ($CargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
        $Version = $Matches[1]
    } else {
        throw "Could not determine workspace version from Cargo.toml"
    }

    if (-not $SkipCargoBuild) {
        Write-Host "Building voltrex-tv (release)..." -ForegroundColor Cyan
        cargo build --release --bin voltrex-tv
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build failed with exit code $LASTEXITCODE"
        }
    }

    $ReleaseDir = Join-Path $RepoRoot "target\release"
    $ExePath = Join-Path $ReleaseDir "voltrex-tv.exe"
    $LibMpvPath = Join-Path $ReleaseDir "libmpv-2.dll"
    $IconPath = Join-Path $RepoRoot "crates\voltrex-app\assets\voltrex_logo.ico"

    if (-not (Test-Path $ExePath)) {
        throw "Missing release binary: $ExePath"
    }
    if (-not (Test-Path $LibMpvPath)) {
        throw "Missing libmpv-2.dll in $ReleaseDir. Download libmpv-2.dll (x64) and place it in target\release\ before building the installer."
    }
    if (-not (Test-Path $IconPath)) {
        throw "Missing icon: $IconPath"
    }

    $DistDir = Join-Path $RepoRoot "dist"
    if (-not (Test-Path $DistDir)) {
        New-Item -ItemType Directory -Path $DistDir | Out-Null
    }

    $OutFile = Join-Path $DistDir "Voltrex-TV-$Version-win64-setup.exe"

    # Locate makensis.exe
    $MakeNsis = Get-Command makensis.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
    if (-not $MakeNsis) {
        $Candidates = @(
            "${env:ProgramFiles(x86)}\NSIS\makensis.exe",
            "$env:ProgramFiles\NSIS\makensis.exe"
        )
        $LocalNsis = Join-Path $env:LOCALAPPDATA "NSIS"
        if (Test-Path $LocalNsis) {
            $Candidates += (Get-ChildItem $LocalNsis -Recurse -Filter "makensis.exe" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName)
        }
        $MakeNsis = $Candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    }
    if (-not $MakeNsis) {
        throw "NSIS (makensis.exe) not found. Install it via: winget install --id NSIS.NSIS -e"
    }

    Write-Host "Compiling NSIS installer -> $OutFile" -ForegroundColor Cyan
    $NsiPath = Join-Path $PSScriptRoot "voltrex-tv.nsi"
    & $MakeNsis `
        "/DVERSION=$Version" `
        "/DEXE_PATH=$ExePath" `
        "/DLIBMPV_PATH=$LibMpvPath" `
        "/DICON_PATH=$IconPath" `
        "/DOUT_FILE=$OutFile" `
        $NsiPath

    if ($LASTEXITCODE -ne 0) {
        throw "makensis failed with exit code $LASTEXITCODE"
    }

    $SizeMb = [Math]::Round((Get-Item $OutFile).Length / 1MB, 2)
    Write-Host "Installer created: $OutFile ($SizeMb MB)" -ForegroundColor Green
}
finally {
    Pop-Location
}
