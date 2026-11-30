<#
.SYNOPSIS
    Build Shale for Windows and put it in the Start Menu.

.DESCRIPTION
    This runs ON Windows. It cannot be replaced by a cross-build from Linux:
    gpui_windows' build script compiles its HLSL shaders only when the *host* is
    Windows (`cfg(target_os = "windows") and not(debug_assertions)`), using
    fxc.exe from the Windows SDK. Cross-compiling a release build from Linux
    skips that step and dies on a missing `shaders_bytes.rs`.

    What it does:
      1. `cargo build --release -p shale-app` in the repo you run it from.
      2. Copies shale.exe and shale.ico into %LOCALAPPDATA%\Programs\Shale.
      3. Creates a Start Menu entry (Start Menu\Programs\Shale\Shale.lnk).
      4. With -Desktop, a desktop shortcut too.

    After it runs: press the Windows key, type "shale", press enter.

.EXAMPLE
    .\scripts\windows_install.ps1
    .\scripts\windows_install.ps1 -Desktop
    .\scripts\windows_install.ps1 -SkipBuild   # re-link the shortcut only
#>
[CmdletBinding()]
param(
    # Add a desktop shortcut as well as the Start Menu entry.
    [switch]$Desktop,
    # Install the exe that is already in target\release instead of building.
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'

function Say($msg)  { Write-Host $msg }
function Die($msg)  { Write-Host "shale: $msg" -ForegroundColor Red; exit 1 }

# The repo root is the folder holding Cargo.toml, two levels up from this script.
$Repo = Split-Path -Parent (Split-Path -Parent $PSCommandPath)
if (-not (Test-Path (Join-Path $Repo 'Cargo.toml'))) {
    Die "no Cargo.toml above $PSCommandPath - run this from inside the shale repo."
}

$Exe = Join-Path $Repo 'target\release\shale.exe'
$Ico = Join-Path $Repo 'assets\shale.ico'
if (-not (Test-Path $Ico)) {
    Die "missing $Ico - the Start Menu icon. It is tracked in the repo; git pull, or re-generate it from assets/shale.svg."
}

if (-not $SkipBuild) {
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Die "cargo is not on PATH. Install Rust from rustup.rs, and make sure Visual Studio Build Tools (the C++ workload) is installed - it carries both the linker and fxc.exe."
    }
    Say 'building shale (release)...'
    & cargo build --release -p shale-app --manifest-path "$Repo\Cargo.toml"
    if ($LASTEXITCODE -ne 0) { Die 'the build failed - see the cargo output above.' }
}
if (-not (Test-Path $Exe)) { Die "no built exe at $Exe. Run it without -SkipBuild." }

$InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\Shale'
# A running shale.exe holds its own file open, and the copy below would fail on it.
Get-Process shale -ErrorAction SilentlyContinue | ForEach-Object {
    Die "shale is running (pid $($_.Id)) - quit it before installing."
}
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Copy-Item $Exe (Join-Path $InstallDir 'shale.exe') -Force
Copy-Item $Ico (Join-Path $InstallDir 'shale.ico') -Force
Say "installed to $InstallDir"

# The Start Menu entry: the per-user Programs folder, which is where a Start
# Menu app belongs and which the Windows key search indexes.
$programs = Join-Path ([Environment]::GetFolderPath('StartMenu')) 'Programs\Shale'
New-Item -ItemType Directory -Force -Path $programs | Out-Null
$ws = New-Object -ComObject WScript.Shell
$lnkPath = Join-Path $programs 'Shale.lnk'
$sc = $ws.CreateShortcut($lnkPath)
$sc.TargetPath = (Join-Path $InstallDir 'shale.exe')
$sc.WorkingDirectory = $InstallDir
$sc.IconLocation = (Join-Path $InstallDir 'shale.ico') + ',0'
$sc.Description = 'Write in a vault of linked markdown notes'
$sc.Save()
Say "start menu entry: $lnkPath"

if ($Desktop) {
    $sc = $ws.CreateShortcut((Join-Path ([Environment]::GetFolderPath('Desktop')) 'Shale.lnk'))
    $sc.TargetPath = (Join-Path $InstallDir 'shale.exe')
    $sc.WorkingDirectory = $InstallDir
    $sc.IconLocation = (Join-Path $InstallDir 'shale.ico') + ',0'
    $sc.Description = 'Write in a vault of linked markdown notes'
    $sc.Save()
    Say 'desktop shortcut: Desktop\Shale.lnk'
}

Say 'done - press the Windows key, type shale, press enter.'
