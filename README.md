# NEXORA

A local Windows 11 game launcher built with Tauri 2, React, TypeScript, Rust and SQLite. Version 1.1.2 is an unsigned x64 desktop build.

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

CPU and memory utilization come from Windows. Pulse reads GPU utilization, dedicated memory, temperature and power where exposed. CPU and memory temperature/power require corresponding sensors in a running LibreHardwareMonitor WMI provider. Game drive utilization and temperature depend on Windows disk counters. Sensor availability varies by device. Lightweight mode pauses sensor collection while playtime detection continues. The database stores samples locally and does not import historical playtime from store accounts.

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
- CPU and memory readings come from Windows CIM. The GPU overview shows the busiest adapter in the current sample. Missing readings appear as unavailable.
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


For the optional UI suite, build the frontend, make Playwright available to Node and install Microsoft Edge. Run `node tests/ui.cjs` from the repository root. It uses simulated hardware, accounts and games. Real controllers, game-specific sensors and cloud transfers require a separate live check.

## Windows Setup EXE

For the per-user MSI installer with a responsive Finish button, first build the launcher with npm run tauri build -- --no-bundle. Then run:

    powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File packaging/build.ps1 -Launcher src-tauri/target/release/nexora.exe -OutputFolder release

Use the actual executable path when using a custom Cargo target directory. Setup packages the release inside a Windows Installer database and handles installation off the UI thread.

## Version 1.1.2 — Background play

Close the launcher with X during launch or play to keep Pulse, playtime and the game overlay running. Click the NEXORA tray icon to reopen it, or right-click and select Quit NEXORA and stop monitoring. Quitting leaves the game running. If the launcher stays hidden, it exits after the final game watcher ends. A launch that never reaches a detectable game can wait up to five minutes. With no games launching or being tracked, X exits normally. The overlay remains limited to the foreground game. Session tracking still requires launching through NEXORA.

For the isolated Windows tray test, run the following in PowerShell from the project root after building the frontend. The example needs the same Common Controls v6 manifest as the release app. It uses two offscreen blank windows and simulated watcher lifetimes. The example has no embedded app icon and can emit a default icon warning.

    $manifest=(Resolve-Path src-tauri/examples/background_check.manifest).Path
    cargo rustc --manifest-path src-tauri/Cargo.toml --example background_check -- -C link-arg=/MANIFEST:EMBED -C "link-arg=/MANIFESTINPUT:$manifest"
    $target=if($env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR}else{"src-tauri/target"}
    & (Join-Path $target "debug/examples/background_check.exe")

## Version 1.1.0 — NEXORA Pulse

Open System to see each hardware adapter separately. The app enumerates DXGI adapters and matches their locally unique IDs to Windows GPU Engine counters. During a session with multiple GPUs it picks the busiest 3D engine for the tracked PID. Ties, idle samples and missing counters can leave the game GPU unknown. Device-wide utilization can differ from a game's engine load. Dedicated memory does not include shared system memory.

