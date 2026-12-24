# Publishes the build GitHub Actions already made and tested for this commit to
# the shared OneDrive folder, instead of building it again on this computer.
param(
    # A specific Actions run; by default the successful one for the checked-out commit.
    [string]$RunId,
    [string]$SharedOneDriveRoot
)
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$commit = (& git -C $projectRoot rev-parse HEAD).Trim()

Push-Location $projectRoot
try {
    if (-not $RunId) {
        $RunId = & gh run list --workflow build-release.yml --commit $commit --status success --limit 1 --json databaseId --jq '.[].databaseId'
        if ($LASTEXITCODE -ne 0) { throw "Could not list the Actions runs." }
        if (-not $RunId) { throw "No successful Actions build for $commit yet. Wait for it, or build here with: npm run desktop:build" }
    }
    $builtCommit = & gh run view $RunId --json headSha --jq .headSha
    if ($LASTEXITCODE -ne 0) { throw "Could not read Actions run $RunId." }
    if ($builtCommit -ne $commit) { throw "Run $RunId built $builtCommit, but $commit is checked out." }

    $download = Join-Path ([IO.Path]::GetTempPath()) "rbx-tools-build-$RunId-$([guid]::NewGuid().ToString('N'))"
    try {
        & gh run download $RunId --pattern 'RBX-Tools-Windows-*' --dir $download
        if ($LASTEXITCODE -ne 0) { throw "Could not download the build of run $RunId." }
        $executable = @(Get-ChildItem -LiteralPath $download -Recurse -File -Filter 'RBX-Tools.exe')
        if ($executable.Count -ne 1) { throw "Expected one RBX-Tools.exe in run $RunId, found $($executable.Count)." }
        $target = @{ Executable = $executable[0].FullName; InstallerDirectory = $executable[0].DirectoryName }
        if ($SharedOneDriveRoot) { $target.SharedOneDriveRoot = $SharedOneDriveRoot }
        & (Join-Path $PSScriptRoot 'copy-builds-to-onedrive.ps1') @target
    } finally {
        if (Test-Path -LiteralPath $download) { Remove-Item -LiteralPath $download -Recurse -Force }
    }
} finally { Pop-Location }
