param([ValidateSet('build', 'dev', 'check')][string]$Mode = 'build')
$ErrorActionPreference = 'Stop'
$rbxSource = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$rbxCache = Join-Path $env:LOCALAPPDATA 'RBXTools-build'
$env:PATH = (Join-Path $env:USERPROFILE '.cargo\bin') + ';' + $env:PATH
New-Item -ItemType Directory -Path $rbxCache -Force | Out-Null

# Windows redirects a packaged app's %LOCALAPPDATA%; ask where the folder really is.
Add-Type -Namespace Rbx -Name Files -MemberDefinition @'
[DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern Microsoft.Win32.SafeHandles.SafeFileHandle CreateFileW(string path, uint access, uint share, IntPtr security, uint creation, uint flags, IntPtr template);
[DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
public static extern uint GetFinalPathNameByHandleW(Microsoft.Win32.SafeHandles.SafeFileHandle file, System.Text.StringBuilder path, uint size, uint flags);
'@
$rbxFolder = [Rbx.Files]::CreateFileW($rbxCache, 0, 7, [IntPtr]::Zero, 3, 0x02000000, [IntPtr]::Zero)
$rbxReal = New-Object System.Text.StringBuilder 32768
if ([Rbx.Files]::GetFinalPathNameByHandleW($rbxFolder, $rbxReal, $rbxReal.Capacity, 0) -eq 0) { throw "Could not resolve $rbxCache." }
$rbxFolder.Close()
$rbxCache = $rbxReal.ToString() -replace '^\\\\\?\\', ''

function Sync-RbxSource([string]$Source, [string]$Destination) {
    if (Test-Path -LiteralPath $Source -PathType Container) {
        New-Item -ItemType Directory -Path $Destination -Force | Out-Null
        foreach ($rbxFile in Get-ChildItem -LiteralPath $Source -Recurse -File) {
            $rbxRelative = $rbxFile.FullName.Substring($Source.Length).TrimStart('\')
            Sync-RbxSource $rbxFile.FullName (Join-Path $Destination $rbxRelative)
        }
        # Only prune files inside this source-owned staging directory.
        foreach ($rbxFile in Get-ChildItem -LiteralPath $Destination -Recurse -File) {
            $rbxRelative = $rbxFile.FullName.Substring($Destination.Length).TrimStart('\')
            if (-not (Test-Path -LiteralPath (Join-Path $Source $rbxRelative))) {
                Remove-Item -LiteralPath $rbxFile.FullName -Force
            }
        }
    } else {
        if ((Test-Path -LiteralPath $Destination -PathType Leaf) -and
            (Get-FileHash -LiteralPath $Source).Hash -eq (Get-FileHash -LiteralPath $Destination).Hash) {
            return
        }
        New-Item -ItemType Directory -Path (Split-Path -Parent $Destination) -Force | Out-Null
        Copy-Item -LiteralPath $Source -Destination $Destination -Force
    }
}
# Build outside Documents so Windows Controlled Folder Access need not be disabled.
foreach ($rbxItem in @('Cargo.toml','Cargo.lock','.cargo','crates','assets','scripts')) {
    Sync-RbxSource (Join-Path $rbxSource $rbxItem) (Join-Path $rbxCache $rbxItem)
}
Push-Location $rbxCache
try {
    switch ($Mode) {
        'dev' { & cargo run -p rbx-desktop }
        'check' { & cargo test --workspace }
        'build' { & (Join-Path $rbxCache 'scripts\package-desktop.ps1') }
    }
    if ($LASTEXITCODE -ne 0) { throw "$Mode failed ($LASTEXITCODE)." }
    if ($Mode -eq 'build') { Write-Host "Ready: $(Join-Path $rbxCache 'release')" }
} finally { Pop-Location }
