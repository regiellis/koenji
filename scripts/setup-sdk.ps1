# Fetches the DLSS SDK and the Vulkan headers into .sdk/, which is ignored by git. Nothing is
# installed: no environment variables, PATH entries, or registry keys. .cargo/config.toml points
# this workspace's builds at the folder, so other engines on the machine never see it.
# Using the DLSS SDK means accepting NVIDIA's licence: .sdk/dlss/LICENSE.txt
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$sdk = Join-Path (Split-Path $PSScriptRoot) '.sdk'

function Get-Sparse([string]$Url, [string]$Tag, [string]$Destination, [string[]]$Paths) {
    if (Test-Path $Destination) { "Already present: $Destination"; return }
    git -c advice.detachedHead=false clone --quiet --depth 1 --branch $Tag --filter=blob:none --no-checkout $Url $Destination
    git -C $Destination sparse-checkout set --no-cone @Paths
    git -C $Destination -c advice.detachedHead=false checkout --quiet $Tag
    "Fetched $Tag into $Destination"
}

# The tag is the one dlss_wgpu's version chart names for the version in vendor/dlss_wgpu.
Get-Sparse 'https://github.com/NVIDIA/DLSS' 'v310.9.1' "$sdk/dlss" '/include/', '/lib/Windows_x86_64/', '/LICENSE.txt'
Get-Sparse 'https://github.com/KhronosGroup/Vulkan-Headers' 'vulkan-sdk-1.4.363.0' "$sdk/vulkan" '/include/', '/LICENSE.md'
