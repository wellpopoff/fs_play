# Build/run helper for the Rust player.
#
#   .\scripts\build.ps1              # debug build (target/debug/fs_play.exe)
#   .\scripts\build.ps1 -Release     # release build + portable folder in dist/
#   .\scripts\build.ps1 -Release -Package
#                                    # also produce dist\fs_play-portable-x64.zip
#
# On the first run the script downloads the BtbN FFmpeg 9.1 LGPL shared build
# into <session>\tools\ffmpeg (headers, import libraries and DLLs).

[CmdletBinding()]
param(
    [switch]$Release,
    [switch]$Package
)

$ErrorActionPreference = 'Stop'

$projectDir = Split-Path -Parent $PSScriptRoot          # repository root
$sessionDir = $projectDir
$ffmpegDir = Join-Path $sessionDir 'tools\ffmpeg'
$tmpDir = Join-Path $sessionDir 'tmp'
$distDir = Join-Path $sessionDir 'dist'
$ffmpegUrl = 'https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-n9.1-latest-win64-lgpl-shared-9.1.zip'

function Write-Step([string]$text) {
    Write-Host "==> $text" -ForegroundColor Cyan
}

function Ensure-FFmpeg {
    $header = Join-Path $ffmpegDir 'include\libavcodec\avcodec.h'
    if (Test-Path $header) {
        Write-Step "FFmpeg SDK found: $ffmpegDir"
        return
    }

    New-Item -ItemType Directory -Force -Path $tmpDir, $ffmpegDir | Out-Null
    $zip = Join-Path $tmpDir 'ffmpeg-lgpl-shared.zip'
    if (-not (Test-Path $zip)) {
        Write-Step "Downloading FFmpeg LGPL shared build"
        curl.exe -L --retry 3 -o $zip $ffmpegUrl
    }

    Write-Step "Unpacking FFmpeg into $ffmpegDir"
    $extractDir = Join-Path $tmpDir 'ffmpeg-extract'
    Remove-Item -Recurse -Force $extractDir -ErrorAction SilentlyContinue
    Expand-Archive -Path $zip -DestinationPath $extractDir -Force
    $root = Get-ChildItem $extractDir -Directory | Select-Object -First 1
    if (-not $root) { throw 'unexpected FFmpeg archive layout' }
    Get-ChildItem $root.FullName | Move-Item -Destination $ffmpegDir -Force
    Remove-Item -Recurse -Force $extractDir -ErrorAction SilentlyContinue
}

function Ensure-LibClang {
    # ffmpeg-sys-next runs bindgen at build time and needs libclang.dll.
    $libclangDir = Join-Path $sessionDir 'tools\libclang'
    $dll = Join-Path $libclangDir 'clang\native\libclang.dll'
    if (Test-Path $dll) {
        Write-Step "libclang found: $dll"
        return
    }
    Write-Step "Installing libclang via pip into $libclangDir"
    python -m pip install --quiet --disable-pip-version-check --target $libclangDir libclang
    if ($LASTEXITCODE -ne 0) { throw 'pip install libclang failed (python + pip required)' }
}

Ensure-FFmpeg
Ensure-LibClang
$env:FFMPEG_DIR = $ffmpegDir
$env:LIBCLANG_PATH = Join-Path $sessionDir 'tools\libclang\clang\native'

$cargoArgs = @('build')
if ($Release) { $cargoArgs += '--release' }

Write-Step "cargo $($cargoArgs -join ' ')"
Push-Location $projectDir
try {
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
}
finally {
    Pop-Location
}

$profile = if ($Release) { 'release' } else { 'debug' }
$targetDir = Join-Path $projectDir "target\$profile"
$exe = Join-Path $targetDir 'fs_play.exe'
if (-not (Test-Path $exe)) { throw "executable not found: $exe" }

Write-Step "Binary: $exe"

if ($Release) {
    $outDir = Join-Path $distDir 'fs_play'
    if (Test-Path $outDir) { Remove-Item $outDir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    Copy-Item $exe $outDir -Force
    Copy-Item (Join-Path $ffmpegDir 'bin\*.dll') $outDir -Force
    Copy-Item (Join-Path $ffmpegDir 'LICENSE.txt') (Join-Path $outDir 'LICENSE-FFmpeg.txt') -Force
    foreach ($docName in @('README.md', 'README.ru.md')) {
        $doc = Join-Path $sessionDir $docName
        if (Test-Path $doc) {
            Copy-Item $doc (Join-Path $outDir $docName) -Force
        }
    }
    foreach ($helpName in @('HELP.html', 'HELP.txt', 'HELP.en.html', 'HELP.en.txt')) {
        $helpFile = Join-Path $sessionDir "docs\$helpName"
        if (Test-Path $helpFile) {
            Copy-Item $helpFile $outDir -Force
        }
    }
    $screenshots = Join-Path $sessionDir 'docs\images'
    if (Test-Path $screenshots) {
        $imagesOut = Join-Path $outDir 'docs\images'
        New-Item -ItemType Directory -Force -Path $imagesOut | Out-Null
        Copy-Item (Join-Path $screenshots '*') $imagesOut -Recurse -Force
    }
    Write-Step "Portable folder: $outDir"

    if ($Package) {
        $zipPath = Join-Path $distDir 'fs_play-portable-x64.zip'
        Remove-Item $zipPath -ErrorAction SilentlyContinue
        Compress-Archive -Path (Join-Path $outDir '*') -DestinationPath $zipPath
        Write-Step "Archive: $zipPath"
    }
}
