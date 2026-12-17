# Prefer files kept with the crate. Older demos use <kind>/<demo> at the workspace root.
param(
    [Parameter(Mandatory)][string]$Demo,
    [Parameter(Mandatory)][ValidateSet('assets', 'pages')][string]$Kind
)
$root = Split-Path $PSScriptRoot
$local = Join-Path $root "demos/$Demo/$Kind"
if (Test-Path -LiteralPath $local -PathType Container) { return $local }
Join-Path $root "$Kind/$Demo"
