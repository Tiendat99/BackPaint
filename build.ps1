param(
    [switch]$Deploy,
    [switch]$DebugBuild,
    [switch]$Package,
    [string]$DeployDir = "E:\App"
)

$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$DistDir = Join-Path $RootDir "dist"
$OutExe = Join-Path $DistDir "BackPaint.exe"
$OutZip = Join-Path $DistDir "BackPaint-win64.zip"
$OutSums = Join-Path $DistDir "SHA256SUMS.txt"

if (-not $env:CARGO_TARGET_DIR) {
    if (Test-Path "E:\Caches\cargo-target") {
        $env:CARGO_TARGET_DIR = "E:\Caches\cargo-target"
    } else {
        $env:CARGO_TARGET_DIR = Join-Path $RootDir "target"
    }
}

if (-not (Test-Path $DistDir)) {
    New-Item -ItemType Directory -Path $DistDir -Force | Out-Null
}

$Profile = if ($DebugBuild) { "debug" } else { "release" }
$CargoArgs = @("build", "--bin", "BackPaint")
if (-not $DebugBuild) {
    $CargoArgs += "--release"
}

Write-Host "Building BackPaint ($Profile)..."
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

$BuiltExe = Join-Path $env:CARGO_TARGET_DIR "$Profile\BackPaint.exe"
if (-not (Test-Path $BuiltExe)) {
    throw "Built binary not found at $BuiltExe"
}

Copy-Item -Path $BuiltExe -Destination $OutExe -Force
$Info = Get-Item $OutExe
Write-Host ("Build OK: {0} ({1:N0} bytes, v{2})" -f $Info.FullName, $Info.Length, $Info.VersionInfo.FileVersion)

if ($Package) {
    $StageDir = Join-Path $DistDir "BackPaint-win64"
    if (Test-Path $StageDir) {
        Remove-Item -Path $StageDir -Recurse -Force
    }
    New-Item -ItemType Directory -Path $StageDir -Force | Out-Null
    Copy-Item -Path $OutExe -Destination (Join-Path $StageDir "BackPaint.exe") -Force
    Copy-Item -Path (Join-Path $RootDir "README.md") -Destination (Join-Path $StageDir "README.md") -Force
    Copy-Item -Path (Join-Path $RootDir "LICENSE") -Destination (Join-Path $StageDir "LICENSE") -Force

    if (Test-Path $OutZip) {
        Remove-Item -Path $OutZip -Force
    }
    Compress-Archive -Path (Join-Path $StageDir "*") -DestinationPath $OutZip -CompressionLevel Optimal
    Remove-Item -Path $StageDir -Recurse -Force

    $ZipHash = (Get-FileHash -Path $OutZip -Algorithm SHA256).Hash.ToLowerInvariant()
    $ExeHash = (Get-FileHash -Path $OutExe -Algorithm SHA256).Hash.ToLowerInvariant()
    $SumsContent = "$ZipHash  BackPaint-win64.zip`r`n$ExeHash  BackPaint.exe`r`n"
    [System.IO.File]::WriteAllText($OutSums, $SumsContent, (New-Object System.Text.UTF8Encoding($false)))

    $ZipInfo = Get-Item $OutZip
    Write-Host ("Package OK: {0} ({1:N0} bytes)" -f $ZipInfo.FullName, $ZipInfo.Length)
    Write-Host ("Checksums OK: {0}" -f $OutSums)
}

if ($Deploy) {
    $DeployExe = [System.IO.Path]::Combine($DeployDir, "BackPaint.exe")
    if (-not (Test-Path $DeployDir)) {
        New-Item -ItemType Directory -Path $DeployDir -Force | Out-Null
    }

    Get-Process -Name "BackPaint" -ErrorAction SilentlyContinue | ForEach-Object {
        Write-Host "Stopping running BackPaint (PID $($_.Id))..."
        $_ | Stop-Process -Force -ErrorAction SilentlyContinue
    }
    Start-Sleep -Milliseconds 300

    if (Test-Path $DeployExe) {
        Copy-Item -Path $DeployExe -Destination "$DeployExe.bak" -Force
    }

    Copy-Item -Path $OutExe -Destination $DeployExe -Force
    Write-Host "Deployed to: $DeployExe"
}
