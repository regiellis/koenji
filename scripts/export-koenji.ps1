# Package a standalone GitHub Pages site. Optionally supply the Windows release asset URL.
param([uri]$WindowsUrl)
$ErrorActionPreference = 'Stop'
if ($WindowsUrl -and $WindowsUrl.Scheme -ne 'https') { throw 'Use an HTTPS download URL.' }

$root = Split-Path $PSScriptRoot
$src = Join-Path $root 'pages/koenji'
$target = Join-Path $root 'target'
New-Item -ItemType Directory -Path $target -Force | Out-Null
$output = Join-Path $target 'koenji-pages.zip'
$html = Get-Content -Raw -Encoding utf8 -LiteralPath (Join-Path $src 'index.html')
if ($WindowsUrl) {
    $url = [Net.WebUtility]::HtmlEncode($WindowsUrl.AbsoluteUri)
    $html = $html.Replace('href="media/koenji-windows.zip" hidden', "href=`"$url`"")
    $html = $html.Replace('id="unavailable"', 'id="unavailable" hidden')
} else {
    $html = $html -replace '(?m)^ +<a class="download".*</a>\r?\n', ''
}
$files = 'page.css','page.js','three.min.js','three-LICENSE.txt','train.js','fonts/*','media/*.webp','media/event.mp4','media/summer.mp4'
$stream = [IO.File]::Create($output)
try {
    $zip = [IO.Compression.ZipArchive]::new($stream, 'Create')
    $writer = [IO.StreamWriter]::new($zip.CreateEntry('index.html').Open())
    try { $writer.Write($html) } finally { $writer.Dispose() }
    foreach ($pattern in $files) {
        foreach ($file in Get-ChildItem -File -Path (Join-Path $src $pattern)) {
            $name = [IO.Path]::GetRelativePath($src, $file.FullName).Replace('\','/')
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $file.FullName, $name) | Out-Null
        }
    }
} finally {
    if ($zip) { $zip.Dispose() }
    $stream.Dispose()
}
$output
