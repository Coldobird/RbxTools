# Builds the app into release/: the portable executable and, unless -Portable,
# the installer and the latest.json that names it, shared through OneDrive.
param([switch]$Portable)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$workspace = Join-Path $root 'Cargo.toml'
$release = Join-Path $root 'release'
$executable = Join-Path $release 'RBX-Tools.exe'

& cargo build --release --manifest-path $workspace -p rbx-desktop
if ($LASTEXITCODE -ne 0) { throw 'Desktop build failed.' }
New-Item -ItemType Directory -Force -Path $release | Out-Null
Copy-Item -LiteralPath (Join-Path $root 'target\release\rbx-tools.exe') -Destination $executable -Force
if ($Portable) { return }

$version = ((& cargo pkgid --manifest-path $workspace -p rbx-desktop) -split '[#@]')[-1]
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw "Unexpected app version: $version" }

# The earlier Tauri builds left NSIS in the last location.
$makensis = @(
    (Get-Command makensis.exe -ErrorAction SilentlyContinue).Source
    (Join-Path ${env:ProgramFiles(x86)} 'NSIS\makensis.exe')
    (Join-Path $env:LOCALAPPDATA 'tauri\NSIS\makensis.exe')
) | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -First 1
if (-not $makensis) { throw 'NSIS is not installed. Install it with: winget install NSIS.NSIS' }

$installer = "RBX Tools_${version}_x64-setup.exe"
& $makensis /V2 /INPUTCHARSET UTF8 "/DVERSION=$version" "/DEXECUTABLE=$executable" "/DOUTPUT=$(Join-Path $release $installer)" (Join-Path $root 'crates\desktop\installer.nsi')
if ($LASTEXITCODE -ne 0) { throw 'Installer build failed.' }

$manifest = [ordered]@{
    version = $version
    installer = $installer
    notes = 'Shared OneDrive build'
    publishedAt = (Get-Date).ToUniversalTime().ToString('o')
} | ConvertTo-Json
[IO.File]::WriteAllText((Join-Path $release 'latest.json'), $manifest, [Text.UTF8Encoding]::new($false))
Write-Host "Built RBX Tools $version in $release"

& (Join-Path $PSScriptRoot 'copy-builds-to-onedrive.ps1')
