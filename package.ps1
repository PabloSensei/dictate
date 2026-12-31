# Builds the release zips that people download from GitHub Releases. Run from PowerShell:
#   .\package.ps1
# Output: target\dist\dictate-v<version>-windows-x64.zip plus a .sha256 next to it.
# The models are downloaded into models\tinyasr and bundled in the zip.
$ErrorActionPreference = "Stop"

$root = $PSScriptRoot
$version = (Select-String -Path (Join-Path $root "Cargo.toml") -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
$dist = Join-Path $root "target\dist"
New-Item -ItemType Directory -Force $dist | Out-Null

& (Join-Path $root "download-models.ps1")

$env:CARGO_TARGET_DIR = Join-Path $root "target\package"
$oldRustFlags = $env:RUSTFLAGS
$env:RUSTFLAGS = "$oldRustFlags -C target-feature=+crt-static".Trim()
try {
    & (Join-Path $root "build.ps1") build
} finally {
    if ($oldRustFlags) { $env:RUSTFLAGS = $oldRustFlags } else { Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue }
}

$name = "dictate-v$version-windows-x64"
$stage = Join-Path $dist $name
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage, (Join-Path $stage "models\tinyasr") | Out-Null
foreach ($exe in "dictate.exe", "dictate-bench.exe") {
    Copy-Item (Join-Path $env:CARGO_TARGET_DIR "release\$exe") $stage
}
Copy-Item (Join-Path $root "models\tinyasr\*") (Join-Path $stage "models\tinyasr")
foreach ($f in "LICENSE") { Copy-Item (Join-Path $root $f) $stage }
Copy-Item (Join-Path $root "vendor\tinyasr\LICENSE") (Join-Path $stage "LICENSE-APACHE-2.0.txt")
Copy-Item (Join-Path $root "dist\README.txt") $stage
Copy-Item (Join-Path $root "dist\THIRD-PARTY-NOTICES.txt") $stage

function New-ReleaseZip([string]$zipName, [string]$folder) {
    $zip = Join-Path $dist "$zipName.zip"
    Remove-Item $zip -ErrorAction SilentlyContinue
    Push-Location $dist
    try { tar.exe -a -c -f "$zipName.zip" $folder } finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { throw "zip failed" }
    $hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
    Set-Content -Path "$zip.sha256" -Value "$hash  $zipName.zip" -NoNewline -Encoding ascii
    Write-Host ("{0}  {1:N0} MB  {2}" -f $zipName, ((Get-Item $zip).Length / 1MB), $hash)
}

New-ReleaseZip $name $name

# Only so that 0.3.0 can update itself (it looks for -cuda.zip / -cpu.zip); drop later.
foreach ($suffix in "-cuda", "-cpu") {
    $alias = "dictate-v$version-windows-x64$suffix"
    $aliasStage = Join-Path $dist $alias
    Remove-Item -Recurse -Force $aliasStage -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force $aliasStage | Out-Null
    Copy-Item (Join-Path $stage "*") $aliasStage -Recurse
    New-ReleaseZip $alias $alias
    Remove-Item -Recurse -Force $aliasStage -ErrorAction SilentlyContinue
}
Remove-Item Env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
