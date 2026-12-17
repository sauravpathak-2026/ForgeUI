# ForgeUI

**0.5.7 · Windows x64 · Native Rust desktop studio**

ForgeUI opens on **Personalize**. Choose a wallpaper, try a clock style and see how they look together. The left sidebar keeps your wallpaper, widgets, designers and saved themes within reach while you edit the same draft.

![Personalize with the desktop preview, wallpaper library and Appearance controls](docs/studio.png)

## Start here

Extract the entire Windows archive and run `ForgeUI-0.5.7.exe`. In a source build, open `Application\ForgeUI-0.5.7.exe`. Keep `PresentMon` and `Fonts` beside it. The executable is unsigned and runs without installing Rust, Python or the included fonts.

The new F settles into the sidebar during a 1.6-second opening. Click or press **Esc** to skip. **Settings** lets you replay or disable the animation. Automatic playback follows the Windows animation preference.

1. In **Personalize**, try one of eight wallpapers or choose **Add images**. Use **Windows picture** under **Quick actions** to import your current background.
2. Open **Widgets**. Switch on the layers you want, then drag them into place in the preview. Select **Widget gallery** to browse visual samples and **Arrange** to return to the layout.
3. Use **Widget designer** to style an individual widget. Open **Theme designer** to try a shared style and save the whole desktop with **Save a copy**.
4. Open **My themes** to revisit a saved design. Choose **Apply desktop** in **Personalize** or **Theme designer** when you are ready to change the desktop.

### Upgrading from 0.5.0

Close the previous Studio window before starting 0.5.7. Both versions use `%LOCALAPPDATA%\ForgeUI\v0.5` for drafts, saved themes, imported pictures, widget layouts and study data. Your existing font choices keep their original references. You can back up this folder before switching versions. If older widgets are running, ForgeUI can ask to restart them when you publish a layout.

If you started widgets at sign-in with the old executable, disable that setting in the old version before moving it. Publish a layout in 0.5.7 and enable **Settings → Start widgets at sign-in** to use the new executable.

## Personalize

### Wallpaper library

- **Add images** copies JPEG, PNG, WebP or BMP files into your library. Select multiple files with Ctrl or Shift, or drop them into Studio. ForgeUI keeps the original image data, creates thumbnails and checks for duplicates. Press **Esc** during an import to cancel the batch.
- **Add folder** reads the pictures directly inside a folder. Choose **Yes** to link them in place or **No** to copy them for offline use. Adding the folder again picks up new or changed files. Keep linked originals available when applying a design.
- **Picture fit** offers Fill, Fit and Stretch. If Fill crops the image, drag the picture in the preview to reposition it. **Centre picture** resets the crop. The crop uses the primary display’s proportions.
- **Dim wallpaper** accepts 0–80%. Use the slider, the step buttons or click the percentage to enter a value. Your original stays intact.

### Appearance and preview

