param(
    # Where the executable and installer are; the local build's folders by default.
    [string]$Executable,
    [string]$InstallerDirectory,
    [string]$SharedOneDriveRoot = "C:\Users\twues\OneDrive\Work"
)
$sharedBuildDirectory = Join-Path $SharedOneDriveRoot "1-My Own\7 - RBX\RBxTools\Builds"

# GitHub-hosted runners do not have access to the user's personal OneDrive.
if (-not (Test-Path -LiteralPath $SharedOneDriveRoot)) {
    Write-Host "Shared OneDrive root is unavailable; skipping local build publish."
    exit 0
}

$projectRoot = Split-Path -Parent $PSScriptRoot
$releaseDirectory = Join-Path $projectRoot "src-tauri\target\release"
if (-not $Executable) { $Executable = Join-Path $releaseDirectory "rbx-tools.exe" }
if (-not $InstallerDirectory) { $InstallerDirectory = Join-Path $releaseDirectory "bundle\nsis" }
$package = Get-Content -LiteralPath (Join-Path $projectRoot "package.json") -Raw | ConvertFrom-Json
$version = $package.version

if (-not (Test-Path -LiteralPath $Executable)) {
    throw "Expected desktop executable was not created: $Executable"
}

$installer = Get-ChildItem -LiteralPath $InstallerDirectory -Filter "*_$($version)_*-setup.exe" -File |
    Sort-Object LastWriteTime -Descending |
    Select-Object -First 1

if (-not $installer) {
    throw "Expected NSIS installer was not created in: $InstallerDirectory"
}

New-Item -ItemType Directory -Force -Path $sharedBuildDirectory | Out-Null
Copy-Item -LiteralPath $Executable -Destination (Join-Path $sharedBuildDirectory "RBX-Tools.exe") -Force
Copy-Item -LiteralPath $installer.FullName -Destination (Join-Path $sharedBuildDirectory $installer.Name) -Force

$manifest = [ordered]@{
    version = $version
    installer = $installer.Name
    notes = "Shared OneDrive build"
    publishedAt = (Get-Date).ToUniversalTime().ToString("o")
} | ConvertTo-Json
[IO.File]::WriteAllText((Join-Path $sharedBuildDirectory "latest.json"), $manifest, [Text.UTF8Encoding]::new($false))

Write-Host "Published executable, installer, and update manifest to: $sharedBuildDirectory"
