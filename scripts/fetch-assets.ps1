# Downloads the photoscanned assets a demo lists in assets/<demo>/polyhaven.json into
# assets/<demo>/scans/, which git ignores because of its size. Everything on Poly Haven is CC0.
# Files already present with the right checksum are skipped, so it is safe to run again.
param([Parameter(Mandatory)][string]$Demo)
$ErrorActionPreference = 'Stop'

$folder = Join-Path (Split-Path $PSScriptRoot) "assets/$Demo"
$scans = Join-Path $folder 'scans'
$headers = @{ 'User-Agent' = 'bevy-demo-assets' }

function Save-File($File, [string]$Destination) {
    if ((Test-Path $Destination) -and (Get-FileHash $Destination -Algorithm MD5).Hash -eq $File.md5) { return }
    New-Item -ItemType Directory -Force (Split-Path $Destination) | Out-Null
    Invoke-WebRequest $File.url -OutFile $Destination -Headers $headers
    if ((Get-FileHash $Destination -Algorithm MD5).Hash -ne $File.md5) { throw "Bad checksum: $($File.url)" }
    "Fetched $Destination"
}

$wanted = Get-Content (Join-Path $folder 'polyhaven.json') -Raw | ConvertFrom-Json

foreach ($item in $wanted) {
    $files = Invoke-RestMethod "https://api.polyhaven.com/files/$($item.id)" -Headers $headers
    $target = Join-Path $scans $item.id
    switch ($item.type) {
        'hdri' {
            Save-File $files.hdri.($item.resolution).hdr (Join-Path $target "$($item.id).hdr")
        }
        'model' {
            $gltf = $files.gltf.($item.resolution).gltf
            Save-File $gltf (Join-Path $target "$($item.id).gltf")
            foreach ($part in $gltf.include.PSObject.Properties) {
                Save-File $part.Value (Join-Path $target $part.Name)
            }
        }
        'texture' {
            foreach ($map in $item.maps) {
                Save-File $files.$map.($item.resolution).jpg (Join-Path $target "$map.jpg")
            }
        }
    }
}
