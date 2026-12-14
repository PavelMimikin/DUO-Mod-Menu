param(
    [Parameter(Mandatory=$true)] [ValidatePattern('^v[0-9]+\.[0-9]+\.[0-9]+$')] [string]$Version,
    [string]$ProjectRoot = (Split-Path -Parent $PSScriptRoot),
    [string]$Cloudflared = '',
    [switch]$Publish
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $ProjectRoot).Path
if (!(Test-Path -LiteralPath (Join-Path $root 'Cargo.toml'))) { throw 'Set -ProjectRoot to the DUO Rust repository.' }
if (!(Test-Path -LiteralPath (Join-Path $root 'config\rvas.json'))) { throw 'config/rvas.json is missing.' }
$out = Join-Path $root ('dist\' + $Version)
if (Test-Path -LiteralPath $out) { throw "Output already exists: $out. Choose a new version or move the previous output." }
if ($Publish) {
    Push-Location $root
    try {
        $tagCommit = & git rev-parse --verify "${Version}^{commit}"
        if ($LASTEXITCODE -ne 0) { throw 'Create the matching source tag first.' }
        $head = & git rev-parse HEAD
        if ($LASTEXITCODE -ne 0 -or $head -ne $tagCommit) { throw 'HEAD does not match the release tag.' }
        $changes = & git status --porcelain --untracked-files=normal
        if ($LASTEXITCODE -ne 0 -or $changes) { throw 'Commit source changes before publishing.' }
    } finally { Pop-Location }
}
$stage = Join-Path ([System.IO.Path]::GetTempPath()) ('duo-release-' + [guid]::NewGuid().ToString('N'))
try {
    Push-Location $root
    try {
        & rustup target add x86_64-pc-windows-gnu
        if ($LASTEXITCODE -ne 0) { throw 'rustup failed' }
        & cargo build --locked --release --target x86_64-pc-windows-gnu -p vicelink-mp
        if ($LASTEXITCODE -ne 0) { throw 'Rust build failed. No release was created.' }
    } finally { Pop-Location }
    $dll = Join-Path $root 'target\x86_64-pc-windows-gnu\release\ViceLink.dll'
    if (!(Test-Path -LiteralPath $dll)) { throw 'ViceLink.dll not found after build' }
    New-Item -ItemType Directory -Path (Join-Path $stage 'mods\ViceLink') -Force | Out-Null
    Copy-Item -LiteralPath $dll -Destination (Join-Path $stage 'mods\ViceLink.dll')
    Copy-Item -LiteralPath (Join-Path $root 'config\rvas.json') -Destination (Join-Path $stage 'mods\ViceLink\rvas.json')
    foreach ($name in @('LICENSE','LICENSES','AUTHORS.md','NOTICE.md','LICENSE-ATTRIBUTION.md')) {
        $p = Join-Path $root $name
        if (Test-Path -LiteralPath $p) { Copy-Item -LiteralPath $p -Destination $stage -Recurse }
    }
    if ($Cloudflared) { Copy-Item -LiteralPath $Cloudflared -Destination (Join-Path $stage 'mods\ViceLink\cloudflared.exe') }
    New-Item -ItemType Directory -Path $out -Force | Out-Null
    $zip = Join-Path $out 'DUO-Windows-x64.zip'
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip -CompressionLevel Optimal
    Push-Location $PSScriptRoot
    $oldGOOS = $env:GOOS; $oldGOARCH = $env:GOARCH; $oldCGO = $env:CGO_ENABLED
    try {
        $env:GOOS='windows'; $env:GOARCH='amd64'; $env:CGO_ENABLED='0'
        & go build -trimpath '-ldflags=-H=windowsgui -s -w' -o (Join-Path $out 'DUO-Launcher.exe') .
        if ($LASTEXITCODE -ne 0) { throw 'Launcher build failed' }
    } finally {
        $env:GOOS=$oldGOOS; $env:GOARCH=$oldGOARCH; $env:CGO_ENABLED=$oldCGO
        Pop-Location
    }
    $sums = foreach ($name in @('DUO-Windows-x64.zip','DUO-Launcher.exe')) {
        $hash = (Get-FileHash -LiteralPath (Join-Path $out $name) -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $name"
    }
    $sums | Set-Content -LiteralPath (Join-Path $out 'SHA256SUMS.txt') -Encoding ascii
    Write-Host "Built: $out"
    if ($Publish) {
        Write-Host 'Publishing to PavelMimikin/DUO-Mod-Menu. The source tag must already exist and must match this build.'
        & gh release create $Version --repo 'PavelMimikin/DUO-Mod-Menu' --verify-tag --latest --title "DUO $Version" --generate-notes $zip (Join-Path $out 'DUO-Launcher.exe') (Join-Path $out 'SHA256SUMS.txt')
        if ($LASTEXITCODE -ne 0) { throw 'GitHub publishing failed. Local files are available.' }
    }
} finally { if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force } }
