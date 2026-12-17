# Local changes

This is `dlss_wgpu` 6.0.1 from crates.io with one change, in `src/sdk.rs`: the call to
`check_for_updates` and the function itself are gone. Upstream calls `NVSDK_NGX_UpdateFeature` on
every start, which can download newer DLSS models into `C:\ProgramData\NVIDIA\NGX`. Every DLSS
application on the machine shares that folder, including Unreal Engine builds, so a demo must not
write to it.

The NVIDIA driver still re-saves three small config files under `NGX\models\config\versions`
whenever any DLSS application starts. Their contents did not change across demo runs (hashes
compared 2026-12-13).

When Bevy moves to a newer `dlss_wgpu`, repeat the change on that version, update the SDK tag in
`scripts/setup-sdk.ps1`, and check that the new version has no other `UpdateFeature` call.
