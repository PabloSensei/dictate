# Installs the release build to %LOCALAPPDATA%\Programs\dictate and starts it.
# Run from PowerShell in this folder after .\build.ps1:
#   .\install.ps1
# An existing dictate.ini and models folder there are kept as is.
$ErrorActionPreference = "Stop"
$dst = Join-Path $env:LOCALAPPDATA "Programs\dictate"
New-Item -ItemType Directory -Force $dst, (Join-Path $dst "models\tinyasr") | Out-Null

Get-Process dictate -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$dst\*" } | Stop-Process -Force
Start-Sleep -Milliseconds 500

foreach ($exe in "dictate.exe", "dictate-bench.exe") {
    Copy-Item (Join-Path $PSScriptRoot "target\release\$exe") $dst -Force
}
$models = Join-Path $PSScriptRoot "models\tinyasr"
if (Test-Path $models) {
    Copy-Item (Join-Path $models "*") (Join-Path $dst "models\tinyasr") -Force
} else {
    Write-Host "No models in $models. Run .\download-models.ps1 before .\install.ps1."
}
Start-Process (Join-Path $dst "dictate.exe")
Write-Host "Installed to $dst"
