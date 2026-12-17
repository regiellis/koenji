# Package a standalone GitHub Pages site. Optionally supply the Windows release asset URL.
param([uri]$WindowsUrl)
$ErrorActionPreference = 'Stop'
if ($WindowsUrl -and $WindowsUrl.Scheme -ne 'https') { throw 'Use an HTTPS download URL.' }

$demo = Split-Path $PSScriptRoot
$root = Split-Path (Split-Path $demo)
$src = Join-Path $demo 'pages'
$target = Join-Path $root 'target'
New-Item -ItemType Directory -Path $target -Force | Out-Null
$output = Join-Path $target 'koenji-pages.zip'
$html = Get-Content -Raw -Encoding utf8 -LiteralPath (Join-Path $src 'index.html')
if ($WindowsUrl) {
    $url = [Net.WebUtility]::HtmlEncode($WindowsUrl.AbsoluteUri)
    $html = $html.Replace('href="https://github.com/regiellis/koenji/releases/latest/download/koenji-windows.zip" hidden', "href=`"$url`"")
    $html = $html.Replace('id="unavailable"', 'id="unavailable" hidden')
} else {
    $html = $html -replace '(?m)^ +<a class="download".*</a>\r?\n', ''
}
$files = 'page.css','page.js','three.min.js','three-LICENSE.txt','train.js','fonts/*.woff2','fonts/*-OFL.txt','media/*.webp','media/event.mp4','media/summer.mp4'
$stream = [IO.File]::Create($output)
try {
    $zip = [IO.Compression.ZipArchive]::new($stream, 'Create')
    $writer = [IO.StreamWriter]::new($zip.CreateEntry('index.html').Open())
    try { $writer.Write($html) } finally { $writer.Dispose() }
    $licence = Join-Path $demo 'package/LICENSE-tokyo-platform.txt'
    [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $licence, 'LICENSE-tokyo-platform.txt') | Out-Null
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
