# From the source root, run .\tools\package.ps1 to build the portable Windows folder.
$ErrorActionPreference = "Stop"
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    $helper = Join-Path $PWD 'vendor\PresentMon'
    $exe = Join-Path $helper 'PresentMon.exe'
    $pinned = '809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a'
    if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ne $pinned) {
        throw "The bundled PresentMon file does not match the release hash."
    }
    $result = cargo build --release --locked --message-format json-render-diagnostics
    if ($LASTEXITCODE -ne 0) { throw "The Rust build failed." }
    $bin = $result | ForEach-Object { ConvertFrom-Json -InputObject $_ } |
        Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'forge-ui' -and $_.executable } |
        Select-Object -Last 1 -ExpandProperty executable
    if (!$bin -or !(Test-Path -LiteralPath $bin -PathType Leaf)) { throw 'Missing build output.' }
    $app = New-Item -ItemType Directory -Force -Path '.\Application'
    foreach ($path in @($app.FullName, (Split-Path -Parent $bin))) {
        $folder = New-Item -ItemType Directory -Force -Path (Join-Path $path 'PresentMon')
        foreach ($name in @('PresentMon.exe', 'LICENSE.txt', 'THIRD_PARTY.txt')) {
            $original = Join-Path $helper $name
            $destination = Join-Path $folder.FullName $name
            if (!(Test-Path -LiteralPath $destination) -or (Get-FileHash -LiteralPath $destination).Hash -ne (Get-FileHash -LiteralPath $original).Hash) {
                Copy-Item -LiteralPath $original -Destination $folder.FullName -Force
            }
        }
    }
    $fonts = New-Item -ItemType Directory -Path (Join-Path $app.FullName 'Fonts') -Force
    Copy-Item -Path '.\assets\fonts\*-OFL.txt' -Destination $fonts.FullName -Force
    Copy-Item -LiteralPath $bin -Destination (Join-Path $app.FullName 'ForgeUI-0.5.7.exe') -Force
    Copy-Item -LiteralPath '.\docs\Quick-start.txt' -Destination (Join-Path $app.FullName 'Quick-start-0.5.7.txt') -Force
    Write-Output (Join-Path $app.FullName 'ForgeUI-0.5.7.exe')
} finally {
    Pop-Location
}

