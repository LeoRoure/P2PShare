# Construit le paquet MSIX à envoyer au Microsoft Store (le Store le signe lui-même).
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root

$identity = Get-Content -Raw -Encoding UTF8 store\identity.json | ConvertFrom-Json
$name = $identity.name
$publisher = $identity.publisher
if (-not $name -or -not $publisher) {
    Write-Warning 'store\identity.json est incomplet : paquet d''essai, refusé par le Store.'
    $name = 'LeoRoure.P2PShare.Essai'
    $publisher = 'CN=00000000-0000-0000-0000-000000000000'
}
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value

# Aucun chemin de ce PC ne doit rester dans l'exécutable.
$env:CARGO_ENCODED_RUSTFLAGS = @('-C', 'target-feature=+crt-static',
    "--remap-path-prefix=$env:USERPROFILE=~", "--remap-path-prefix=$root=.") -join [char]0x1f
try {
    $ErrorActionPreference = 'Continue'
    cargo build --release --features store --target-dir target\store
    if ($LASTEXITCODE -ne 0) { throw 'Compilation impossible' }
}
finally {
    $ErrorActionPreference = 'Stop'
    Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
}

$stage = "$root\target\store\package"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force "$stage\Assets", dist | Out-Null
Copy-Item target\store\release\p2pshare.exe "$stage\P2PShare.exe"

Add-Type -AssemblyName System.Drawing
$icon = [System.Drawing.Image]::FromFile("$root\icons\icon.png")
foreach ($logo in @{ StoreLogo = 50; Square44x44Logo = 44; Square150x150Logo = 150 }.GetEnumerator()) {
    $bitmap = New-Object System.Drawing.Bitmap($logo.Value, $logo.Value)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.InterpolationMode = 'HighQualityBicubic'
    $graphics.DrawImage($icon, 0, 0, $logo.Value, $logo.Value)
    $bitmap.Save("$stage\Assets\$($logo.Key).png", [System.Drawing.Imaging.ImageFormat]::Png)
    $graphics.Dispose()
    $bitmap.Dispose()
}
$icon.Dispose()

$manifest = (Get-Content -Raw -Encoding UTF8 store\AppxManifest.xml).Replace('{name}', $name).Replace('{publisher}', $publisher).Replace('{publisherDisplayName}', $identity.publisherDisplayName).Replace('{version}', $version)
[IO.File]::WriteAllText("$stage\AppxManifest.xml", $manifest)

$makeappx = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\makeappx.exe" |
    Sort-Object FullName | Select-Object -Last 1
if (-not $makeappx) { throw 'makeappx.exe introuvable : installez le SDK Windows' }
& $makeappx.FullName pack /o /d $stage /p "dist\P2PShare-Store-$version.msix"
if ($LASTEXITCODE -ne 0) { throw 'Empaquetage impossible' }
