# RNF-10: renderiza una toma de 5 min (7 200 cuadros a 24 fps) y mide la memoria del
# proceso al cuadro ~100 y al ~7 000. Solo hash, sin video: mide el render, no ffmpeg.
#
#   pwsh scripts/memoria.ps1
#
# Usa ejemplos/morph.zoo.json estirado a 300 s (sus keyframes escalados por 30).
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
New-Item -ItemType Directory -Force salidas | Out-Null
$p = Get-Content ejemplos/morph.zoo.json -Raw | ConvertFrom-Json
$toma = $p.escenas[0].tomas[0]
$toma.duracion = 300.0
foreach ($pista in $toma.capas[0].pistas) { foreach ($k in $pista.keyframes) { $k.t = [double]$k.t * 30 } }
$p | ConvertTo-Json -Depth 20 | Set-Content -Encoding utf8NoBOM salidas/memoria.zoo.json

cargo build --release -q -p zootropo
$err = Join-Path $env:TEMP 'zootropo-memoria.err'
$proc = Start-Process target/release/zootropo.exe -ArgumentList 'render', 'salidas/memoria.zoo.json' -PassThru -NoNewWindow -RedirectStandardError $err -RedirectStandardOutput (Join-Path $env:TEMP 'zootropo-memoria.out')
$muestras = @()
while (-not $proc.HasExited) {
    Start-Sleep -Milliseconds 250
    $texto = Get-Content $err -Raw -ErrorAction SilentlyContinue
    if ($texto -match '(\d+)/7200\s*$') {
        $proc.Refresh()
        if (-not $proc.HasExited) {
            $muestras += [pscustomobject]@{ Cuadro = [int]$Matches[1]; PrivadaMB = [math]::Round($proc.PrivateMemorySize64 / 1MB, 1); PicoMB = [math]::Round($proc.PeakWorkingSet64 / 1MB, 1) }
        }
    }
}
Get-Content (Join-Path $env:TEMP 'zootropo-memoria.out')
# Cada 1 000 cuadros, para distinguir un crecimiento con la duración de uno por la forma
# que se dibuja (en esta toma, el trébol, con más contornos, termina de llegar a los 279 s).
foreach ($c in 1000, 2000, 3000, 4000, 5000, 6000) {
    $m = $muestras | Where-Object Cuadro -ge $c | Select-Object -First 1
    "cuadro $($m.Cuadro): $($m.PrivadaMB) MB privados"
}
$inicio = $muestras | Where-Object Cuadro -ge 96 | Select-Object -First 1
$final = $muestras | Where-Object Cuadro -ge 7000 | Select-Object -First 1
"cuadro $($inicio.Cuadro): $($inicio.PrivadaMB) MB privados"
"cuadro $($final.Cuadro): $($final.PrivadaMB) MB privados (pico de working set $($final.PicoMB) MB)"
