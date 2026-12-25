# Build/run helper for the Rust player.
#
#   .\scripts\build.ps1                     # debug x64 build (target/debug/fs_play.exe)
#   .\scripts\build.ps1 -Release            # release x64 build + portable folder in dist/
#   .\scripts\build.ps1 -Release -Package
#                                           # also produce dist\fs_play-portable-x64.zip
#   .\scripts\build.ps1 -Arch x86 -Release -Package
#                                           # 32-bit build: dist\fs_play-x86, portable-x86.zip
#
# For x64 the script downloads the BtbN FFmpeg 9.1 LGPL shared build into
# tools\ffmpeg. For x86 it builds FFmpeg 9.1 from source into tools\ffmpeg-x86
# (see scripts\build-ffmpeg-x86.ps1).

[CmdletBinding()]
param(
    [ValidateSet('x64', 'x86')]
    [string]$Arch = 'x64',
    [switch]$Release,
    [switch]$Package
)

$ErrorActionPreference = 'Stop'

$projectDir = Split-Path -Parent $PSScriptRoot          # repository root
$sessionDir = $projectDir
$isX86 = $Arch -eq 'x86'
$targetTriple = if ($isX86) { 'i686-pc-windows-msvc' } else { 'x86_64-pc-windows-msvc' }
$ffmpegSubdir = if ($isX86) { 'tools\ffmpeg-x86' } else { 'tools\ffmpeg' }
$ffmpegDir = Join-Path $sessionDir $ffmpegSubdir
$tmpDir = Join-Path $sessionDir 'tmp'
$distDir = Join-Path $sessionDir 'dist'
$ffmpegFallbackUrl = 'https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/autobuild-2026-12-24-14-01/ffmpeg-n9.1-58-gdc3fa0e87b-win64-lgpl-shared-9.1.zip'

function Write-Step([string]$text) {
    Write-Host "==> $text" -ForegroundColor Cyan
}

function Resolve-FFmpegUrl {
    try {
        $headers = @{ 'User-Agent' = 'fs_play-build' }
        if ($env:GITHUB_TOKEN) { $headers['Authorization'] = "Bearer $($env:GITHUB_TOKEN)" }
        $release = Invoke-RestMethod -Uri 'https://api.github.com/repos/BtbN/FFmpeg-Builds/releases/latest' -Headers $headers -TimeoutSec 30
        $asset = $release.assets | Where-Object { $_.name -match 'win64-lgpl-shared-9\.1\.zip$' } | Select-Object -First 1
        if ($asset) { return $asset.browser_download_url }
    }
    catch {
        Write-Warning "cannot resolve latest FFmpeg release: $($_.Exception.Message)"
    }
    return $ffmpegFallbackUrl
}

function Ensure-FFmpeg {
    $header = Join-Path $ffmpegDir 'include\libavcodec\avcodec.h'
    if ($isX86) {
        & (Join-Path $PSScriptRoot 'build-ffmpeg-x86.ps1')
        $avutilHeader = Join-Path $ffmpegDir 'include\libavutil\avutil.h'
        if (-not (Test-Path $header) -or -not (Test-Path $avutilHeader)) {
            throw 'FFmpeg x86 SDK was not created'
        }
        return
    }
    if (Test-Path $header) {
        Write-Step "FFmpeg SDK found: $ffmpegDir"
        return
    }

    New-Item -ItemType Directory -Force -Path $tmpDir, $ffmpegDir | Out-Null
    $zip = Join-Path $tmpDir 'ffmpeg-lgpl-shared.zip'
    if (-not (Test-Path $zip)) {
        $ffmpegUrl = Resolve-FFmpegUrl
        Write-Step "Downloading FFmpeg LGPL shared build"
        curl.exe -L --fail --retry 3 -o $zip $ffmpegUrl
        if ($LASTEXITCODE -ne 0) { throw 'cannot download FFmpeg' }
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
if ($isX86) {
    & rustup target add $targetTriple | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "rustup target add $targetTriple failed" }
    $cargoArgs += @('--target', $targetTriple)
}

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
$targetDir = if ($isX86) {
    Join-Path $projectDir "target\$targetTriple\$profile"
} else {
    Join-Path $projectDir "target\$profile"
}
$exe = Join-Path $targetDir 'fs_play.exe'
if (-not (Test-Path $exe)) { throw "executable not found: $exe" }

Write-Step "Binary: $exe"

if ($Release) {
    $outSubdir = if ($isX86) { 'fs_play-x86' } else { 'fs_play' }
    $outDir = Join-Path $distDir $outSubdir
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
        $zipName = if ($isX86) { 'fs_play-portable-x86.zip' } else { 'fs_play-portable-x64.zip' }
        $zipPath = Join-Path $distDir $zipName
        Remove-Item $zipPath -ErrorAction SilentlyContinue
        Compress-Archive -Path (Join-Path $outDir '*') -DestinationPath $zipPath
        Write-Step "Archive: $zipPath"
    }
}
