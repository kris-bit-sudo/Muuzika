# Muuzika 4.0.1

A compact music player for Windows x64, built with Rust and Slint. Vibe-coded by kris.

## Run

Download **Muuzika-4.0.1-Windows-x64.zip** from [Releases](https://github.com/kris-bit-sudo/Muuzika/releases), extract the folder and run **Muuzika.exe**. No Python or Rust installation is needed. The executable is unsigned.

- Use **+** to add local MP3, FLAC, WAV or Ogg files. Click a track to play it.
- Drag tracks in the player to reorder them. Right-click a song or use its three-dot menu to move it to the top, up, down, to the bottom or to another playlist. Moving the current song to another list stops playback. Files stay in place.
- Choose Windows or Mac under **Settings → Style → Title bar**. The green dot cycles through the three window heights. Use **Corners** to choose Square (default) or Rounded.
- Use the search arrows to move between matches. Scroll over the volume slider for five-point steps.
- Choose **MENU → Library → Playlists** to manage lists. In Library, click a song to toggle membership in the active playlist.
- Under **Settings → Audio**, adjust bass, mids and treble or enable loudness normalization. Changes take effect when a track starts. First playback may take longer while Muuzika measures the track. The target is −18 LUFS, subject to peak protection.
- Under **Settings → Style**, choose a palette, player height or window icon. Drag the title bar to move the window.

## Optional Nextcloud Music

In **Settings → Server**, enter your HTTPS server URL and Music credentials. For a subdirectory installation, provide the full Subsonic endpoint. Use the cloud button to refresh the library or **Add missing** to add new server tracks to the active playlist. There is no scheduled sync. Playing an uncached remote track downloads it to the local cache.

Settings, playlists, file paths, server URL, username, loudness measurements and cached audio are stored under `%LOCALAPPDATA%\Muuzika4`. Server secrets use Windows Credential Manager. Disconnecting does not erase cached tracks. Version 4 shares storage with the Rust previews. Back up this folder before upgrading. Keep personal data out of public bug reports.

## Build from source

On Windows x64, install stable Rust (MSVC), Visual Studio C++ Build Tools and the Windows SDK with its resource compiler. Run in the directory containing Cargo.toml:

```powershell
cargo test --release --locked
cargo build --release --locked
```

The executable is written to `target\release\muuzika.exe`. The two PNG and ICO pairs are bundled at build time.

## License

GNU GPL version 3. See LICENSE and THIRD-PARTY-NOTICES.txt. The matching source archive is distributed alongside the Windows build.
