<#
.SYNOPSIS
    Builds ShotMate for Windows: runs the tests, publishes self-contained single-file exes and zips them.

.EXAMPLE
    ./build.ps1                      # win-x64 and win-arm64 -> dist/ShotMate-win-x64.zip, dist/ShotMate-win-arm64.zip
    ./build.ps1 -Runtime win-x64     # only the 64-bit Intel/AMD build
#>
[CmdletBinding()]
param(
    [ValidateSet('win-x64', 'win-arm64')]
    [string[]]$Runtime = @('win-x64', 'win-arm64'),
    [string]$Configuration = 'Release',
    [switch]$SkipTests
)

$ErrorActionPreference = 'Stop'

$project = Join-Path $PSScriptRoot 'src/ShotMate.App/ShotMate.App.csproj'
$tests = Join-Path $PSScriptRoot 'tests/ShotMate.Core.Tests/ShotMate.Core.Tests.csproj'
$dist = Join-Path $PSScriptRoot 'dist'

if (-not $SkipTests) {
    dotnet test $tests -c $Configuration
    if ($LASTEXITCODE -ne 0) { throw 'Tests failed.' }
}

New-Item -ItemType Directory -Force -Path $dist | Out-Null

foreach ($rid in $Runtime) {
    $out = Join-Path $dist "publish-$rid"
    if (Test-Path $out) { Remove-Item $out -Recurse -Force }

    dotnet publish $project -c $Configuration -r $rid --self-contained -p:PublishSingleFile=true -o $out
    if ($LASTEXITCODE -ne 0) { throw "dotnet publish failed for $rid." }

    $zip = Join-Path $dist "ShotMate-$rid.zip"
    if (Test-Path $zip) { Remove-Item $zip }
    Compress-Archive -Path (Join-Path $out 'ShotMate.exe') -DestinationPath $zip
    Write-Host "Created $zip"
}