The Windows x64 build uses Visual Studio C++17, a Windows SDK and the existing Rust build. Driver libraries load from System32. AMD ADLX and NVIDIA NVML supply additional metrics. Intel IGCL is used for GPU temperature when supported. Multiple adapters from the same vendor fall back to Windows counters. AMD interface headers come from [ADLX](https://github.com/GPUOpen-LibrariesAndSDKs/ADLX/tree/58f816d5e2d362cdd8ab6962bda0d16d0705d79f) with the MIT license in src-tauri/pulse/adlx/LICENSE. CPU package temperature and power still need compatible LibreHardwareMonitor or OpenHardwareMonitor WMI sensors. NEXORA installs no kernel drivers.

### Frame capture

Version 1.1.1 starts the overlay on each tracked launch by default. Alt + N hides or shows it for the current game. Change the default in System → Live overlay. Lightweight mode pauses automatic capture. When tracing needs permission, Windows can ask once each launch. If you decline, FPS shows Locked. You can retry in System → Enable FPS for this game. A dash means no frame measurements are available. The optional Windows consent prompt starts a separate instance of the installed executable in collector mode. Only the collector requests elevation. It filters DXGI events to one PID and exits when the game, launcher or tracking session ends. No permanent group or service changes are made. Declining leaves hardware monitoring active. Some protected games, graphics APIs and account configurations may not expose any frame data.

Pulse pairs successful DXGI Present calls per thread, ignores test presents and uses the most active swap chain in a rolling five-second window. The rate estimates application submissions, not final displayed frames or generated frames. It requires six intervals. The 1% low is 1000 divided by the mean of the slowest 1% of millisecond intervals, with at least 100 intervals. Long frames exceed both 50 ms and twice the median. The session chart stores periodic snapshots, so spikes are per-window counts and cannot be summed into a session total. Lightweight mode stops sampling at the next process check.

Run cargo test from src-tauri for frame arithmetic, process and swap-chain input filters and adapter selection. The optional cargo test hardware_probe -- --ignored --nocapture prints local hardware readings and tests trace access for the test process. To validate live FPS, run a borderless DXGI game, compare the overlay to a known in-game counter, Alt-Tab, then exit and verify the collector exits and the history graph updates.

## Version 1.0.4

Choose a corner in System → Live overlay. Alt + N arms the overlay for the current run. It appears only when the tracked game has focus. The clock counts seconds from detection. Sensor samples update less often.

The earlier automatic PresentMon console integration has been replaced by Pulse. Manual CSV input remains optional.

## Version 1.0.3

### Choose your library

On the first launch of a fresh profile, choose Desktop or Console before the welcome tour. An existing profile keeps Desktop unless you select Console under **System → Appearance → Library view**. NEXORA remembers the selection on this PC. F5 controls fullscreen independently.

Desktop shows a list and game details. Console shows large covers. Navigate with arrows or a controller and press Enter or A to play. Open Details for the full game page, scans and settings. Back to Console returns to the grid. Both views share the same library, history and save backups.

### Background apps and memory

Go to **System → Background apps**. Cleanup starts off. Set individual apps to **Close before play** and use **Review before launch** to confirm each time. You can uncheck individual apps, play without closing anything or cancel. **Automatically close selected apps** sends those requests on every Play action without showing the review. Save work first. Calls, media and downloads can be interrupted. The whitelist (**Always keep open**) takes precedence. Choose **Automatically close all except whitelist** to include newly opened eligible apps on every launch. Rules match executable names, so copies with the same name share a rule. Rules are stored for the current Windows user in SQLite and apply to both layouts and the dashboard.

Refresh apps shows eligible running desktop apps with main windows, including minimized windows, plus saved rules. Services and tray-only processes are skipped. Windows paths, known security tools, launchers and game executables are filtered. Detection uses executable names and metadata, so whitelist any app you need to keep open. NEXORA checks game availability and performs enabled save backups first. It then checks the stored rules, session, process start time, owner and main window before requesting a normal close. An app can refuse, prompt to save or remain in the tray. After a short wait the game launches even if some apps remain open. NEXORA does not force termination or reopen apps. The memory label measures the working set of the main process. It is not a prediction of RAM recovered.

On an interactive Windows desktop, run `./tests/cleanup.ps1` to check stale window rejection, normal close and refusal on two disposable test windows. The UI tests cover review, whitelist persistence, automatic mode, skip and cancel.

### Game night

Press **F5** or click **Fullscreen** to expand the current launcher page. F5 again or Escape returns to windowed mode. Escape closes an open dialog first. In the fullscreen Library, use the D-pad or left stick to select a title, A or Cross to play and B or Circle to exit fullscreen. Windows must recognize the controller as a standard gamepad. Game settings has separate cover and banner controls. System offers four themes and a colour picker. The splash respects reduced motion.

**Alt + N** toggles a transparent, click-through row of metrics for windowed or borderless games. If another app owns the shortcut, use System → Toggle overlay. Exclusive fullscreen may hide it. Launch through NEXORA and leave it running. The last detected game supplies the session name and the readings are sampled about every 12 seconds. They expire after 32 seconds. Optional [PresentMon](https://github.com/GameTechDev/PresentMon) CSV input reads the selected local file only for this run. Capture to a continuously updated CSV containing ProcessID and FrameTime or MsBetweenPresents. The displayed rate averages up to 60 intervals for the matching process and swap chain. Missing or stale readings stay hidden.

Smart booster is off by default. When enabled it requests the installed High performance plan after game detection and restores a plan it changed when samples expire or on normal exit. After a crash, check System → Restore previous settings. A manual plan is independent. Optional temperature reminders require reported sensors and use your own thresholds. They have no control over the hardware. Performance review compares whole-system utilization across sessions. It gives hints, not a hardware diagnosis.

Dashboard includes calendar month totals, sessions and the five most played titles. Sessions spanning a month boundary contribute their actual recorded seconds to each month. Storage groups measured game folders by drive and shows each share of the total.

### Checks and connections

Steam game discovery and official launches remain available. There are no social account connections or Steam download notices.

- Security scan keeps the latest 20 reports per title in local SQLite. Each complete local pass replaces that folder's comparison inventory of paths and SHA-256 hashes. Skipped files prevent replacement. Reports count file differences and list up to 100 examples. Check again after updates. Changes alone do not identify malware.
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

NEXORA checks https://github.com/Tanjiro528/NEXORA at startup for the latest published release. Attach latest.json and the exact NEXORA-1.1.2-x64-Setup.exe it signs to the same release. Future releases use the corresponding versioned filename. System > Software updates lets users check GitHub, disable checks or use a local folder or direct HTTPS directory. Only GitHub release downloads may follow redirects to approved GitHub hosts. The app checks at startup and asks the user to open the verified installer. Test with a non-production profile before release. CI builds a test artifact and does not publish a release.
