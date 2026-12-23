# NEXORA

A local Windows 11 game launcher built with Tauri 2, React, TypeScript, Rust and SQLite. Version 1.0.0 is an unsigned x64 desktop build.

[Windows downloads](https://github.com/Tanjiro528/NEXORA/releases) · [Build from source](#build-on-windows-x64) · [License](#license)

## License

Copyright (C) 2026 Tanjiro528 and NEXORA contributors.

NEXORA is free software distributed under the [GNU General Public License, version 3 only](LICENSE) (`GPL-3.0-only`), without any warranty. Third-party dependencies retain their respective licenses.

## Run the launcher

Open NEXORA.exe. The library refreshes on startup. Choose **Play** to send a launch request, **Security scan** to check a game folder, or **Add game** to select a local .exe, .bat or .cmd file. Batch files run from their own folder when you choose Launch. NEXORA looks for a game window in the processes started by the batch file. For games opened through a separate launcher, you can optionally select the game executable in Settings. Use the System tab for hardware activity and power settings. The Microsoft Edge WebView2 runtime is required.

## Game settings

The library has a searchable title list, wide Steam artwork where cached, and a detail page for each installation. Play, scan and settings apply to the selected game.

**Game pages** use local or custom artwork first and can show the store image and description. Supported registered games are looked up automatically by storefront ID or an exact, unique Steam title match. A cross-store Windows specification is labeled. Successful metadata lookups are cached for a day with an offline fallback. Manual entries support a custom picture and description in Settings.

**Will it run on my PC?** compares published minimum Windows requirements against the detected PC for recognized store games. Manual and unmatched games show Data unavailable. Two known games include offline minimum specifications. Model averages guide CPU and GPU estimates. Storage already occupied by an installed game is shown as installed.

**Playtime and session statistics** start with a launch through NEXORA and continue while the launcher is running. Manual titles are matched by executable path. Store games are matched by a visible game process in the install directory. Samples arrive roughly every 12 seconds. Time is counted only between successive observations of the same process. A closed game, inaccessible process, sleep gap or launcher restart can shorten recorded time. The daily chart uses local calendar days; total time covers all recorded history and the session selector shows the latest 30 sessions.

CPU and memory utilization come from Windows. NVIDIA driver telemetry supplies GPU utilization, VRAM usage, temperature and board power when exposed. CPU and memory temperature/power require corresponding sensors in a running LibreHardwareMonitor WMI provider. Game drive utilization and temperature depend on Windows disk counters. Sensor availability varies by device. Lightweight mode pauses sensor collection while playtime detection continues. The database stores samples locally and does not import historical playtime from store accounts.

Bundled requirements and benchmark references (reviewed November 28, 2026):

- [Marvel’s Spider-Man 2](https://store.steampowered.com/app/2651280/) and [Black Myth: Wukong](https://store.steampowered.com/app/2358720/).
- [Laptop CPU reference](https://www.cpubenchmark.net/cpu.php?cpu=AMD+Ryzen+7+7445HS), [desktop CPU comparison](https://www.cpubenchmark.net/compare/3097vs3481vs3715/Intel-i5-8400-vs-AMD-Ryzen-5-3600-vs-AMD-Ryzen-3-3100), [Ryzen 5 1600 reference](https://www.cpubenchmark.net/compare/2984vs3715vs3481vs3859/) and [graphics model averages](https://www.videocardbenchmark.net/common_gpus.html).

Steam cover images are loaded from the local library cache. Select **Settings > Choose picture** on any title to save a custom PNG or JPEG. Custom covers persist across refreshes.

**Uninstall** opens Steam removal, the Epic library or Windows Installed apps. Before proceeding, back up each folder containing progress. NEXORA copies the selected folder recursively and checks each copy against the original using SHA-256. Copy the files back to their original location to restore. Close the game first. The publisher manages removal; user-created mods and external caches can remain.

Steam and Epic entries expose official file verification. Steam receives a verification request. For Epic, choose Manage > Verify in the opened library.

## Store support

| Provider | Local evidence | Launch route |
| --- | --- | --- |
| Steam | Steam registry path, Steam library index and app manifests with existing install folders | Registered Steam game URI |
| Epic | Installed Epic manifests with an existing launch executable | Official Epic install-location URI |
| GOG | GOG Windows game registrations with an existing executable | Registered game executable |
| Rockstar | Rockstar registry install folders containing a recognized Play title launcher | Publisher's Play executable |
| Ubisoft Connect | Uplay game uninstall registrations with an install location | Registered Ubisoft launch URI |
| Manual | Executable selected in the Windows file picker | Selected executable with its parent as working directory |

Coverage depends on the publisher's installed metadata. Steam tools can appear alongside games. Rockstar coverage is restricted to the Play launchers listed in the adapter. Multiple storefront editions can appear separately. Store authentication, ownership checks and prerequisites are handled by the game and its publisher.

## System features

- **Refresh games** searches the supported launchers again and reports the number of newly discovered entries.
- **Security scan** reads the game folder recursively in 1 MiB chunks and calculates SHA-256 for every readable regular file. For a manually added executable inside a bin folder, choose the installation folder in the scan dialog. Linked or inaccessible entries are listed as skipped. Archives receive whole-file fingerprints.
- Local checks flag misleading double extensions, direction overrides and executable markers under document or media extensions. These limited indicators can miss malware. An unfamiliar filename, mod or unofficial build alone does not establish a detection.
- Online mode sends only fingerprints to the official VirusTotal file-report endpoint using the key entered in the dialog. Results include engine counts, paths, unknown hashes and unfinished coverage. The app caches reports for 24 hours, groups duplicate content, spaces new lookups 16 seconds apart, and lets you stop. Review the applicable API limits and usage terms before distribution. [VirusTotal file reports](https://docs.virustotal.com/reference/file-info) · [API usage terms](https://docs.virustotal.com/reference/public-vs-premium-api)
- Lightweight mode suspends NEXORA hardware sampling and remembers the choice. In normal mode the System tab samples on entry and five seconds after each completed sample.
- High performance selects the existing Windows plan when available. The launcher saves the previous plan in SQLite before the switch. Use **Restore previous settings** when finished, including before uninstalling. If another application subsequently selects a different plan, restore retains that newer choice.
- CPU and memory readings come from Windows CIM. GPU utilization comes from the first GPU reported by the installed NVIDIA driver utility. Missing readings appear as unavailable.
- SQLite stores the local library and saved plan in the current user's local application data folder, under `app.nexora.launcher`. The repository contains source and fixtures only.

## Build on Windows x64

Install Node.js 22 LTS, stable Rust with the MSVC host, Visual Studio Build Tools with Desktop development with C++ and a Windows SDK, and WebView2. From the project root:

```powershell
npm.cmd ci
npm.cmd run tauri dev
```

For a release build with the same per-user installer as the published setup:

```powershell
npm.cmd run tauri build -- --ci --no-bundle
./packaging/build.ps1 -Launcher src-tauri/target/release/nexora.exe -OutputFolder release
```

The executable is written into `src-tauri/target/release/` and the installer into `release/` at the project root. A custom Cargo target directory overrides the output location. See [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/).

## Verification

```powershell
npm.cmd run build
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File tests/discovery.ps1
```

The discovery tests simulate five store registrations, a second Steam library, an incomplete install and a malformed manifest. They use temporary files and simulated registry reads. The GitHub Actions workflow builds the Windows installer on pushes and pull requests. A live release check should cover official title handoff, manual add and relaunch, authenticated VirusTotal reporting, and switching/restoring an existing High performance plan on compatible hardware.


For the optional UI suite, build the frontend, make Playwright available to Node and install Microsoft Edge. Run `node tests/ui.cjs` from the repository root. It uses simulated hardware, accounts and games. The PowerShell tests include a simulated Steam update and mock friends response. Real controllers, game-specific sensors, cloud transfers, Discord and Steam accounts require a separate live check.

## Windows Setup EXE

For the per-user MSI installer with a responsive Finish button, first build the launcher with npm run tauri build -- --no-bundle. Then run:

    powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File packaging/build.ps1 -Launcher src-tauri/target/release/nexora.exe -OutputFolder release

Use the actual executable path when using a custom Cargo target directory. Setup packages the release inside a Windows Installer database and handles installation off the UI thread.

## Version 1.0.0

### Game night

In **Big Picture**, select a game with a standard mapped gamepad (D-pad or left stick), press A or Cross to play, and B or Circle to exit. Keyboard equivalents are arrows, Enter and Escape. Click a card then Play with a mouse. Windows must recognize the controller. Game settings has separate cover and banner controls. System offers four themes and a colour picker. The splash respects reduced motion.

**Alt + N** toggles a click-through overlay for windowed or borderless games. If another app owns the shortcut, use System → Toggle overlay. Exclusive fullscreen may hide it. Launch through NEXORA and leave it running. The last detected game supplies the session name and the readings are sampled about every 12 seconds. They expire after 32 seconds. Optional [PresentMon](https://github.com/GameTechDev/PresentMon) CSV input reads the selected local file only for this run. Capture to a continuously updated CSV containing ProcessID and FrameTime or MsBetweenPresents. The displayed rate averages up to 60 intervals for the matching process and swap chain. Missing or stale input yields a dash.

Smart booster is off by default. When enabled it requests the installed High performance plan after game detection and restores a plan it changed when samples expire or on normal exit. After a crash, check System → Restore previous settings. A manual plan is independent. Optional temperature reminders require reported sensors and use your own thresholds. They have no control over the hardware. Performance review compares whole-system utilization across sessions. It gives hints, not a hardware diagnosis.

Dashboard includes calendar month totals, sessions and the five most played titles. Sessions spanning a month boundary contribute their actual recorded seconds to each month. Storage groups measured game folders by drive and shows each share of the total.

### Checks and connections

- Security scan keeps the latest 20 reports per title in local SQLite. Each complete local pass replaces that folder's comparison inventory of paths and SHA-256 hashes. Skipped files prevent replacement. Reports count file differences and list up to 100 examples. Check again after updates. Changes alone do not identify malware.
- Steam updates are read from installed Steam manifest flags at startup and every five minutes. Use Steam Downloads to install them. No game patches are installed by NEXORA.
- Open Steam Friends directly or request an in-app snapshot using your own SteamID64 and Web API key. The [Steam friends API](https://partner.steamgames.com/doc/webapi/ISteamUser) may withhold private lists. The key is sent to Steam via the [authentication header](https://partner.steamgames.com/doc/webapi_overview/auth) and discarded after the request. NEXORA saves the SteamID locally.
- Enable [Discord Rich Presence](https://docs.discord.com/developers/topics/rpc) only to share tracked game titles. Supply a Discord application ID and run the desktop client. Disconnect to close the local connection. No Discord token is required.
- **Report a bug** opens a GitHub issue form for review. It does not submit anything.
- **Cloud folder sync** is opt-in per game. Choose a dedicated private folder managed by an existing sync app. The current and future snapshots are copied as plain files. Keep the folder fully local without links or cloud placeholders. Verify remote completion in the provider's app. On another PC download the entire NEXORA-<timestamp> folder to a regular local folder, then use **Import synced snapshot** and **Restore copy**. No automatic overwrite or merging occurs. A conflicting version stops sync. Disconnecting retains existing copies. Changing the save folder disables both automatic backup and mirroring.

### Library and local backups

Star a game in Library and assign Backlog or Completed separately. Recent shows up to ten matching titles with recorded playtime. Collections use local WebView storage alongside custom descriptions.

In Game settings, choose a dedicated local save folder while the game is closed. The first snapshot is immediate. Optional pre-launch backup verifies the latest copy and skips unchanged files. A failure pauses launch until you resolve the problem or disable automatic backup. Changing the folder resets automatic backup. Verify free space first. Each changed snapshot is a full copy and older copies remain until removed manually.

Snapshots live under %LOCALAPPDATA%\app.nexora.launcher\Save backups. Keep library.sqlite3 with your backups for version history. Restore copy verifies the snapshot and creates a new subfolder at the selected destination. Close the game and review cloud sync before manually copying restored files into the original location. Older uninstall-only backups remain separate and can be accessed in Explorer.

New profiles see a four-step welcome dialog. Next and Back move through it. Got it or Escape closes it. The presence of an existing games table identifies returning users. A fresh profile uses the same data location across later updates.

The library checks known local launch targets and folders on load, refresh, window focus and approximately every 30 seconds while visible and idle. Missing manual entries disappear from the active list. Restore the original path and refresh to bring them back. Stored history and artwork are independent. Steam and Ubisoft use registration and installation folders. Epic also uses the executable in the manifest when available.

## Release maintenance

Keep the application identifier and MSI UpgradeCode stable. Change the ProductCode and release versions together for each upgrade. The current build is unsigned for Windows Authenticode. Keep private keys outside the repository. The packaging script creates the installer. The separate sign-release.ps1 script signs latest.json with a Windows user-protected RSA key matching src-tauri/windows/release.xml. An independent fork must provision its own key pair and trust anchor. Only public verification material belongs in source control.

NEXORA checks https://github.com/Tanjiro528/NEXORA at startup for the latest published release. Attach latest.json and the exact NEXORA-1.0.0-x64-Setup.exe it signs to the same release. Future releases use the corresponding versioned filename. System > Software updates lets users check GitHub, disable checks or use a local folder or direct HTTPS directory. Only GitHub release downloads may follow redirects to approved GitHub hosts. The app checks at startup and asks the user to open the verified installer. Test with a non-production profile before release. CI builds a test artifact and does not publish a release.
