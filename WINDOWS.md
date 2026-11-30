# Shale on Windows

Shale builds for Windows, and the whole test suite runs there under wine. What has
**not** happened yet is running the Windows GUI on real Windows hardware — see
"Honest caveats" at the bottom. This folder is how that first run happens.

## On the Windows machine

1. Install Rust from <https://rustup.rs>, and Visual Studio Build Tools with the
   "Desktop development with C++" workload. The Build Tools carry both the linker
   and `fxc.exe`, which gpui's Windows backend needs to compile its shaders.
2. Get the repo there (git clone, or copy the tree — it needs no Linux-only files
   to build).
3. Run `scripts\windows_install.cmd`, or in PowerShell from the repo root:

   ```powershell
   .\scripts\windows_install.ps1          # add -Desktop for a desktop shortcut too
   ```

   It builds `--release`, copies `shale.exe` and `shale.ico` into
   `%LOCALAPPDATA%\Programs\Shale`, and writes a Start Menu entry at
   `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Shale\Shale.lnk`.
4. Press the Windows key, type `shale`, press enter.

Re-run the script after any change to the code, the icon, or the entry; it
overwrites in place. `-SkipBuild` re-links the shortcut against the exe that is
already in `target\release`.

## Why the build has to happen on Windows

`gpui_windows`'s `build.rs` compiles its HLSL shaders only when the **host** is
Windows and the profile is release (`cfg(all(target_os = "windows",
not(debug_assertions)))`), invoking `fxc.exe` from the Windows SDK. Cross-compiling
a release build from Linux skips that step entirely and then
`directx_renderer.rs`'s `include!(concat!(env!("OUT_DIR"), "/shaders_bytes.rs"))`
fails with a missing file. A debug cross-build links (the shader step is skipped
there too, and the renderer falls back), but it is a ~540 MB unoptimised binary —
not what you want on a laptop.

`assets/shale.ico` is the Start Menu icon: the same four bedding bars as
`assets/shale.svg`, at 16–128 px, written as uncompressed 32bpp bitmaps. Regenerate it
with `python3 tools/icon_gen.py` (it reads the bars out of the SVG, so it cannot drift
into a look-alike); `crates/app/src/identity.rs` decodes the file and checks every entry
against the mark, beside the test that keeps the SVG and the in-app window icon in step.

## Honest caveats

- **The Windows GUI has never been seen.** The wine gate runs the suite headless
  (gpui's test backend), and wine itself cannot host the Windows renderer:
  `CreateSwapChainForComposition` is a stub there, so `shale.exe` under wine dies
  with "the window could not be opened" after reaching D3D11. Expect the first
  real launch to need a follow-up — fonts and rendering are the likely places.
- An unsigned exe: SmartScreen may warn on first run ("More info → Run anyway").
- The shortcut does not set an AppUserModelID, so taskbar grouping relies on the
  exe path. If the taskbar shows a generic tile next to the shortcut, that is the
  thing to fix first.
