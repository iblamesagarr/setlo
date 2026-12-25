param(
  [string]$Version = "0.17.0",
  [string]$Target = "x86_64-pc-windows-msvc"
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot
$binDir = Join-Path $repoRoot "src-tauri\binaries"
$outExe = Join-Path $binDir "tectonic-$Target.exe"
$url = "https://github.com/tectonic-typesetting/tectonic/releases/download/tectonic%40$Version/tectonic-$Version-$Target.zip"

New-Item -ItemType Directory -Path $binDir -Force | Out-Null

$tmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("setlo-tectonic-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $tmpDir -Force | Out-Null

try {
  $zipPath = Join-Path $tmpDir "tectonic.zip"
  Write-Host "Downloading Tectonic $Version ($Target)..."
  Invoke-WebRequest -Uri $url -OutFile $zipPath -UseBasicParsing

  $extractDir = Join-Path $tmpDir "extracted"
  Expand-Archive -Path $zipPath -DestinationPath $extractDir -Force

  $exe = Get-ChildItem -Path $extractDir -Filter "tectonic.exe" -Recurse | Select-Object -First 1
  if (-not $exe) {
    throw "tectonic.exe was not found inside the downloaded archive."
  }

  Copy-Item -Path $exe.FullName -Destination $outExe -Force
  $sizeMb = [Math]::Round((Get-Item $outExe).Length / 1MB, 2)
  Write-Host "Installed $outExe ($sizeMb MB)"
  & $outExe --version
} finally {
  Remove-Item -Path $tmpDir -Recurse -Force -ErrorAction SilentlyContinue
}
