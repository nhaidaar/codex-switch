$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
Set-Location $PSScriptRoot

cargo build --locked --release
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

$versionLine = Select-String -Path 'Cargo.toml' -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
if (-not $versionLine) { throw "Couldn't read version from Cargo.toml" }
$version = $versionLine.Matches[0].Groups[1].Value
$cliVersion = '0.4.1'

$hostLine = (& rustc -vV | Select-String '^host: ').Line
if (-not $hostLine) { throw "Couldn't determine the Rust host target" }
$hostTriple = $hostLine.Substring('host: '.Length).Trim()
if ($hostTriple -match '^x86_64-') { $arch = 'x64' }
elseif ($hostTriple -match '^aarch64-') { $arch = 'arm64' }
else { throw "Unsupported architecture: $hostTriple" }

$hashes = @{
    x64   = '1e498c0df58f3a334223e69b45003990316f524a0d950b0385ebd0756cf525bd'
    arm64 = 'cb7ead7c089127364b280acfefe30115dfe5166a1cefebd63df4e0b65d0342d6'
}
$package = "codex-auth-win32-$arch"
$archive = Join-Path 'target' "$package-$cliVersion.tgz"
$url = "https://registry.npmjs.org/@loongphy/$package/-/$package-$cliVersion.tgz"
Invoke-WebRequest -Uri $url -OutFile $archive -UseBasicParsing
$actualHash = (Get-FileHash -Path $archive -Algorithm SHA256).Hash.ToLowerInvariant()
if ($actualHash -ne $hashes[$arch]) { throw "Checksum mismatch for $archive" }

$stage = Join-Path 'target' ("bundle." + [Guid]::NewGuid().ToString('N'))
$appName = "Codex-Switch-$version-windows-$arch"
$app = Join-Path $stage $appName
New-Item -ItemType Directory -Path $app -Force | Out-Null
try {
    Copy-Item 'target/release/codex-switch.exe' $app
    Copy-Item 'assets/ThirdPartyNotices.txt' $app
    Copy-Item 'LICENSE' $app

    # Pin the native helper so installed apps need neither Node nor a global CLI.
    & tar -xzf $archive -C $stage 'package/bin/codex-auth.exe' 'package/LICENSE'
    if ($LASTEXITCODE -ne 0) { throw "Couldn't extract $archive" }
    $cli = Join-Path $app 'codex-auth.exe'
    Move-Item (Join-Path $stage 'package/bin/codex-auth.exe') $cli
    Move-Item (Join-Path $stage 'package/LICENSE') (Join-Path $app 'codex-auth-LICENSE')
    $reported = (& $cli --version | Out-String).Trim()
    $cliExit = $LASTEXITCODE
    if ($cliExit -ne 0 -or $reported -ne "codex-auth $cliVersion") {
        throw "Unexpected codex-auth version: $reported"
    }

    $zipName = "Codex-Switch-$version-windows-$arch.zip"
    $zip = Join-Path 'target' $zipName
    if (Test-Path $zip) { Remove-Item $zip }
    Compress-Archive -Path $app -DestinationPath $zip
    $zipHash = (Get-FileHash -Path $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    Set-Content -Path "$zip.sha256" -Value "$zipHash  $zipName" -Encoding ascii
} finally {
    if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
}
