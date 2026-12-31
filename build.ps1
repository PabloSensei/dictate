# Builds dictate. Run from PowerShell in this folder:
#   .\build.ps1                      plain release build (TinyASR only, needs just MSVC)
#   .\build.ps1 build --features whisper   include Whisper (needs CMake, Ninja, LLVM)
#   .\build.ps1 build --features cuda      Whisper with CUDA (also needs nvcc)
#   .\build.ps1 test                 unit tests
#   .\build.ps1 build --bin dictate  any cargo subcommand + args (always --release)
# Imports the MSVC developer environment and runs cargo; the Whisper features also
# need CMake, Ninja and libclang, and cuda needs nvcc.
$ErrorActionPreference = "Stop"

$cmd = "build"
$rest = @($args)
if ($rest.Count -gt 0 -and $rest[0] -in "build", "test", "check", "clippy", "run") {
    $cmd = $rest[0]
    $rest = @($rest | Select-Object -Skip 1)
}

$features = @()
$allFeatures = $false
for ($i = 0; $i -lt $rest.Count; $i++) {
    $a = [string]$rest[$i]
    if ($a -eq "--all-features") {
        $allFeatures = $true
    } elseif (($a -eq "--features" -or $a -eq "-F") -and ($i + 1) -lt $rest.Count) {
        $features += ([string]$rest[$i + 1] -split '[,\s]+')
    } elseif ($a -like "--features=*") {
        $features += ($a.Substring("--features=".Length) -split '[,\s]+')
    }
}
$whisper = $allFeatures -or ($features -contains "whisper") -or ($features -contains "cuda") -or ($features -contains "metal")
$cuda = $allFeatures -or ($features -contains "cuda")

$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (-not (Test-Path $vswhere)) { throw "Visual Studio Build Tools not found (install the 'Desktop development with C++' workload)" }
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { throw "Visual Studio C++ build tools not found" }
$vcvars = Join-Path $vs "VC\Auxiliary\Build\vcvars64.bat"

$env:PATH = "$(Split-Path $vswhere);$env:PATH"
cmd /c "`"$vcvars`" >nul && set" | ForEach-Object {
    if ($_ -match '^([^=]+)=(.*)$') { Set-Item -Path "env:$($Matches[1])" -Value $Matches[2] }
}
$tools = @("cl")
if ($whisper) { $tools += @("cmake", "ninja") }
if ($cuda) { $tools += "nvcc" }
foreach ($tool in $tools) {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { throw "$tool not found in PATH after vcvars64" }
}

if ($whisper) {
    # bindgen needs libclang.dll: LIBCLANG_PATH if set, else LLVM or the clang that ships with VS.
    if (-not $env:LIBCLANG_PATH) {
        $candidates = @(
            (Join-Path $env:ProgramFiles "LLVM\bin"),
            (Join-Path $vs "VC\Tools\Llvm\x64\bin")
        )
        $found = $candidates | Where-Object { Test-Path (Join-Path $_ "libclang.dll") } | Select-Object -First 1
        if (-not $found) {
            throw "libclang.dll not found. Install LLVM (winget install LLVM.LLVM) or set `$env:LIBCLANG_PATH to its bin folder."
        }
        $env:LIBCLANG_PATH = $found
    }
}

# Ninja with MSVC from the developer environment above. CUDA kernels only for the GPU in
# this PC unless the caller (package.ps1) picked architectures.
if ($whisper) { $env:CMAKE_GENERATOR = "Ninja" }
if ($cuda -and -not $env:CMAKE_CUDA_ARCHITECTURES) { $env:CMAKE_CUDA_ARCHITECTURES = "native" }

Push-Location $PSScriptRoot
try {
    cargo $cmd --release @rest
    if ($LASTEXITCODE -ne 0) { throw "cargo $cmd failed ($LASTEXITCODE)" }
} finally { Pop-Location }
