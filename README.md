# Forge UI

**0.5.5 development build · Native Windows desktop studio · Rust**

Build a desktop around the way you use it. Start with a photograph, try a profile, or pair a changing landscape with a set of floating widgets. Studio, the widgets and wallpaper playback can run independently.

![Desktop studio with Ember Ridge and a clock](docs/studio.png)

## Widget update in 0.5.5

![Glass widgets on the Aurora wallpaper with example study tasks](docs/widgets.png)

Try **Designer** to compare the new clock faces and study controls. The timer shows progress and the checklist highlights the first unfinished task. The System widget shows physical memory in use alongside total capacity. The Gaming panel uses the selected style for its meters.

The widget sizes and data format are unchanged. This development build uses the same settings folder as 0.5.0. Stop any live 0.5.0 widgets and close the previous Studio before opening this build so Windows uses the updated renderer.

## Designer

![Designer showing three visual approaches to the same clock](docs/designer.png)

Choose **Designer** to style one of the five widgets. The first launch opens this view with the clock selected. The main sample enlarges one widget for inspection. The expand button shows the desktop layout at its actual proportions, including a temporary preview of the selected widget if disabled. Use **Enable widget** to include it in the draft, then **Show widgets** to publish.

| Style | Clock | Other widgets |
| --- | --- | --- |
| Editorial | Large numerals beside a landscape that changes with local time | Open spacing and progress rules |
| Glass | Tinted panel and a full Monday-first month calendar | Ring gauges, translucent surfaces and highlighted edges |
| Instrument | Analogue dial, digital time and a 24-hour progress scale | Segmented meters and compact labels |

Glass uses layered transparency and drawn highlights. It does not blur windows underneath. The clock updates on minute changes. The landscape uses a stylised 06:00–18:00 day and a moon at night.

- **Typeface** cycles through ten suggestions. **Installed fonts** opens the Windows picker for another family. Set weight and letter spacing separately. Windows can substitute the nearest weight a family supports. The theme stores font names and does not bundle or install fonts.
- **Accent, Text and Surface** accept a swatch, a six-digit hex value or a colour from the + button. **Reset colour** returns that role to automatic mode. Opacity affects the background. A zero-opacity surface has no visible corners to round.
- **Style all** copies the current look, typography, colour choices, corner radius and glow to the other layers. Each keeps its opacity, placement, pin and enabled state. **Reset layer** returns the selected widget to its defaults. Explicit layer overrides take priority over global appearance settings.
- **Ctrl+Z** and **Ctrl+Y** undo and redo draft changes, including drags. The current Studio session keeps up to 40 steps. Use **Undo wallpaper** for changes already applied to Windows.
- **Personalize** samples six colours from the selected picture. Auto links the theme accent to the current draft picture. A swatch or hex edit locks it. Click **Locked** to relink. Use the arrows beside the picture name in Designer to test a different image.

![Clock styles on bright and dark wallpapers](docs/clock-studies.png)

Text colour uses a small local brightness map of the selected picture and the expected widget position, fit, dimming and surface opacity. For Gaming, it uses the panel colour. This is an estimate. It does not capture the desktop or sample other applications. With a slideshow, widgets retain the published colours until the next publication. A translucent panel or a manual text colour can help on busy images.

## Start here

Open `Application\ForgeUI-0.5.5.exe` on Windows x64. If you downloaded a release, extract the entire Windows archive first. Leave `PresentMon` next to the executable for FPS support. The app includes eight 2560 × 1440 wallpapers and needs no Python or Rust installation. The Forge development executable is unsigned.

Automatic playback respects the Windows animation preference. The launch sequence assembles **FORGE UI** from rotating cubes. A line of light closes the seams before ten seconds of type transitions. Click or press **Esc** to skip it. Use **Settings** to replay or disable it.

- **Personalize** a draft with your own JPEG, PNG, WebP or BMP. Forge samples an accent and keeps the original untouched. The colour value accepts custom hex codes. Font, colour and glow style Forge widgets.
- **Save theme** stores the current design. Open it in **My themes**. Loading a profile or a saved theme replaces the current draft. Save a design before switching to keep it.
- **Widgets** lets you arrange the Clock, Focus timer, Daily tasks, Gaming HUD and System meter. Select a layer to change its size or pin it. **Show widgets** publishes the layout. Close Studio to leave the widgets running. Reopen it and click **Stop** at the lower left to close the runtime.
- **Apply wallpaper only** changes the static background and fit on every monitor after confirmation. **Apply desktop** also publishes widgets. Widgets use the primary display’s work area, so the taskbar can slightly shift their positions.
- **Settings** can import your current picture, open Windows personalization or start the last published widget layout at sign-in. Sign-in startup is off by default. It uses the current user’s Run value `ForgeUIWidgets05`. Disable it before moving the app.

## Gaming

![Gaming controls and real Windows sensor readings in Studio](docs/gaming.png)

Choose **Gaming** in the sidebar to configure the HUD over your current design. **Profiles → Gaming** loads the Orbital design. Use **Launch HUD** to replace the published widgets with the overlay alone. To combine the HUD with other widgets, enable the layers in **Widgets** and use **Show widgets**. Publish again to send later edits to the desktop.

| Style | Live readout |
| --- | --- |
| FPS | Foreground application frame rate |
| Compact | FPS, GPU utilization and GPU temperature |
| Panel | Compact metrics plus CPU and RAM use |

