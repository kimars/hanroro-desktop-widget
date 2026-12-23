$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot/../..").Path
Set-Location $root
$version=(Get-Content Cargo.toml | Select-String '^version = "([^"]+)"' | Select-Object -First 1).Matches.Groups[1].Value
$asset='release/HanroroWidget_Setup_x64.exe'
gh release create "v$version" $asset "$asset.sha256" --repo $env:GITHUB_REPOSITORY --target $env:GITHUB_SHA --title "한로로 위젯 $version" --notes-file distribution/rust/notes.md --latest
if ($LASTEXITCODE) { throw 'Release publication failed' }
$feed=@{repository=$env:GITHUB_REPOSITORY;version=$version;url="https://github.com/$env:GITHUB_REPOSITORY/releases/download/v$version/HanroroWidget_Setup_x64.exe";size=(Get-Item $asset).Length;sha256=(Get-FileHash $asset -Algorithm SHA256).Hash.ToLowerInvariant();notes=(Get-Content 'distribution/rust/notes.md' -Raw)}
$route="repos/$env:GITHUB_REPOSITORY/contents/update-feed.json"
$old=gh api $route | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Could not read current update feed' }
$content=[Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes(($feed | ConvertTo-Json -Depth 8)))
@{message="Publish update feed $version";branch='main';sha=$old.sha;content=$content} | ConvertTo-Json | Set-Content 'build-rust/feed-request.json' -Encoding utf8NoBOM
gh api --method PUT $route --input 'build-rust/feed-request.json'
if ($LASTEXITCODE) { throw 'Update feed publication failed' }
