$ErrorActionPreference = "Stop"
$sharedOneDriveRoot = "C:\Users\twues\OneDrive\Work"
$sharedBuildDirectory = Join-Path $sharedOneDriveRoot "1-My Own\7 - RBX\RBxTools\Builds"

# GitHub-hosted runners do not have access to the user's personal OneDrive.
if (-not (Test-Path -LiteralPath $sharedOneDriveRoot)) {
    Write-Host "Shared OneDrive root is unavailable; skipping local build publish."
    return
}

$release = Join-Path (Split-Path -Parent $PSScriptRoot) "release"
$manifest = Get-Content -LiteralPath (Join-Path $release "latest.json") -Raw | ConvertFrom-Json

New-Item -ItemType Directory -Force -Path $sharedBuildDirectory | Out-Null
# The manifest goes last, so it never names an installer that is not there yet.
foreach ($name in @("RBX-Tools.exe", $manifest.installer, "latest.json")) {
    Copy-Item -LiteralPath (Join-Path $release $name) -Destination (Join-Path $sharedBuildDirectory $name) -Force
}

Write-Host "Published executable, installer, and update manifest to: $sharedBuildDirectory"
