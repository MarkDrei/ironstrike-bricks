# Builds the playable Windows version on a Windows PC: dist\IronstrikeBricks.exe (saves lie next to it).
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot\.."
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
cargo build --release -p bricks_game
if ($LASTEXITCODE) { exit $LASTEXITCODE }
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\release\bricks_game.exe dist\IronstrikeBricks.exe
