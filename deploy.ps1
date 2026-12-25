param(
    [ValidateSet("fast", "release")]
    [string]$Profile = "fast",
    [string]$DestDir = "D:\Publish\smooth-maow",
    [switch]$Try,
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path

if (-not $SkipBuild) {
    Write-Host "[1/4] Building smooth ($Profile)..." -ForegroundColor Cyan
    Push-Location $RepoRoot
    try {
        if ($Profile -eq "release") {
            cargo build --release
        } else {
            cargo build --profile fast
        }
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
}

$SrcExe = Join-Path $RepoRoot "target\$Profile\smooth.exe"
if (-not (Test-Path $SrcExe)) {
    throw "Built executable not found at $SrcExe"
}

New-Item -ItemType Directory -Force -Path $DestDir | Out-Null
$DestExe = Join-Path $DestDir "smooth.exe"

Write-Host "[2/4] Stopping running smooth instance (if any)..." -ForegroundColor Cyan
$running = Get-Process -Name "smooth" -ErrorAction SilentlyContinue
if ($running) {
    $quitExe = if (Test-Path $DestExe) { $DestExe } else { $SrcExe }
    try {
        & $quitExe --quit | Out-Null
    } catch {
        # Ignore if already exiting
    }
    $deadline = (Get-Date).AddSeconds(6)
    while ((Get-Date) -lt $deadline) {
        if (-not (Get-Process -Name "smooth" -ErrorAction SilentlyContinue)) {
            break
        }
        Start-Sleep -Milliseconds 150
    }
    $still = Get-Process -Name "smooth" -ErrorAction SilentlyContinue
    if ($still) {
        Write-Host "Waiting timed out; forcing remaining smooth processes to close..." -ForegroundColor Yellow
        $still | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 400
    }
}

Write-Host "[3/4] Copying $SrcExe -> $DestExe..." -ForegroundColor Cyan
Copy-Item -Path $SrcExe -Destination $DestExe -Force

Write-Host "[4/4] Starting $DestExe..." -ForegroundColor Cyan
$cmdLine = if ($Try) { "`"$DestExe`" --try" } else { "`"$DestExe`"" }
$launched = $false
try {
    $res = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{
        CommandLine      = $cmdLine
        CurrentDirectory = $DestDir
    }
    if ($res.ReturnValue -eq 0) {
        $launched = $true
    }
} catch {
    # Fallback below
}
if (-not $launched) {
    if ($Try) {
        Start-Process -FilePath $DestExe -ArgumentList "--try" -WorkingDirectory $DestDir
    } else {
        Start-Process -FilePath $DestExe -WorkingDirectory $DestDir
    }
}

Start-Sleep -Milliseconds 800
$started = Get-Process -Name "smooth" -ErrorAction SilentlyContinue
if ($started) {
    Write-Host "Smooth is running (PID: $($started.Id -join ', ')) from $DestExe" -ForegroundColor Green
} else {
    Write-Host "Warning: smooth process was not detected immediately after launch." -ForegroundColor Yellow
}
