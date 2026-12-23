# Keyz Commands Reference

## Install dependencies
```powershell
npm install
```

## Development
```powershell
npm run tauri dev
```
- **Frontend only:** `npm run dev`
- **Lint frontend:** `npm run lint`
- **Check Rust backend:** `cargo check --manifest-path src-tauri/Cargo.toml`

## Production Builds

### Windows
```powershell
# Build both NSIS (.exe) and MSI installers
npm run tauri build

# Or build only NSIS setup .exe
npm run tauri build -- --bundles nsis

# Or build only MSI installer
npm run tauri build -- --bundles msi
```
Outputs are written to:
- `src-tauri/target/release/bundle/nsis/`
- `src-tauri/target/release/bundle/msi/`

### macOS
```bash
npm run tauri build -- --bundles app
rm -rf "/Applications/Keyz.app"
cp -r "src-tauri/target/release/bundle/macos/Keyz.app" /Applications/
```
After installing on macOS, enable **Keyz.app** under:
- *System Settings → Privacy & Security → Accessibility*
- *System Settings → Privacy & Security → Input Monitoring*
