param(
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$Dist = Join-Path $Root "dist"
$DistBin = Join-Path $Dist "bin"

if (-not $SkipBuild) {
    Push-Location $Root
    try {
        cargo build --release
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release failed with exit code $LASTEXITCODE"
        }
    } finally {
        Pop-Location
    }
}

New-Item -ItemType Directory -Force -Path $DistBin | Out-Null

$ExeSrc = Join-Path $Root "target\release\rtsp-streamer.exe"
if (-not (Test-Path $ExeSrc)) {
    throw "Missing $ExeSrc. Run without -SkipBuild first."
}
Copy-Item $ExeSrc (Join-Path $Dist "rtsp-streamer.exe") -Force

$MtxSrc = Join-Path $Root "bin\mediamtx.exe"
if (-not (Test-Path $MtxSrc)) {
    throw "Missing $MtxSrc."
}
Copy-Item $MtxSrc (Join-Path $DistBin "mediamtx.exe") -Force

function Find-ToolPath([string]$ExeName) {
    foreach ($dir in @("C:\ffmpeg", "C:\ffmpeg\bin")) {
        $p = Join-Path $dir $ExeName
        if (Test-Path $p) { return $p }
    }
    $cmd = Get-Command $ExeName -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    return $null
}

foreach ($tool in @("ffmpeg.exe", "ffprobe.exe")) {
    $src = Find-ToolPath $tool
    if (-not $src) {
        throw "Missing $tool in C:\ffmpeg or PATH."
    }
    Copy-Item $src (Join-Path $DistBin $tool) -Force

    $srcDir = Split-Path -Parent $src
    Get-ChildItem -Path $srcDir -Filter "*.dll" -ErrorAction SilentlyContinue | ForEach-Object {
        Copy-Item $_.FullName (Join-Path $DistBin $_.Name) -Force
    }
}

$ReadmeSrc = Join-Path $Root "README.md"
if (Test-Path $ReadmeSrc) {
    Copy-Item $ReadmeSrc (Join-Path $Dist "README.md") -Force
}

$ImagesSrc = Join-Path $Root "docs\images"
if (Test-Path $ImagesSrc) {
    $DistImages = Join-Path $Dist "docs\images"
    New-Item -ItemType Directory -Force -Path $DistImages | Out-Null
    Copy-Item (Join-Path $ImagesSrc "*") $DistImages -Force
}

Write-Output "Portable package created at: $Dist"
Get-ChildItem $Dist -Recurse -File | Select-Object FullName, Length
