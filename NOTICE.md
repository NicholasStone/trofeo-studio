# Notices and attribution

Trofeo Studio is derived from [sukualam/trofeo-lcd](https://github.com/sukualam/trofeo-lcd). The application code continues under **GPL-3.0-or-later**; see [LICENSE](LICENSE). Upstream authorship, source notices and engineering history are retained. USB LY protocol work is credited to [Lexonight1/thermalright-trcc-linux](https://github.com/Lexonight1/thermalright-trcc-linux).

Third-party code, fonts, palettes and provider identification marks retain their respective notices and terms:

| Material | Source and notice |
|---|---|
| MediaRemoteAdapter | [vendor/mediaremote-adapter/UPSTREAM.md](vendor/mediaremote-adapter/UPSTREAM.md), BSD-3-Clause [LICENSE](vendor/mediaremote-adapter/LICENSE) |
| Apple HID sensor references | [apple_sensors](https://github.com/fermion-star/apple_sensors), derived from freedomtan/sensors; [BSD-3-Clause notice](studio-assets/licenses/apple-sensors-BSD.txt) |
| MiSans Regular | Original unmodified font; [notice](studio-assets/fonts/MiSans-NOTICE.md) and [font license](studio-assets/fonts/MiSans-License.pdf) |
| Noto Sans SC | [SIL Open Font License](studio-assets/fonts/OFL.txt); bundled fallback font |
| Color palettes | Sources and official references in [studio-assets/themes/README.md](studio-assets/themes/README.md); original downloaded scheme files retained |
| Agent/provider marks | Identifying the corresponding provider; [sources and notices](studio-assets/agents/README.md). These marks remain the property of their owners and are not Trofeo branding or endorsement. |
| wgpu / pollster | MIT license copies in [studio-assets/licenses](studio-assets/licenses), included in the native app bundle |
| zstd dependencies | License copies in [studio-assets/licenses](studio-assets/licenses) and included in the native app bundle |

The rendering and editor use tiny-skia, fontdue, mlua/Lua, image, Vue, Konva, CodeMirror, Tauri and other crates/npm packages. Their manifests, lockfiles and upstream notices identify their licenses; the application GPL does not replace third-party licenses.

MacTR's public implementation informed macOS sensor research. The runtime does not download logos or color palettes. README screenshots are generated from simulated data. The preserved Indonesian README describes the upstream driver.
