param(
    [switch]$Deploy,
    [switch]$DebugBuild
)

$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$DistDir = Join-Path $RootDir "dist"
$OutExe = Join-Path $DistDir "Wallcraft.exe"
$DeployDir = "E:\App"
$DeployExe = Join-Path $DeployDir "Wallcraft.exe"

if (-not $env:CARGO_TARGET_DIR) {
    $env:CARGO_TARGET_DIR = "E:\Caches\cargo-target"
}

if (-not (Test-Path $DistDir)) {
    New-Item -ItemType Directory -Path $DistDir -Force | Out-Null
}

$Profile = if ($DebugBuild) { "debug" } else { "release" }
$CargoArgs = @("build", "--bin", "Wallcraft")
if (-not $DebugBuild) {
    $CargoArgs += "--release"
}

Write-Host "Building Wallcraft ($Profile)..."
Push-Location $RootDir
try {
    & cargo @CargoArgs
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build failed with exit code $LASTEXITCODE"
    }
}
finally {
    Pop-Location
}

$BuiltExe = Join-Path $env:CARGO_TARGET_DIR "$Profile\Wallcraft.exe"
if (-not (Test-Path $BuiltExe)) {
    throw "Built binary not found at $BuiltExe"
}

Copy-Item -Path $BuiltExe -Destination $OutExe -Force
$Info = Get-Item $OutExe
Write-Host ("Build OK: {0} ({1:N0} bytes, v{2})" -f $Info.FullName, $Info.Length, $Info.VersionInfo.FileVersion)

if ($Deploy) {
    if (-not (Test-Path $DeployDir)) {
        New-Item -ItemType Directory -Path $DeployDir -Force | Out-Null
    }

    Get-Process -Name "Wallcraft" -ErrorAction SilentlyContinue | ForEach-Object {
        Write-Host "Stopping running Wallcraft (PID $($_.Id))..."
        $_ | Stop-Process -Force -ErrorAction SilentlyContinue
    }
    Start-Sleep -Milliseconds 300

    if (Test-Path $DeployExe) {
        Copy-Item -Path $DeployExe -Destination "$DeployExe.bak" -Force
    }

    Copy-Item -Path $OutExe -Destination $DeployExe -Force
    Write-Host "Deployed to: $DeployExe"
}