**Wallpaper palette** samples six colours. With **Auto** on, the accent follows the selected picture. Choose a swatch or enter a six-digit hex value in **Theme accent** to lock it. Click **Locked** to return to Auto. Below the accent, click the font name for [typeface pairs](#typeface-pairs). **Ambient glow** and **24-hour clock** control widget appearance.

Hold **Compare** or **Space** in Personalize to see the starting design or the last wallpaper applied during this session. Release to return to the draft. **F11** enlarges the preview and **Esc** returns. Click a widget in the preview to reveal its edit button in **Appearance**.

### Save or apply

**Save theme** stores a named copy in **My themes**. **Ctrl+Z** and **Ctrl+Y** undo and redo up to 40 draft changes in the current session, including drags.

**Apply desktop** opens a review with three choices. Confirm any change to the Windows background.

| Choice | Result |
| --- | --- |
| Wallpaper and widgets | Change the static picture and fit on all displays and publish the widget layout. |
| Wallpaper only | Change the picture and fit while keeping the running widgets. **Apply wallpaper only** in Appearance is a shortcut. |
| Widgets only | Publish the enabled layers on the primary display. Windows keeps its current wallpaper. |

Widgets use the primary display’s work area, so the taskbar may shift their positions slightly. If Windows uses a dynamic background, switch to **Picture** before applying static wallpaper. **Undo wallpaper** in the sidebar restores the previous static background and fit. Keep the original pictures available for that restore.

## Widgets

![Widget gallery with a preview of each available widget](docs/gallery.png)

Select **Widgets** in the sidebar to arrange Clock, Focus timer, Daily tasks, System and Gaming HUD. Select a layer in **Widget layers** to change **Size** or **Pin on top**. **Design this widget** opens its editor.

**Widgets → Widget gallery** shows all five samples. Choose **In layout** to filter to enabled widgets, or **All** to see every card. Use a card’s switch to enable a widget and click its preview to edit the style. **Arrange** returns to the desktop layout.

![The desktop widgets with example study tasks](docs/widgets.png)

**Show widgets** publishes your layout. Use it again to publish later edits. Publishing with all layers disabled stops live widgets. Closing Studio leaves published widgets running.

- Click the F in the Windows system tray to reopen Studio without the intro. Right-click it and select **Stop widgets**, or click **Stop** in the lower-left **Live widgets** panel.
- Hover over an interactive desktop widget to pin or close it. Right-click to open Studio. **Widgets → Load live layout** brings live positions, pins, styles and HUD settings back into the draft.

## Widget designer

![Widget designer comparing three clock styles](docs/designer.png)

Select **Widget designer** in the sidebar and choose a widget. The large sample shows the selected style, even for a disabled widget. Use **Enable widget** to include it in the layout. Try another picture with the arrows beside the wallpaper name.

| Style | Clock | Other widgets |
| --- | --- | --- |
| Editorial | Large numerals beside a landscape that changes with local time | Open spacing and progress rules |
| Glass | Tinted panel and a Monday-first month calendar | Ring gauges, translucent surfaces and highlighted edges |
| Instrument | Analogue dial, digital time and a 24-hour progress scale | Segmented meters and compact labels |

The Editorial clock shows daylight from 06:00 to 18:00 local time and a moon at night. Glass uses layered transparency and drawn highlights. Windows underneath remain sharp.

![Clock styles on bright and dark wallpapers](docs/clock-studies.png)

### Typeface pairs

![The six typeface pairs with sample times and dates](docs/typefaces.png)

Click the font name in **Personalize → Appearance** to select a pair for all widgets. This clears individual font choices. To change just one widget, click its font name in **Widget designer**. The Clock picker also has a separate **Date typeface** control. Use **Installed fonts** for other Windows families, then adjust weight and letter spacing. Windows may substitute the nearest available weight.

| Collection | Display | Supporting text |
| --- | --- | --- |
| Gallery | Bodoni Moda | Manrope |
| Modern | Space Grotesk | DM Sans |
| Soft | Outfit | Nunito Sans |
| Technical | Space Mono | IBM Plex Sans |
| Print | Fraunces | Source Sans 3 |
| Minimal | Jost | Inter |

ForgeUI embeds twelve families and loads them privately with DirectWrite. The [source fonts and SIL Open Font License notices](assets/fonts) are included in the repository. The Windows package includes the notices in `Fonts`. Themes reference other installed families by name.

### Colours and styles

**Accent**, **Text** and **Surface** accept a swatch, a six-digit hex value or a colour from the **+** picker. **Reset colour** restores automatic selection. Opacity affects the background. Individual widget colours take priority over the theme.

**Style all** copies the current look, typography, colours, corner radius and glow to the other layers. Each keeps its opacity, position, pin and enabled state. **Reset layer** returns the selected widget to its defaults.

Automatic text contrast estimates brightness at the widget’s expected position using the draft picture, fit, crop, dimming and surface opacity. The HUD uses its panel colour. During a slideshow, widgets keep their published colours. Try a translucent panel or a manual text colour on busy pictures.

## Theme designer and My themes

![Theme designer showing the desktop layout, shared styles and widget layers](docs/theme-designer.png)

Open **Theme designer** to continue the draft, or choose **New theme** to reset to the default wallpaper with all widgets off. Use **Guides** to align enabled layers while you drag them. **Style all layers** applies a preset across the design. Use **Design this widget** for individual adjustments or **Change wallpaper** to return to Personalize.

**Save a copy** keeps the design under a name in **My themes**. Opening a saved theme or choosing a **Profiles** preset replaces the current draft. Save first if you want to keep both. The four profiles are Minimal, Study, Work and Gaming.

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

## Slideshow

![Wallpaper rotation queue and playback controls](docs/slideshow.png)

1. Open **Slideshow** in the sidebar. Choose two or more pictures in playback order. Click a selected picture to remove it. **Import images** adds pictures to the queue.
2. Choose **10 seconds** or **15 seconds**, a picture fit and a dim level. Select **Start slideshow** and confirm. Use **Apply queue changes** to update a running playlist.
3. Playback continues after Studio closes. **Stop slideshow** keeps the current picture. **Undo wallpaper** stops rotation and restores the previous static picture and fit. Sign-in startup applies to widgets only.

ForgeUI keeps one wallpaper backup. Changes to the Windows background or display configuration can stop playback. If the desktop no longer matches what 0.5.7 applied, ForgeUI stops the restore. For a backup from an older version, check the confirmation carefully because that version may have recorded only the previous picture.

## Study and work

Select **Profiles → Study**, then **Widgets → Show widgets**. On the desktop, click the goal to edit it. Adjust the timer in five-minute steps from 5 to 180 minutes. Changing duration resets the session. Pause and resume as needed.

The daily checklist holds six tasks. Tick a row to mark it done or use **×** to remove it. Completed tasks clear on the next local day and unfinished tasks carry over. The System widget shows the time and physical memory use.

## Settings and local data

**Settings** includes the opening animation, sign-in preferences, Windows personalization, current wallpaper import and wallpaper backup. **Start widgets at sign-in** is off by default. After you publish a layout, enabling the setting launches the last published widgets through the current user’s Run value `ForgeUIWidgets05`.

ForgeUI stores JSON settings, imported images and rendered wallpapers in `%LOCALAPPDATA%\ForgeUI\v0.5`. Linked originals remain at their source paths. Include those files in any backup. If this is your first 0.5-series launch, Studio can copy drafts, themes, pictures and study data from v0.4 or v0.3. Publishing can offer to switch over from running 0.4 widgets. The previous version’s files and sign-in setting remain in place.

## Build and verify

[Read the 0.5.7 Windows upgrade checks and idle measurements](docs/0.5.7-checks.md).

Use current stable Rust with the 2024 edition on Windows x64. MSVC builds need Visual Studio C++ Build Tools and the Windows SDK. For GNU builds, put MinGW-w64 binutils on PATH, including dlltool, as and windres.

```powershell
cargo fmt --check
cargo test --release --locked
.\tools\package.ps1
.\Application\ForgeUI-0.5.7.exe --skip
```

The packaging script builds the release, verifies the bundled helper and copies the application, helper, font licences, third-party notices and [quick-start guide](docs/Quick-start.txt) to `Application`. Plain `cargo build --release --locked` produces `target\release\forge-ui.exe` by default. Copy `vendor\PresentMon` next to this binary when running a bare release build.

The optional checks below run FPS capture on a hidden hardware-accelerated Direct2D window and exercise the slideshow worker with a simulated background. The latter takes about 25 seconds.

```powershell
cargo test --release --locked -- --include-ignored --test-threads=1 --nocapture
cargo run --release --locked --example rotation_probe
```

Use `--preview-dir` with an existing empty directory to generate screenshots. Set `FORGE_INTRO_FRAMES=1` to include the 30 fps opening frames. `--runtime` loads the last published widgets. Studio starts the slideshow worker internally.

| Module | Responsibility |
| --- | --- |
| main, studio, studio/workspace, dialog | Win32 message loop, editor and text entry |
| design, palette, clock, studio/designer | Per-layer styles, image sampling, clocks and the draft history |
| paint, fonts, intro, logo | Direct2D, private DirectWrite fonts, WIC and the opening animation |
| model, library, desktop, system, rotation | Theme storage, image import, Windows integration, slideshow and undo |
| widget, runtime, tray, session | Shared widget renderer, layered windows, system tray, timer and tasks |
| hud, telemetry, metrics, frames | Overlay drawing, sensor polling and frame measurement |

The scripts in `tools` regenerate artwork with NumPy and Pillow. Normal builds use the checked-in images. See the [original roadmap](docs/FORGE-Roadmap.pdf) for longer-term plans, including an exam planner and optional EDITH integration.

