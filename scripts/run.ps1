# Run the debug build with a media file (optional argument).
#
#   .\scripts\run.ps1
#   .\scripts\run.ps1 "D:\video\movie.mkv"

[CmdletBinding()]
param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$Args
)

$ErrorActionPreference = 'Stop'
$projectDir = Split-Path -Parent $PSScriptRoot
Push-Location $projectDir
try {
    & cargo run -- @Args
    exit $LASTEXITCODE
}
finally {
    Pop-Location
}
