# Downloads the TinyASR models from Hugging Face and checks their SHA-256:
#   en-ru-uk.tzf, silero_vad.onnx, tinylid.bin   the default set
#   another language pack with -TinyAsr <language>
# Run from PowerShell in the source folder:
#   .\download-models.ps1                      into .\models\tinyasr next to this script
#   .\download-models.ps1 -Dir D:\models       into D:\models\tinyasr
#   .\download-models.ps1 -TinyAsr pl          also the Polish pack
# Files that are already there with the right checksum are skipped.
param([string]$Dir, [string]$TinyAsr = "")
$ErrorActionPreference = "Stop"
$here = $PSScriptRoot
if (-not $Dir) { $Dir = Join-Path $here "models" }
$target = Join-Path $Dir "tinyasr"
$packsFile = Join-Path $here "tinyasr-packs.txt"
if (-not (Test-Path $packsFile)) { throw "missing $packsFile" }

$entries = @()
$byName = @{}
$packs = @()
foreach ($line in Get-Content -Path $packsFile) {
    $t = $line.Trim()
    if (-not $t -or $t.StartsWith("#")) { continue }
    $parts = @($t -split "\s+")
    if ($parts.Count -ne 3) { throw "bad line in tinyasr-packs.txt: $t" }
    $e = @{ Name = $parts[0]; GzSha = $parts[1]; Sha = $parts[2] }
    $entries += $e
    $byName[$e.Name] = $e
    if ($e.Name.EndsWith(".tzf")) {
        $e.Codes = @($e.Name.Substring(0, $e.Name.Length - 4) -split "-")
        $packs += $e
    }
}

$names = @("en-ru-uk.tzf", "silero_vad.onnx", "tinylid.bin")
if ($TinyAsr) {
    $base = @($TinyAsr.Trim().ToLower() -split "[-_]")[0]
    if ($base -eq "nb" -or $base -eq "nn") { $base = "no" }
    $cands = @($packs | Where-Object { $_.Codes -contains $base })
    if ($base -eq "en") {
        $pref = @($cands | Where-Object { $_.Name -eq "en-ru-uk.tzf" })
        $rest = @($cands | Where-Object { $_.Name -ne "en-ru-uk.tzf" })
        $cands = @($pref + $rest)
    }
    if ($cands.Count -eq 0) {
        $codes = @()
        foreach ($pk in $packs) { foreach ($c in $pk.Codes) { if ($codes -notcontains $c) { $codes += $c } } }
        throw "unknown TinyASR language '$TinyAsr'. Supported: $($codes -join ' ')"
    }
    $chosen = $null
    foreach ($pk in $cands) {
        $p = Join-Path $target $pk.Name
        if ((Test-Path $p) -and (Get-FileHash $p -Algorithm SHA256).Hash.ToLower() -eq $pk.Sha) {
            $chosen = $pk
            break
        }
    }
    if (-not $chosen) { $chosen = $cands[0] }
    if ($names -notcontains $chosen.Name) { $names += $chosen.Name }
}

New-Item -ItemType Directory -Force $target | Out-Null
$baseUrl = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models"
foreach ($name in $names) {
    $f = $byName[$name]
    if (-not $f) { throw "$name is missing from tinyasr-packs.txt" }
    $path = Join-Path $target $name
    if ((Test-Path $path) -and (Get-FileHash $path -Algorithm SHA256).Hash.ToLower() -eq $f.Sha) {
        Write-Host "ok        $name"
        continue
    }
    $gzpart = "$path.gz.part"
    $outpart = "$path.part"
    Remove-Item $gzpart, $outpart -ErrorAction SilentlyContinue
    Write-Host "download  $name"
    $url = "$baseUrl/$name.gz"
    curl.exe -L --fail --retry 3 -C - -o $gzpart $url
    if ($LASTEXITCODE -ne 0) {
        Remove-Item $gzpart -ErrorAction SilentlyContinue
        throw "download failed: $url"
    }
    $got = (Get-FileHash $gzpart -Algorithm SHA256).Hash.ToLower()
    if ($got -ne $f.GzSha) {
        Remove-Item $gzpart -ErrorAction SilentlyContinue
        throw "checksum mismatch for $($name).gz: got $got"
    }
    Add-Type -AssemblyName System.IO.Compression
    $inStream = [System.IO.File]::OpenRead($gzpart)
    try {
        $gzStream = New-Object System.IO.Compression.GZipStream($inStream, [System.IO.Compression.CompressionMode]::Decompress)
        try {
            $outStream = [System.IO.File]::Create($outpart)
            try { $gzStream.CopyTo($outStream) } finally { $outStream.Close() }
        } finally { $gzStream.Close() }
    } finally { $inStream.Close() }
    $got = (Get-FileHash $outpart -Algorithm SHA256).Hash.ToLower()
    if ($got -ne $f.Sha) {
        Remove-Item $outpart, $gzpart -ErrorAction SilentlyContinue
        throw "checksum mismatch for $($name): got $got"
    }
    Move-Item $outpart $path -Force
    Remove-Item $gzpart -ErrorAction SilentlyContinue
    Write-Host "ok        $name"
}
Write-Host "TinyASR files are in $target"
