# Tinycorder

[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/17716/badge)](https://www.bestpractices.dev/projects/17716)
[![OpenSSF Scorecard](https://api.securityscorecards.dev/projects/github.com/25Dark25/Tinycorder/badge)](https://scorecard.dev/viewer/?uri=github.com/25Dark25/Tinycorder)

Lightweight screen recorder for Windows and Linux (macOS experimental): on Windows a single ~8 MB
`.exe`, on Linux a ~4 MB Flatpak. It does one thing, record, and leaves out streaming, scenes and
plugins.

On Windows, recording 1080p60 with audio takes about 200 MB of memory and 1.5 % of the CPU
([how it was measured](#resource-use)).

**Website and downloads: <https://25dark25.github.io/Tinycorder/>**

<img src="docs/images/main-window.png" alt="Tinycorder recording: the preview, the Sources, Audio Mixer and Controls docks, and the timer" width="838">

<img src="docs/images/record.webp" alt="Start Recording, a few seconds of recording, Stop Recording and the saved file" width="838">

**Contents:** [Quick start](#quick-start) ·
[Requirements](#requirements) ·
[Resource use](#resource-use) ·
[Interface](#interface) ·
[Features](#features) ·
[Linux](#linux) ·
[macOS (experimental)](#macos-experimental) ·
[Configuration](#configuration) ·
[Known limitations](#known-limitations) ·
[Verifying a release](#verifying-a-release) ·
[Code signing policy](#code-signing-policy) ·
[Privacy](#privacy) ·
[Security](#security) ·
[Development](#development) ·
[License](#license)

## Quick start

1. Download Tinycorder from [Releases](https://github.com/25Dark25/Tinycorder/releases) (see
   [Requirements](#requirements)):
   - **Windows, installer**: `tinycorder-X.Y.Z-windows-x64.msi`. It needs no administrator rights,
     installs to `%LOCALAPPDATA%\Programs\tinycorder` and adds *Tinycorder* to the Start menu and, if
     you tick the box, to the desktop. A newer `.msi` upgrades it in place; uninstall it from
     *Settings › Apps*.
   - **Windows, portable**: `tinycorder-X.Y.Z-portable-windows-x64.zip`. Unzip it anywhere and run
     `tinycorder.exe`. To keep its settings in that folder too, see [Configuration](#configuration).
   - **Linux**: `tinycorder-X.Y.Z-linux-x86_64.flatpak`. Install it with
     `flatpak install --user tinycorder-X.Y.Z-linux-x86_64.flatpak` (it fetches the runtime from
     Flathub the first time). `flatpak update` keeps it up to date. Without
     downloading it first:
     `flatpak install --user https://25dark25.github.io/Tinycorder/flatpak/tinycorder.flatpakref`.
   - **Arch Linux**: an unofficial community package, which can be some versions behind. Follow
     the steps in [obslite-arch](https://github.com/jaweed3/obslite-arch): they add its signing
     key and its repository to `pacman`. To record it also needs an H.264 encoder, from
     `gst-plugins-bad` (VA-API, NVENC) or `gst-plugins-ugly` (x264).
   - **macOS**: experimental, one command builds and installs it; see [macOS](#macos-experimental).
   - **With Rust**: `cargo install tinycorder --locked` builds it from
     [crates.io](https://crates.io/crates/tinycorder), and running it again updates it. It needs what
     a build from source needs; see [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).
2. On Windows, SmartScreen may warn the first time, as the files have no Windows code signature yet.
   They are signed with OpenPGP instead: [check your download](#verifying-a-release), then choose
   *More info* and *Run anyway*. The installer shows an unknown publisher for the same reason.
3. Press *Start Recording*, or `Ctrl+Alt+R`. By default it records the main display and desktop
   audio at 60 fps, native resolution and *High* quality to your *Videos* folder. The microphone is
   off at first; turn it on with its switch in the *Audio Mixer*. On Linux, most desktops first ask
   which screen or window to share.

## Requirements

> **Status: stable (1.5.1).** Tested on one Windows 11 laptop and three Linux desktops;
> [docs/TESTING.md](docs/TESTING.md) says what was and was not verified. It has not had any security
> audit or independent code review. Most of the code was written with an AI coding assistant (Claude
> Code) and then built and tested as described there.

- **Windows** 10 version 2004 or later, or Windows 11. The N and KN editions need the Media Feature
  Pack to record (*Settings › Optional features*).
- **Linux**: Flatpak and PipeWire, and either a desktop with the screen-sharing portal (GNOME, KDE
  Plasma and most Wayland desktops) or an X11 session, such as Cinnamon, MATE or Xfce on Linux Mint.
  Tested: GNOME 50 on Wayland (Ubuntu 26.04, in a virtual machine) with the x264 software encoder,
  COSMIC (Pop!_OS 24.04) with Intel VA-API, and Linux Mint 22.3 Cinnamon on X11 in a virtual
  machine. Not tested: KDE Plasma, GNOME on X11, AMD, and recording with NVENC.
- **macOS** 14 or later: experimental, built from source only; see [macOS](#macos-experimental) for
  what was and was not tested.
- **A GPU with a working driver** (NVIDIA, Intel or AMD). Its hardware H.264 encoder is used;
  without one, a software encoder takes over (more CPU). Tested on Windows: Intel Quick Sync, and
  the software encoder.

## Resource use

| | Idle (preview + audio) | Recording 1080p60 + audio |
|---|---|---|
| Windows: memory | ~80 MB | ~200 MB |
| Windows: CPU | ~0.3 % | ~1.5 % |
| Linux: memory | ~115 MB | ~225 MB |
| Linux: CPU | ~0.2 % | ~0.7 % |

<details>
<summary>How it was measured</summary>

On a laptop with an Intel Core i7-13620H (16 threads) and an RTX 4060 GPU, encoding on its Intel
integrated GPU, without a webcam. The CPU is a share of all 16 threads.

- **Windows 11**: private memory, idle on a still screen and recording with Quick Sync with the
  window open.
- **Linux**: the Flatpak on Pop!_OS 24.04 (COSMIC, Wayland), recording the whole screen with VA-API;
  memory is the proportional set size (PSS) of every process in the Flatpak's sandbox. NVENC or a
  software encoder costs more, as each frame is copied and converted on the CPU.

</details>

## Interface

A dark window with everything in view, in the system's language (change it in *Settings ›
General*): the preview on top and, below it, *Sources*, *Audio Mixer* and *Controls*. What is not
seen at first sight:

- Right-click the preview to take a screenshot, or to untick *Enable Preview*: with something moving
  on the screen, Tinycorder then uses about a third less CPU while the window is open.
- Click a source for its options, such as the cursor, a region or *Stretch to 16:9*, which fills the
  16:9 frame with a narrower source (with a region selected, it does nothing).
- The volume sliders go up to +12 dB for a quiet source; a double click goes back to 100 %.
- The system tray icon is grey when idle, in colour while recording and half transparent while only
  the replay buffer runs. Its menu has the recording, replay and screenshot actions; a left
  click shows the window.

## Features

### Picture

- **Display or window capture**, with or without the cursor. On Windows a
  display is duplicated (DXGI Desktop Duplication), which also records a game in exclusive
  full screen; windows go through Windows Graphics Capture, and a window that fills its screen alone
  (a game in full screen) is recorded by duplicating that screen. There, a display in HDR is
  recorded in the usual range (SDR), with its colours converted.
- **Region recording**: drag a rectangle on the preview to record only that part. On Windows, a red
  border on the screen shows where the region of a display is while it is recorded. It is not in the
  video, and *Show Region Border*, in the source's options, turns it off.
- **Vertical 9:16 recording** for TikTok, Shorts or Reels: *Vertical Region 9:16…*, in the options of
  the source, gives a frame of that shape; click on the preview to place it (608×1080 on a 1080p
  screen), or drag to draw a smaller one.
- **Webcam overlay** (picture-in-picture): drag it on the preview to move it, or its corner to
  resize it, also while recording. It stays there for the next start.
- **A camera or USB capture card by itself** (Windows): with *Record Only the Camera*, in the camera's
  options, it fills the recording in place of the screen, at up to 1080p and 60 fps. Windows lists
  a capture card's sound as a microphone: choose it in *Settings › Audio*.
- **Hardware scaling** to 1440p, 1080p or 720p (downscale only, aspect ratio preserved).
- **Constant frame rate** (30, 60 or 120 fps), suitable for video editors. When the screen does not
  change the last frame is repeated; when the machine falls behind, slots are skipped and reported
  as dropped frames. 120 is for screens of 120 Hz or more; sizes that H.264 cannot take at 120,
  such as 4K, are recorded at 60.
- **Screenshots** as full-resolution PNG, with the region and webcam applied, also copied to the
  clipboard.
- **Sharp preview**, legible also for text, at 5 fps (up to 30 in *Settings › General*, which
  uses more CPU). The webcam in the preview follows the same rate. Recordings are not affected.

### Sound

- **Desktop audio and microphone**, mixed together. If they go over the maximum, a limiter lowers
  the volume at those moments instead of letting it distort, and the mixer says so.
- **Application audio** (Windows 10 version 2004 or later): the sound of a single application (and
  its child processes), e.g. a game without Discord, as its own mixer channel. Desktop audio then
  leaves that application out.
- **Separate audio tracks** for editing (*Settings › Recording*, off by default): each source on its
  own track at its volume (Desktop Audio, Microphone, then the application), and the mix as the last
  track, which is what players play.
- **Microphone noise suppression** with RNNoise.

### Recording

- **H.264 + AAC in MP4**, which plays everywhere, with the GPU's hardware encoder (NVENC, Quick Sync
  or AMF on Windows), or a software encoder if the GPU has none.
- **Recordings survive a crash**: if Tinycorder stops mid-recording, the file keeps all but about the
  last half second, and the next time Tinycorder starts it turns that file into a regular MP4. If the
  whole PC stops (a power cut, a system crash), what the system had not yet written to the disk is lost
  too: on Linux that can be the last half minute or a little more, or all of a recording just started.
- **Pause and resume** without gaps: paused time never reaches the file, in video or audio.
- **Replay buffer**: keeps the last 20 s (5–600, in *Settings › Recording*) in memory,
  and *Save Replay* writes them to a new MP4. It can run on its own or together with a recording;
  one started while it runs begins at once. When it stops by itself (the captured window was
  closed), what it held can still be saved. It takes about 30 MB of memory for 20 s at 1080p60 in
  *High* quality.

### Around it

- **Global hotkeys** for start/stop (`Ctrl+Alt+R`), pause/resume (`Ctrl+Alt+P`), the replay buffer,
  saving a replay, screenshot, muting the microphone and push-to-talk (heard only while the hotkey
  is held; on Windows it can be Ctrl, Alt, Shift or Caps Lock alone). They work from any
  application, and each can have a second combination.
- **Hidden from capture** (Windows and macOS): the Tinycorder window never appears in
  recordings or in its own preview.
- **Starts with Windows**, if you want: *Settings › General › Start with Windows* opens it at sign-in
  in the system tray, and *Settings › Recording* can start the replay buffer whenever it opens, or
  once the window you record does. While the buffer is on, the screen does not turn off by itself.
- **11 languages**: English, Spanish, German, French, Italian, Polish, Brazilian Portuguese,
  Russian, Japanese and Chinese (Simplified and Traditional). Brazilian Portuguese was translated by
  a user; all the others but English and Spanish are machine translations, so corrections are
  welcome: each is one file in [src/i18n/](src/i18n/).
- **Update notice** (Windows): at start-up it asks GitHub for the latest release and, if there is a
  newer one, says so; *Settings › General* turns it off. Nothing is downloaded unless asked. *Update
  now*, in a copy installed with the installer, downloads the new one, checks it against its SHA-256
  published by GitHub and installs it; the portable version links to the website.

## Linux

- **Screen or window**: *Sources › + Add Source › Screen or Window Capture…* asks the desktop, which
  shows its sharing dialog. With *Remember this decision* ticked it asks only once; choosing the
  source again asks again. Works on Wayland and X11 (through PipeWire).
- **Display Capture on X11**: in an X11 session each monitor is listed in *Sources › + Add Source ›
  Display Capture* and read directly, without a dialog, also where the desktop has no screen-sharing
  portal (Cinnamon, MATE, Xfce). It is the first source on a new installation there.
- **Window Capture on X11**: windows are listed there too, in *Window Capture*, and recorded whole
  with others in front of them. A minimized window, or one on another workspace, may keep its last
  picture until it is shown again.
- **Global hotkeys** go through the desktop, which keeps them: Tinycorder proposes its combinations
  and GNOME asks to confirm them; they can be changed in the system's keyboard settings.
  A shortcut the desktop keeps cannot be typed into a hotkey field in Tinycorder.
  Push-to-talk needs a desktop that tells when a shortcut is let go; otherwise the
  microphone stays on after the first press.
- **Webcam**: the desktop asks for permission the first time a camera is chosen.
- **Encoding** with GStreamer: VA-API (Intel/AMD) or NVENC if the GPU has them, otherwise x264.
  With VA-API the desktop's frames go to the encoder without leaving the GPU, the region and the
  webcam included.
- **Not on Linux**: application audio, starting with the system or with the replay buffer on,
  minimizing or closing to the tray, hiding Tinycorder from capture (Wayland cannot keep a window
  out of a capture) and the update notice. So a capture of the whole screen
  shows Tinycorder, with its preview inside itself; capture a window instead, or minimize Tinycorder
  while recording. Screenshots are copied to the clipboard on X11 only.
- **Privacy**: the Flatpak has no network access. It can use the display, the GPU, the sound
  server (desktop audio and the microphone; there is no portal for desktop audio) and the *Videos*
  folder; the screen, the webcam, hotkeys and any other folder go through the desktop, which
  asks. The full list, with the reason for each, is in
  [the manifest](packaging/flatpak/io.github._25Dark25.Tinycorder.yml).

## macOS (experimental)

Experimental and built from source only: there is no signed or notarized app and no macOS
release. I don't have a Mac to check it on, so reports that give the Mac model and the macOS
version help a lot.

To install it, paste this in *Terminal*. It installs the Xcode Command Line Tools (macOS asks
first) and Rust when they are missing, builds the latest release (about 5 to 15 minutes, with
3 GB of free disk space) and puts *Tinycorder* in *Applications*. Run it again to update:

```sh
curl -fsSL https://raw.githubusercontent.com/25Dark25/Tinycorder/main/packaging/macos/install.sh | sh
```

Built on the Mac itself, the app is not quarantined, so it opens without a Gatekeeper warning
although it is not notarized. It is signed ad hoc, which macOS ties to one build, so after each
update it asks again for the Screen Recording, Camera and Microphone permissions. To remove it,
delete *Tinycorder* from *Applications* and `~/Library/Application Support/tinycorder` (its
settings), and run `rustup self uninstall` if Rust is not used for anything else.

Native, without GStreamer: ScreenCaptureKit captures displays, windows and desktop audio,
VideoToolbox encodes H.264 and AudioToolbox AAC, written to the same fragmented MP4 that is
repaired after a crash.

- **Tested**, on macOS 27 on a MacBook Air (M4): Display and Window Capture, desktop audio, the
  built-in microphone and camera, regions, pause, the replay buffer, the preview, screenshots and
  recording from the interface.
- **Tested only on virtual Macs** (macOS 15 and 26, Apple silicon and Intel): starting, recording,
  *Application Audio Capture*, global hotkeys, the menu-bar icon's menu, and the message when
  microphone access is denied.
- **Not tested yet**: real Intel Macs, macOS 14, and other microphones and cameras. It uses
  ScreenCaptureKit calls from macOS 14, so it does not run on older versions.
- **Permissions**: the first capture asks for *Screen Recording* (*System Settings › Privacy &
  Security*); macOS then wants Tinycorder opened again.
- **Not on macOS yet**: *Stretch to 16:9*, starting with the replay buffer on, minimizing or closing to
  the tray, push-to-talk on a key alone and the update notice.

## Configuration

Everything is set from the interface (*Settings* and the docks) and saved in `settings.json`. Delete
that file to go back to the defaults.

| | Folder of `settings.json` |
|---|---|
| Windows | `%APPDATA%\tinycorder` |
| Linux, Flatpak | `~/.var/app/io.github._25Dark25.Tinycorder/config/tinycorder` |
| Linux, other builds (such as the Arch package) | `~/.config/tinycorder` |
| macOS | `~/Library/Application Support/tinycorder` |

*File › Export Settings* saves a copy of the settings in use wherever you choose, as a backup or to
take them to another copy of Tinycorder. To make the portable version fully portable, for example on
a USB drive, save it as `settings.json` next to its `tinycorder.exe`. From its next start, that copy
keeps its settings there and leaves `%APPDATA%` alone. The folder must be one Tinycorder can write
to, so not *Program Files*.

With *Show notifications* on (*Settings › General*), a notification says when a recording, a replay
or a screenshot has been saved or could not be, and when the replay buffer stopped by itself. On
Windows, the recording and replay buffer hotkeys also show a small notice at the top of the screen,
kept out of every capture. For notifications the app registers its name there in
`HKCU\Software\Classes\AppUserModelId\io.github.25Dark25.Tinycorder`; uninstalling removes it, and
with the portable version it can be deleted by hand.

Recordings are named after their start time (`2026-10-16 13-45-02.mp4`), and replays and screenshots
likewise (`Replay 2026-10-16 13-45-02.mp4`, `Screenshot 2026-10-16 13-45-02.png`), in the language
of the interface.

## Known limitations

### General

- The hardware encoder takes 0.2–1 s to start; that span is not recorded (the status bar shows
  *Starting…*).
- Until Tinycorder starts again, a recording cut short by a crash or a power cut is a fragmented
  MP4: it plays, but some players show no duration and some editors may not open it.
  `ffmpeg -i in.mp4 -map 0 -c copy out.mp4` turns it into a regular MP4 too, with all its audio tracks.
- One display or window source plus an optional webcam, or on Windows the webcam by itself. No
  streaming, scenes, video filters or other codecs: Tinycorder only records.
- A window resized while recording keeps the recording's size: on Windows it is scaled down to
  fit (never up, so a smaller window stays sharp) and centred, with black around it; on Linux it
  is cropped or padded with black, except with *Stretch to 16:9* and a GPU, where it stays
  stretched to the frame.
- On a laptop with two GPUs the image is captured, and so encoded, on the GPU driving the display
  (usually the integrated one).
- A replay starts at a keyframe (one every 2 s), so it is up to 2 s longer than the maximum
  replay time.
- Noise suppression downmixes the microphone to mono.
- Hotkeys need Ctrl or Alt (F-keys excepted). They pause while Settings waits for a new
  combination and until you release the keys.

### Windows

- On Windows 10, Window Capture shows a yellow border around the captured window on screen (not in
  the recording), which apps can't remove; not while the window fills its screen (a game in full
  screen), nor with Display Capture.
- While the Windows session is locked, Windows delivers no new frames.
- On a PC without a GPU driver (for example a virtual machine without graphics acceleration) the CPU
  does all the work, and a slow one may lose frames. A lower *Resolution* or *FPS* helps.
- Push-to-talk can also be Ctrl, Alt, Shift or Caps Lock alone; while it is, Tinycorder is told of
  every key press (it looks only at that key), as Windows has no other way to watch a key alone.
  The key still does what it does in Windows, such as Caps Lock turning capitals on.
- With desktop audio set to a specific output device (not *Default*), desktop audio still includes
  the application captured on its own, so that application is heard twice. The application is
  chosen among applications with a window or active audio playback, and found again by executable
  name. During recording or replay, one opened later can take about a second to get its own channel.
  Until then its sound can be in desktop audio, even if muted, and desktop audio pauses for about a
  tenth of a second as it leaves it.
- The installer is per user: each Windows account that wants Tinycorder installs it. Uninstalling
  keeps the settings in `%APPDATA%\tinycorder`.

### Linux

- With no network access, the Flatpak has no update notice of its own: `flatpak update`, or a
  software centre that updates Flatpaks, does it.
- Obs Lite, this application's former name, is not updated to Tinycorder: `flatpak update` says so for
  Obs Lite 1.2.0 and leaves it as it is. Uninstall it and install Tinycorder. To keep the settings, run
  this before you open Tinycorder:
  `cp -r ~/.var/app/io.github._25Dark25.ObsLite ~/.var/app/io.github._25Dark25.Tinycorder`
- A folder outside *Videos* can only be chosen with *Browse*, which grants access to it.
- Cinnamon, MATE and Xfce (Linux Mint and others) have no portals for screen sharing or global
  shortcuts: use *Display Capture* or *Window Capture* (X11); hotkeys do not work there.
- COSMIC (Pop!_OS 24.04) has no global-shortcuts portal yet, so hotkeys do not work there. Its
  screen-sharing portal crashes now and then: a recording keeps going, with the picture frozen for
  under a second.

## Verifying a release

Each release zip, installer and Flatpak bundle has a detached signature (`.asc`) made with this
OpenPGP key:

```
A7FC EDEA D7E6 C343 7312  284A 442D A687 E0FF 73EE
```

1. Import the key and check that the fingerprint matches the one above **and** the one published
   in at least one other independent place (for example <https://github.com/25Dark25.gpg>):

   ```sh
   curl -sL https://github.com/25Dark25.gpg | gpg --import
   gpg --fingerprint A7FCEDEAD7E6C3437312284A442DA687E0FF73EE
   ```

2. Verify the signature of the zip (or, the same way, of the `.msi` or the `.flatpak`):

   ```sh
   gpg --verify tinycorder-1.5.1-portable-windows-x64.zip.asc tinycorder-1.5.1-portable-windows-x64.zip
   ```

   The output must say `Good signature` and show the fingerprint above.

3. Optionally, compare the file's SHA-256 with the one in the release notes:
   `sha256sum tinycorder-1.5.1-portable-windows-x64.zip`, or on Windows
   `Get-FileHash tinycorder-1.5.1-portable-windows-x64.zip -Algorithm SHA256`.

Releases after 0.8.0 also have a build provenance attestation from GitHub for each file. It shows
that the file was built by this repository's *Release build* workflow, and from which commit. With
the [GitHub CLI](https://cli.github.com/):

```sh
gh attestation verify tinycorder-<version>-portable-windows-x64.zip --owner 25Dark25
```

It names the repository each file was built in: up to 1.3.0 by the name it had then,
`25Dark25/ObsLite`.

Releases after 0.9.9 also have that attestation as a file (`tinycorder-<version>.sigstore.json`, for
`--bundle`) and, for each system, a list of the crates compiled into the program (an SBOM in
CycloneDX format, `*.cdx.json`).

`gpg` ships with [Gpg4win](https://gpg4win.org/) and with Git for Windows.

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
[SignPath Foundation](https://signpath.org).

- Committers and reviewers: [25Dark25](https://github.com/25Dark25). Pull requests from others
  are reviewed before merging, including changes to the workflows and build files.
- Approvers: [25Dark25](https://github.com/25Dark25).

Once signing starts, only `tinycorder.exe` and the MSI installer are signed, and only when built by
[`release-build.yml`](.github/workflows/release-build.yml) on GitHub's hosted runners from `main`.
Every signing request is approved by hand. Windows will then show *SignPath Foundation* as the
publisher.

Privacy policy: see [Privacy](#privacy). Tinycorder collects no data and has no telemetry. Its only
automatic network request is the update check at start-up (Windows only), on by default, which asks
GitHub for the latest version and can be turned off in *Settings › General*.

## Privacy

Tinycorder collects no data: no telemetry, no crash reports, no analytics, no accounts. Nothing it
records is uploaded or sent anywhere. Recordings, replays and screenshots are written only to the
folder in *Settings › Recording* (*Videos* by default; screenshots use the same folder), and the
settings to the file named in [Configuration](#configuration). On Windows it goes online only to
GitHub, in these cases:

- **Update check**, on by default: at start-up it asks `api.github.com` for the latest release.
  *Settings › General* turns it off. *Help › Check for updates…* makes the same request when you
  choose it.
- ***Update now***, only when you click it: it downloads the new installer from
  `github.com/25Dark25/Tinycorder/releases`.

Those requests carry nothing but the program's name and version (`tinycorder/<version>`); GitHub sees
your IP address like for any web page, under the [GitHub Privacy
Statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).
Links in the app (the website, a release page) open in your browser. *Help › Diagnostics…* shows text
for you to copy into a bug report; it is made when you open it, and neither saved nor sent. For no network at all on
Windows, turn the update check off, or block Tinycorder in Windows Firewall. On Linux and macOS,
Tinycorder makes no network requests, and the Flatpak has no network access at all: `flatpak
update`, or your desktop, asks GitHub Pages for its new versions, not Tinycorder.

## Security

Please report vulnerabilities privately; see [SECURITY.md](SECURITY.md).

## Development

It needs Rust 1.95 or later and, on Windows, the MSVC Build Tools with the Windows SDK:

```powershell
cargo build --release
.\target\release\tinycorder.exe
```

[docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) has the rest: building on Linux and macOS, the self-test,
the installer, the website and how the code is organised. Before a pull request, see
[CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE). Each release also ships `THIRD-PARTY-LICENSES.html` with the licenses of the crates
compiled into the program. The macOS app contains the font Noto Emoji, under the
[SIL Open Font License](packaging/macos/noto-emoji-license.txt).
