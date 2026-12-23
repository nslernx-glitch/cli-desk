# Builds the signed installer and writes latest.json into .\release.
# Usage: .\scripts\release.ps1 -Repo yourname/cli-desk
# Bump "version" in src-tauri\tauri.conf.json before each release.
param([Parameter(Mandatory)][string]$Repo)
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
$conf = 'src-tauri\tauri.conf.json'
$text = (Get-Content $conf -Raw) -replace 'github\.com/[^/]+/[^/]+/releases', "github.com/$Repo/releases"
[IO.File]::WriteAllText((Resolve-Path $conf), $text)
$version = ($text | ConvertFrom-Json).version
$env:CARGO_TARGET_DIR = "$env:USERPROFILE\.cld-target"   # short path, avoids linker path limit
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content "$env:USERPROFILE\.tauri\cli-desk.key" -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
npm install; if ($LASTEXITCODE) { throw 'npm install failed' }
npm run build; if ($LASTEXITCODE) { throw 'build failed' }
New-Item -ItemType Directory -Force release | Out-Null
$setup = Get-Item "$env:CARGO_TARGET_DIR\release\bundle\nsis\CLI Desk_${version}_x64-setup.exe"
$name = "CLI-Desk_${version}_x64-setup.exe"
Copy-Item $setup "release\$name" -Force
$json = @{
  version = $version
  platforms = @{ 'windows-x86_64' = @{
    signature = (Get-Content "$($setup.FullName).sig" -Raw).Trim()
    url = "https://github.com/$Repo/releases/download/v$version/$name"
  } }
} | ConvertTo-Json -Depth 4
[IO.File]::WriteAllText("$PWD\release\latest.json", $json)
"Upload both files in .\release to a GitHub release tagged v$version"
