# Spofy Trainer interface

Open the trainer with **F7** or **RB/R1 + D-pad down**. Use **Ctrl+F** or the search icon to find an action. Enter confirms text. Escape, B or Circle cancels. Backspace edits the field.

## Online shortcuts in main

In Both and Online builds, **F5** opens or closes Online. On a controller, hold **RB/R1**, then press **D-pad right**. Existing bindings take priority. If the shortcut is already taken, use the trainer menu. In the settings section of spofyConfig.ini, set **online_key** to F1 through F12, or use **0** to disable the keyboard shortcut.

## Appearance

- **Settings → Appearance → UI Style** changes the row spacing. Both layouts share the same controls. The menu scales from 75% to 140% and reserves space for the description and key guide.
- **Menu Fonts** changes the title, normal rows, selected row and section labels independently. The default theme uses bundled Inter. The Online HUD keeps its own Inter weights.
- **Show Item Preview PNGs** shows a side card for the selected item. If the image is unavailable, the card shows the category icon. A repeated caption is hidden below the menu.

## Notifications

The optional startup welcome lasts two seconds and yields to the menu, queued notifications and available updates. To opt in on an existing installation, enable Startup Welcome Toast again in HUD options.

The HUD and Online screen share a queue. New notices arrive at the bottom. The oldest starts to leave after at least 950 ms when another notice is waiting. The queue holds five visible notices and eleven waiting notices. On overflow, the oldest waiting notice is discarded. An exact duplicate already in the queue is ignored.

Blue marks information. Red marks errors. When logging is enabled, connection errors point to the diagnostic log. Check the latest **net.join_** and **game.join_** events in `Spofy/spofy_diagnostics.log`. The category can indicate a timeout, access denial, a full session, a missing session or a route failure. Keep the runner and game closed while replacing files.

## Offline review

Run in a Visual Studio Developer PowerShell from the repository root.

```powershell
cargo test -p spofy-trainer --lib -- render::trainer_tests --test-threads=1
cargo test -p spofy-trainer --lib -- render::trainer_tests::export_spofy_trainer --ignored --test-threads=1
```

The second command writes ten PNGs to `dist/spofy/` using the trainer renderer with sample data on a neutral background. It does not launch a runner. Check `wide.png` and `four-k.png` for the bottom guide, `input.png` for the visible end of a long search, and `notices.png` for a clean screen after closing the preview. In-game performance still depends on the runner, frame pacing and CPU load.
