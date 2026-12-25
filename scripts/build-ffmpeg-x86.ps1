# Build a 32-bit (x86) LGPL shared FFmpeg 9.1 SDK for MSVC into tools\ffmpeg-x86.
#
# BtbN FFmpeg-Builds (used for x64) does not publish win32 builds, so this
# script downloads FFmpeg 9.1 sources and builds them with MSVC x86 inside a
# portable MSYS2 installation (only make/nasm/diffutils are installed).
#
# Usage: .\scripts\build-ffmpeg-x86.ps1

[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

$projectDir = Split-Path -Parent $PSScriptRoot
$toolsDir = Join-Path $projectDir 'tools'
$tmpDir = Join-Path $projectDir 'tmp'
$msysDir = Join-Path $toolsDir 'msys64'
$ffmpegDir = Join-Path $toolsDir 'ffmpeg-x86'
$msys2Url = 'https://github.com/msys2/msys2-installer/releases/latest/download/msys2-base-x86_64-latest.sfx.exe'
$ffmpegUrl = 'https://ffmpeg.org/releases/ffmpeg-9.1.tar.xz'
$requiredDlls = @(
    'avcodec-63.dll', 'avdevice-63.dll', 'avfilter-12.dll', 'avformat-63.dll',
    'avutil-61.dll', 'swresample-7.dll', 'swscale-10.dll'
)
$requiredLibs = @(
    'avcodec.lib', 'avdevice.lib', 'avfilter.lib', 'avformat.lib',
    'avutil.lib', 'swresample.lib', 'swscale.lib'
)

function Write-Step([string]$text) {
    Write-Host "==> $text" -ForegroundColor Cyan
}

function Test-FfmpegSdkCore {
    if (-not (Test-Path (Join-Path $ffmpegDir 'include\libavcodec\avcodec.h'))) { return $false }
    if (-not (Test-Path (Join-Path $ffmpegDir 'include\libavutil\avutil.h'))) { return $false }
    foreach ($dll in $requiredDlls) {
        if (-not (Test-Path (Join-Path $ffmpegDir "bin\$dll"))) { return $false }
    }
    return $true
}

function Test-FfmpegSdk {
    if (-not (Test-FfmpegSdkCore)) { return $false }
    foreach ($lib in $requiredLibs) {
        if (-not (Test-Path (Join-Path $ffmpegDir "lib\$lib"))) { return $false }
    }
    return $true
}

function To-MsysPath([string]$path) {
    $full = [System.IO.Path]::GetFullPath($path) -replace '\\', '/'
    if ($full -match '^([A-Za-z]):/(.*)$') {
        return '/' + $Matches[1].ToLowerInvariant() + '/' + $Matches[2]
    }
    return $full
}

if (Test-FfmpegSdk) {
    Write-Step "FFmpeg x86 SDK found: $ffmpegDir"
    return
}

New-Item -ItemType Directory -Force -Path $toolsDir, $tmpDir | Out-Null

# 1. Portable MSYS2 (only build tools, no compiler toolchain needed).
if (-not (Test-Path (Join-Path $msysDir 'usr\bin\bash.exe'))) {
    $sfx = Join-Path $tmpDir 'msys2-base.sfx.exe'
    if (-not (Test-Path $sfx)) {
        Write-Step 'Downloading portable MSYS2'
        & curl.exe -L --retry 3 -o $sfx $msys2Url
        if ($LASTEXITCODE -ne 0) { throw 'cannot download MSYS2' }
    }
    Write-Step "Extracting MSYS2 into $msysDir"
    Push-Location $projectDir
    try {
        & $sfx x -y "-o$toolsDir" | Out-Null
        if ($LASTEXITCODE -ne 0) { throw 'cannot extract MSYS2' }
    }
    finally {
        Pop-Location
    }
}

$msysBash = Join-Path $msysDir 'usr\bin\bash.exe'
if (-not (Test-Path $msysBash)) { throw "MSYS2 bash not found: $msysBash" }

$env:MSYSTEM = 'MSYS'
$needPackages = @('make.exe', 'nasm.exe', 'diff.exe') |
    Where-Object { -not (Test-Path (Join-Path $msysDir "usr\bin\$_")) }
if ($needPackages.Count -gt 0) {
    Write-Step 'Installing make, nasm, diffutils into portable MSYS2'
    & $msysBash -lc 'pacman -Sy --noconfirm make nasm diffutils'
    if ($LASTEXITCODE -ne 0) { throw 'pacman failed to install build tools' }
}

# 2. FFmpeg 9.1 source.
$sourceDir = Join-Path $tmpDir 'ffmpeg-src\ffmpeg-9.1'
if (-not (Test-Path (Join-Path $sourceDir 'configure'))) {
    $archive = Join-Path $tmpDir 'ffmpeg-9.1.tar.xz'
    if (-not (Test-Path $archive)) {
        Write-Step 'Downloading FFmpeg 9.1 sources'
        & curl.exe -L --retry 3 -o $archive $ffmpegUrl
        if ($LASTEXITCODE -ne 0) { throw 'cannot download FFmpeg sources' }
    }
    New-Item -ItemType Directory -Force -Path (Join-Path $tmpDir 'ffmpeg-src') | Out-Null
    Write-Step 'Extracting FFmpeg sources'
    & tar.exe -xf $archive -C (Join-Path $tmpDir 'ffmpeg-src')
    if ($LASTEXITCODE -ne 0) { throw 'cannot extract FFmpeg sources' }
}

# Localized MSVC banners can make configure's `grep -q ^Microsoft` fail;
# match "Microsoft" anywhere in the banner instead.
$configure = Join-Path $sourceDir 'configure'
$text = [System.IO.File]::ReadAllText($configure)
$patched = $text.Replace('grep -q ^Microsoft', 'grep -qi Microsoft').Replace('grep ^Microsoft', 'grep -i Microsoft')
if ($patched -ne $text) {
    [System.IO.File]::WriteAllText($configure, $patched, [System.Text.UTF8Encoding]::new($false))
}

# 3. Locate vcvarsall.bat (x86 tools are part of the C++ build tools workload).
$vcvars = $null
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
if (Test-Path $vswhere) {
    $found = & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -find 'VC\Auxiliary\Build\vcvarsall.bat' 2>$null
    $vcvars = @($found | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1)
    if ($vcvars.Count -gt 0) { $vcvars = $vcvars[0] } else { $vcvars = $null }
}
if (-not $vcvars) {
    $roots = @("${env:ProgramFiles}\Microsoft Visual Studio", "${env:ProgramFiles(x86)}\Microsoft Visual Studio")
    foreach ($root in $roots) {
        if (-not (Test-Path $root)) { continue }
        $hit = Get-ChildItem $root -Recurse -Filter 'vcvarsall.bat' -ErrorAction SilentlyContinue |
            Select-Object -First 1
        if ($hit) { $vcvars = $hit.FullName; break }
    }
}
if (-not $vcvars) { throw 'vcvarsall.bat not found (Visual Studio C++ build tools required)' }
Write-Step "Using MSVC environment: $vcvars"

# 4. Configure, build and install FFmpeg x86 with MSVC.
$srcMsys = To-MsysPath $sourceDir
$prefixMsys = To-MsysPath $ffmpegDir
$jobs = [Math]::Max(1, [Environment]::ProcessorCount)
$buildBat = Join-Path $tmpDir 'build-ffmpeg-x86.bat'
$buildSh = Join-Path $tmpDir 'build-ffmpeg-x86.sh'
$buildShMsys = To-MsysPath $buildSh
# Put the portable MSYS2 tools first: Git for Windows also ships MSYS2
# coreutils in PATH, and its sed does not strip the symbol addresses produced
# by dumpbin in compat/windows/makedef (leaving the generated .def empty).
# mslink locates MSVC's link.exe via the directory of cl, so /usr/bin/link
# does not shadow it. The shell script lives in a file and receives paths as
# arguments so repository paths containing spaces work.
$script = @(
    '#!/bin/sh'
    'set -e'
    'export PATH=/usr/bin:$PATH'
    'cd "$1"'
    './configure --toolchain=msvc --arch=x86 --target-os=win32 --prefix="$2" --enable-shared --disable-static --disable-gpl --disable-doc --disable-programs'
    '/usr/bin/make -j"$3"'
    '/usr/bin/make INSTALL=/usr/bin/install install'
) -join "`n"
[System.IO.File]::WriteAllText($buildSh, $script + "`n", [System.Text.Encoding]::ASCII)
$bat = @(
    '@echo off'
    "call `"$vcvars`" amd64_x86"
    'set MSYSTEM=MSYS'
    'set VSLANG=1033'
    'set MSYS2_ARG_CONV_EXCL=*'
    "`"$msysBash`" `"$buildShMsys`" `"$srcMsys`" `"$prefixMsys`" $jobs"
) -join "`r`n"
[System.IO.File]::WriteAllText($buildBat, $bat, [System.Text.Encoding]::ASCII)

Write-Step 'Building FFmpeg 9.1 x86 (LGPL shared)'
& cmd.exe /c $buildBat
if ($LASTEXITCODE -ne 0) { throw "FFmpeg x86 build failed with exit code $LASTEXITCODE" }

if (-not (Test-FfmpegSdkCore)) {
    throw "FFmpeg x86 build did not install headers and DLLs into $ffmpegDir"
}

# MSVC installs import libraries into bin; the Rust build expects them in lib.
New-Item -ItemType Directory -Force -Path (Join-Path $ffmpegDir 'lib') | Out-Null
Copy-Item (Join-Path $ffmpegDir 'bin\*.lib') (Join-Path $ffmpegDir 'lib') -Force
Copy-Item (Join-Path $sourceDir 'COPYING.LGPLv2.1') (Join-Path $ffmpegDir 'LICENSE.txt') -Force

if (-not (Test-FfmpegSdk)) {
    throw "FFmpeg x86 build did not install a complete SDK into $ffmpegDir"
}

Write-Step "FFmpeg x86 SDK ready: $ffmpegDir"