The HUD starts pinned and click-through at the upper right. Drag in Studio’s preview or choose a corner. Adjust size from 70% to 160%, background opacity from 10% to 100%, typeface, accent and ambient glow. With click-through off, you can also drag the HUD on the desktop. Windowed and borderless modes work best. Some fullscreen applications can cover the overlay.

Studio previews Windows hardware counters. Only the live HUD starts the bundled [Intel PresentMon 2.6.1 CLI](https://github.com/GameTechDev/PresentMon/releases/tag/v2.6.1). Forge verifies its SHA-256 hash before launch. Frame events flow through a local pipe. Forge saves no frame logs. FPS reflects submitted frames on the foreground process’s busiest swap chain over roughly one second. It can differ from displayed FPS, especially with frame generation. Allow a few seconds to warm up. A dash means no recent reading. N/A means capture could not run. Check the helper folder and [Windows tracing permissions](https://github.com/GameTechDev/PresentMon/blob/main/BUILDING.md) if necessary. Forge never requests elevation.

GPU load uses the busiest Windows GPU engine on the adapter driving the primary display. The temperature is the adapter reading in °C when the driver provides it. Hybrid graphics can put the game on another adapter. Hardware counters update about once per second. The FPS helper stops with the HUD. The [Intel licence](vendor/PresentMon/LICENSE.txt) and [third-party notices](vendor/PresentMon/THIRD_PARTY.txt) ship alongside it.

## Wallpaper rotation

![Aurora, Silk, Bloom and Orbital selected for playback](docs/slideshow.png)

1. In **Slideshow**, choose two or more pictures in playback order. Click a selected picture to remove it. Use Ctrl or Shift in the file picker to import a batch. Use the gallery arrows for more pictures.
2. Choose **10 seconds** or **15 seconds**, a fit and a dim level. Select **Start slideshow** and confirm. Changes to the draft queue take effect with **Apply queue changes**.
3. Close Studio if you like. **Stop slideshow** leaves the current picture in place. **Undo wallpaper** stops rotation and restores the previous static picture and fit. The next sign-in does not automatically restart playback.

Forge keeps one wallpaper backup. Keep the original files accessible for undo. If Windows uses a dynamic background, switch to Picture first. An external picture or display configuration change can stop playback.

## Study and work

Select a profile and publish its widgets. Click the study goal to edit it. Adjust the timer in five-minute steps from 5 to 180 minutes. Changing duration resets the session. Pause and resume as needed. The daily checklist holds six tasks. Tick a row to mark it done or use × to remove it. Finished tasks clear on the next local day. Unfinished tasks carry over.

Hover over interactive widgets to pin or close them. Right-click to reopen Studio. **Load live layout** pulls positions and pins into the draft. The System widget shows the time and checks RAM use every four seconds.

## Local data

Forge stores plain JSON, imported images and rendered wallpapers in `%LOCALAPPDATA%\ForgeUI\v0.5`. The first launch copies v0.4 drafts (or v0.3 when v0.4 is absent), saved themes, imported pictures and study state into this directory. An existing System widget keeps its position. Opening Studio leaves 0.4 running. When the old widgets are visible, publishing a new layout offers to switch over. The first live publication during a switch picks up recent study edits. The old build’s sign-in setting and wallpaper history remain separate. Keep both data folders while their pictures are in use.

## Build and verify

Use current stable Rust with the 2024 edition on Windows x64. MSVC builds need Visual Studio C++ Build Tools and the Windows SDK. For GNU builds, put MinGW-w64 binutils on PATH, including dlltool, as and windres. The tested toolchain was Rust 1.100.1 for x86_64-pc-windows-gnu.

```powershell
cargo fmt --check
cargo test --release --locked
.\tools\package.ps1
.\Application\ForgeUI-0.5.5.exe --skip
```

The packaging script builds the release, verifies the bundled helper and copies the application, helper, notices and quick-start guide to `Application`. Plain `cargo build --release --locked` produces `target\release\forge-ui.exe` by default. Copy `vendor\PresentMon` next to this binary when running a bare release build.

The optional checks below run FPS capture on a hidden hardware-accelerated Direct2D window and exercise the slideshow worker with a simulated background. The latter takes about 25 seconds.

```powershell
cargo test --release --locked -- --include-ignored --test-threads=1 --nocapture
cargo run --release --locked --example rotation_probe
```

Use `--preview-dir` with an existing empty directory to generate screenshots. Set `FORGE_INTRO_FRAMES=1` to include the 30 fps opening frames. `--runtime` loads the last published widgets. Studio starts the slideshow worker internally.

| Module | Responsibility |
| --- | --- |
| main, studio, dialog | Win32 message loop, editor and text entry |
| design, palette, clock, studio/designer | Per-layer styles, image sampling, clocks and the draft history |
| paint, intro, logo | Direct2D, DirectWrite, WIC and procedural 3D opening |
| model, desktop, system, rotation | Theme storage, image import, Windows integration, slideshow and undo |
| widget, runtime, session | Shared widget renderer, layered windows, timer and tasks |
| hud, telemetry, metrics, frames | Overlay drawing, sensor polling and frame measurement |

The scripts in `tools` regenerate artwork with NumPy and Pillow. Normal builds use the checked-in images. See the [original roadmap](docs/FORGE-Roadmap.pdf) for longer-term plans, including an exam planner and optional EDITH integration.

