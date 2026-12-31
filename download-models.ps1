# Downloads the default models from Hugging Face and checks their SHA-256:
#   ggml-large-v3-turbo.bin   Whisper large-v3-turbo, 1.6 GB  (ggerganov/whisper.cpp)
#     or ggml-small.bin       Whisper small, 0.5 GB, for the CPU-only build
#   ggml-silero-v6.2.0.bin    Silero VAD, 0.9 MB              (ggml-org/whisper-vad)
# Double-click download-models.cmd, or run from PowerShell in this folder:
#   .\download-models.ps1                      into the models folder of this copy (see below)
#   .\download-models.ps1 -Dir D:\models       anywhere else (then point dictate.ini at it)
#   .\download-models.ps1 -TinyAsr ru          TinyASR pack for one language, into models\tinyasr
# Next to dictate.exe (the release zip) the default is .\models; in the source tree it is
# %LOCALAPPDATA%\Programs\dictate\models, where install.ps1 puts the app.
# Files that are already there with the right checksum are skipped.
# The Whisper model matches the build: large-v3-turbo for CUDA, small (0.5 GB) for the
# CPU-only zip, which is the one without cuBLAS DLLs. -Model turbo|small picks it yourself.
param([string]$Dir, [ValidateSet("", "turbo", "small")][string]$Model = "", [string]$TinyAsr = "")
$ErrorActionPreference = "Stop"
$here = $PSScriptRoot
$portable = Test-Path (Join-Path $here "dictate.exe")
if (-not $Dir) {
    $Dir = if ($portable) { Join-Path $here "models" } else { Join-Path $env:LOCALAPPDATA "Programs\dictate\models" }
}

if ($TinyAsr) {
    $target = Join-Path $Dir "tinyasr"
    $packsFile = Join-Path $here "tinyasr-packs.txt"
    if (-not (Test-Path $packsFile)) { throw "missing $packsFile" }
    $entries = @()
    $packs = @()
    foreach ($line in Get-Content -Path $packsFile) {
        $t = $line.Trim()
        if (-not $t -or $t.StartsWith("#")) { continue }
        $parts = @($t -split "\s+")
        if ($parts.Count -ne 3) { throw "bad line in tinyasr-packs.txt: $t" }
        $e = @{ Name = $parts[0]; GzSha = $parts[1]; Sha = $parts[2] }
        $entries += $e
        if ($e.Name.EndsWith(".tzf")) {
            $e.Codes = @($e.Name.Substring(0, $e.Name.Length - 4) -split "-")
            $packs += $e
        }
    }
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
    New-Item -ItemType Directory -Force $target | Out-Null
    $chosen = $null
    foreach ($pk in $cands) {
        $p = Join-Path $target $pk.Name
        if ((Test-Path $p) -and (Get-FileHash $p -Algorithm SHA256).Hash.ToLower() -eq $pk.Sha) {
            $chosen = $pk
            break
        }
    }
    if (-not $chosen) { $chosen = $cands[0] }
    $vad = @($entries | Where-Object { $_.Name -eq "silero_vad.onnx" })[0]
    if (-not $vad) { throw "silero_vad.onnx is missing from tinyasr-packs.txt" }
    $baseUrl = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models"
    foreach ($f in @($chosen, $vad)) {
        $name = $f.Name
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
    return
}

if (-not $Model) {
    $cpuOnly = $portable -and -not (Get-ChildItem $here -Filter "cublas64_*.dll" -ErrorAction SilentlyContinue)
    $Model = if ($cpuOnly) { "small" } else { "turbo" }
}

$whisper = @{
    turbo = @{ Name = "ggml-large-v3-turbo.bin"; Sha = "1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69" }
    small = @{ Name = "ggml-small.bin"; Sha = "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b" }
}[$Model]
$models = @(
    @{ Name = $whisper.Name
       Url  = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/$($whisper.Name)"
       Sha  = $whisper.Sha },
    @{ Name = "ggml-silero-v6.2.0.bin"
       Url  = "https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin"
       Sha  = "2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987" }
)

New-Item -ItemType Directory -Force $Dir | Out-Null
foreach ($m in $models) {
    $path = Join-Path $Dir $m.Name
    if ((Test-Path $path) -and (Get-FileHash $path -Algorithm SHA256).Hash -eq $m.Sha) {
        Write-Host "ok        $($m.Name)"
        continue
    }
    Write-Host "download  $($m.Name)"
    $tmp = "$path.part"
    curl.exe -L --fail --retry 3 -C - -o $tmp $m.Url
    if ($LASTEXITCODE -ne 0) { throw "download failed: $($m.Url)" }
    $got = (Get-FileHash $tmp -Algorithm SHA256).Hash
    if ($got -ne $m.Sha) {
        Remove-Item $tmp
        throw "checksum mismatch for $($m.Name): got $got"
    }
    Move-Item $tmp $path -Force
    Write-Host "ok        $($m.Name)"
}
Write-Host "Models are in $Dir"
