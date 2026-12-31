param([switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    if (!$SkipBuild) {
        npm.cmd ci --prefix apps/desktop
        if ($LASTEXITCODE) { throw 'npm install failed' }
        npm.cmd run installer --prefix apps/desktop
        if ($LASTEXITCODE) { throw 'Windows build failed' }
    }
    $version = (Get-Content apps/desktop/src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
    $source = "target/release/bundle/nsis/KeyBye_${version}_x64-setup.exe"
    $site = 'dist/landing'
    $null = New-Item -ItemType Directory -Force -Path $site
    Copy-Item apps/landing/index.html,apps/landing/style.css,apps/landing/site.js,apps/landing/keybye-icon.svg -Destination $site
    Copy-Item -LiteralPath $source -Destination "$site/KeyBye-Setup.exe"
    $hash = (Get-FileHash "$site/KeyBye-Setup.exe" -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  KeyBye-Setup.exe" | Set-Content "$site/SHA256SUMS.txt" -Encoding ascii
    Compress-Archive -Path "$site/index.html","$site/style.css","$site/site.js","$site/keybye-icon.svg","$site/KeyBye-Setup.exe","$site/SHA256SUMS.txt" -DestinationPath dist/KeyBye-site.zip -Force
    Write-Output "Deploy $site or upload dist/KeyBye-site.zip"
} finally {
    Pop-Location
}
