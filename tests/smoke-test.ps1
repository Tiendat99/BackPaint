param(
    [string]$ExePath = (Join-Path (Split-Path -Parent $PSScriptRoot) "dist\BackPaint.exe")
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

if (-not (Test-Path $ExePath)) {
    throw "Exe not found: $ExePath"
}

$CargoToml = Get-Content (Join-Path (Split-Path -Parent $PSScriptRoot) "Cargo.toml") -Raw -Encoding UTF8
if ($CargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
    $ExpectedVersion = $Matches[1]
} else {
    throw "Could not parse version from Cargo.toml"
}
$ExpectedVersionRegex = [regex]::Escape($ExpectedVersion)

$Passed = 0
$Failed = 0

function Assert-True($Name, $Condition, $Detail = "") {
    if ($Condition) {
        Write-Host "  [PASS] $Name"
        $script:Passed++
    } else {
        Write-Host "  [FAIL] $Name - $Detail"
        $script:Failed++
    }
}

function Invoke-Exe($ArgsList) {
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $ExePath
    $psi.Arguments = $ArgsList
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = [System.Text.Encoding]::UTF8
    $psi.StandardErrorEncoding = [System.Text.Encoding]::UTF8
    $p = [System.Diagnostics.Process]::Start($psi)
    $stdout = $p.StandardOutput.ReadToEnd()
    $stderr = $p.StandardError.ReadToEnd()
    $p.WaitForExit(15000) | Out-Null
    return [PSCustomObject]@{
        ExitCode = $p.ExitCode
        StdOut   = $stdout.Trim()
        StdErr   = $stderr.Trim()
    }
}

$TmpRoot = Join-Path $env:TEMP ("backpaint_smoke_" + [Guid]::NewGuid().ToString("N"))
$DataDir = Join-Path $TmpRoot "data"
$LocalImgDir = Join-Path $TmpRoot "images"
$OutImg = Join-Path $TmpRoot "out\backpaint_current.jpg"
New-Item -ItemType Directory -Path $DataDir, $LocalImgDir -Force | Out-Null

try {
    function New-TestImage($FilePath, $Format, $Color) {
        $bmp = New-Object System.Drawing.Bitmap 800, 450
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.Clear($Color)
        $g.Dispose()
        $bmp.Save($FilePath, $Format)
        $bmp.Dispose()
    }
    New-TestImage (Join-Path $LocalImgDir "01_red.png")   ([System.Drawing.Imaging.ImageFormat]::Png)  ([System.Drawing.Color]::DarkRed)
    New-TestImage (Join-Path $LocalImgDir "02_green.jpg") ([System.Drawing.Imaging.ImageFormat]::Jpeg) ([System.Drawing.Color]::DarkGreen)
    New-TestImage (Join-Path $LocalImgDir "03_blue.bmp")  ([System.Drawing.Imaging.ImageFormat]::Bmp)  ([System.Drawing.Color]::DarkBlue)

    $env:BACKPAINT_DATA_DIR = $DataDir
    $env:BACKPAINT_OUTPUT_PATH = $OutImg
    $env:BACKPAINT_SKIP_OS = "1"

    Write-Host "=== BackPaint Smoke Test: $ExePath ==="

    $rHelp = Invoke-Exe "--help"
    Assert-True "CLI --help outputs BackPaint v$ExpectedVersion and new flags" ($rHelp.ExitCode -eq 0 -and $rHelp.StdOut -match "BackPaint" -and $rHelp.StdOut -match "v$ExpectedVersionRegex" -and $rHelp.StdOut -match "--forward" -and $rHelp.StdOut -match "--check-update" -and $rHelp.StdOut -match "--update" -and $rHelp.StdOut -match "--cleanup-legacy") "exit=$($rHelp.ExitCode) out=$($rHelp.StdOut)"

    $rCleanup = Invoke-Exe "--cleanup-legacy"
    $cleanupJson = $rCleanup.StdOut | ConvertFrom-Json
    Assert-True "CLI --cleanup-legacy returns valid JSON in skip-os mode" ($rCleanup.ExitCode -eq 0 -and $null -ne $cleanupJson -and @($cleanupJson.removedHkcuMenus).Count -eq 0 -and @($cleanupJson.removedTasks).Count -eq 0) "exit=$($rCleanup.ExitCode) out=$($rCleanup.StdOut)"

    $seedCfg = @{
        Source = 2
        Topics = "nature"
        LocalFolder = $LocalImgDir
        LocalRandom = $false
        LastLocalIndex = -1
        Resolution = "1920x1080"
        FitStyle = "Fill"
        SetLockScreen = $false
    } | ConvertTo-Json -Compress
    [System.IO.File]::WriteAllText((Join-Path $DataDir "config.json"), $seedCfg, (New-Object System.Text.UTF8Encoding($false)))

    $r1 = Invoke-Exe "--next"
    Assert-True "CLI --next #1 succeeds" ($r1.ExitCode -eq 0 -and (Test-Path $OutImg)) "exit=$($r1.ExitCode) out=$($r1.StdOut)"
    $cfg1 = Get-Content (Join-Path $DataDir "config.json") -Raw -Encoding UTF8 | ConvertFrom-Json
    Assert-True "Sequential index -> 0" ($cfg1.LastLocalIndex -eq 0) "got $($cfg1.LastLocalIndex)"

    $r2 = Invoke-Exe "--next"
    Assert-True "CLI --next #2 succeeds" ($r2.ExitCode -eq 0 -and (Test-Path $OutImg)) "exit=$($r2.ExitCode)"
    $cfg2 = Get-Content (Join-Path $DataDir "config.json") -Raw -Encoding UTF8 | ConvertFrom-Json
    Assert-True "Sequential index -> 1" ($cfg2.LastLocalIndex -eq 1) "got $($cfg2.LastLocalIndex)"

    $r3 = Invoke-Exe "--next"
    Assert-True "CLI --next #3 succeeds" ($r3.ExitCode -eq 0 -and (Test-Path $OutImg)) "exit=$($r3.ExitCode)"
    $cfg3 = Get-Content (Join-Path $DataDir "config.json") -Raw -Encoding UTF8 | ConvertFrom-Json
    Assert-True "Sequential index -> 2" ($cfg3.LastLocalIndex -eq 2) "got $($cfg3.LastLocalIndex)"

    $rStatus = Invoke-Exe "--status"
    $status = $rStatus.StdOut | ConvertFrom-Json
    Assert-True "CLI --status valid JSON" ($rStatus.ExitCode -eq 0 -and $null -ne $status -and $status.wallpaperExists -eq $true) "exit=$($rStatus.ExitCode) raw=$($rStatus.StdOut)"
    Assert-True "App name is BackPaint v$ExpectedVersion" ($status.appName -eq "BackPaint" -and $status.version -eq $ExpectedVersion) "got $($status.appName) $($status.version)"
    Assert-True "Status exposes legacy cleanup arrays" ($null -ne $status.PSObject.Properties["legacyHkcuMenus"] -and $null -ne $status.PSObject.Properties["legacyHklmMenus"] -and $null -ne $status.PSObject.Properties["legacyTasks"]) "missing legacy fields"
    Assert-True "History tracks 03_blue.bmp" ($status.currentHistory.SourceLabel -eq "Local: 03_blue.bmp") "got $($status.currentHistory.SourceLabel)"
    Assert-True "Palette extracted" ($null -ne $status.currentHistory.DominantColors -and @($status.currentHistory.DominantColors).Count -ge 1) "got $($status.currentHistory.DominantColors)"

    $rPrev = Invoke-Exe "--prev"
    Assert-True "CLI --prev succeeds" ($rPrev.ExitCode -eq 0) "exit=$($rPrev.ExitCode)"
    $statusPrev = (Invoke-Exe "--status").StdOut | ConvertFrom-Json
    Assert-True "History stepped back to 02_green.jpg" ($statusPrev.currentHistory.SourceLabel -eq "Local: 02_green.jpg") "got $($statusPrev.currentHistory.SourceLabel)"
    Assert-True "canStepForward=true after --prev" ($statusPrev.canStepForward -eq $true) "got $($statusPrev.canStepForward)"

    $rFwd = Invoke-Exe "--forward"
    Assert-True "CLI --forward succeeds" ($rFwd.ExitCode -eq 0) "exit=$($rFwd.ExitCode)"
    $statusFwd = (Invoke-Exe "--status").StdOut | ConvertFrom-Json
    Assert-True "History stepped forward to 03_blue.bmp" ($statusFwd.currentHistory.SourceLabel -eq "Local: 03_blue.bmp") "got $($statusFwd.currentHistory.SourceLabel)"

    $rApply = Invoke-Exe ("--apply `"" + (Join-Path $LocalImgDir "01_red.png") + "`"")
    Assert-True "CLI --apply succeeds" ($rApply.ExitCode -eq 0) "exit=$($rApply.ExitCode)"

    $logText = Get-Content (Join-Path $DataDir "backpaint.log") -Raw -Encoding UTF8
    Assert-True "Log records actions in backpaint.log" ($logText -match "Local: 01_red\.png" -and $logText -match "Local: 03_blue\.bmp" -and $logText -match "Local: 02_green\.jpg") "log=$logText"

    $badCfg = @{
        Source = 2
        LocalFolder = (Join-Path $TmpRoot "does_not_exist")
        LocalRandom = $true
        LastLocalIndex = -1
        Resolution = "Auto"
        FitStyle = "Fill"
        SetLockScreen = $false
    } | ConvertTo-Json -Compress
    [System.IO.File]::WriteAllText((Join-Path $DataDir "config.json"), $badCfg, (New-Object System.Text.UTF8Encoding($false)))
    $rBad = Invoke-Exe "--next"
    Assert-True "Missing folder fails with exit 1" ($rBad.ExitCode -eq 1) "exit=$($rBad.ExitCode)"

    $smallDir = Join-Path $TmpRoot "small"
    New-Item -ItemType Directory -Path $smallDir -Force | Out-Null
    $tinyBmp = New-Object System.Drawing.Bitmap 64, 64
    $tinyBmp.Save((Join-Path $smallDir "tiny.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $tinyBmp.Dispose()
    $smallCfg = @{
        Source = 2
        LocalFolder = $smallDir
        LocalRandom = $true
        LastLocalIndex = -1
        Resolution = "Auto"
        FitStyle = "Fill"
        SetLockScreen = $false
    } | ConvertTo-Json -Compress
    [System.IO.File]::WriteAllText((Join-Path $DataDir "config.json"), $smallCfg, (New-Object System.Text.UTF8Encoding($false)))
    $rSmall = Invoke-Exe "--next"
    Assert-True "Too-small image rejected cleanly" ($rSmall.ExitCode -eq 1) "exit=$($rSmall.ExitCode)"

    $strayTmp = Get-ChildItem -Path $TmpRoot -Recurse -Filter "*.tmp*" -ErrorAction SilentlyContinue
    Assert-True "No stray .tmp files" ($null -eq $strayTmp -or @($strayTmp).Count -eq 0) "found=$($strayTmp | Select-Object -ExpandProperty FullName)"

    $histFiles = Get-ChildItem -Path (Join-Path $DataDir "history") -Filter "*.jpg"
    Assert-True "History images saved (4 files)" (@($histFiles).Count -eq 4) "count=$(@($histFiles).Count)"
}
finally {
    Remove-Item Env:\BACKPAINT_DATA_DIR -ErrorAction SilentlyContinue
    Remove-Item Env:\BACKPAINT_OUTPUT_PATH -ErrorAction SilentlyContinue
    Remove-Item Env:\BACKPAINT_SKIP_OS -ErrorAction SilentlyContinue
    if (Test-Path $TmpRoot) {
        Remove-Item -Path $TmpRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}

Write-Host "`nSmoke Test Summary: $Passed passed, $Failed failed."
if ($Failed -gt 0) {
    exit 1
}
exit 0
