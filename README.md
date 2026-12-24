# Ghost Notes

I made this because I keep forgetting what I'm supposed to be doing most of the time.

You stick a note on an app or a game. Open it and your note pops up. Close it and the note goes away.

You can make checklists, change the colors, make notes see-through, or click right through them so they don't get in the way of a game. The app doesn't have to be open to leave a note on it.

Windows only. It works offline and your notes stay on your PC.

## Keys

| Keys | What it does |
| --- | --- |
| Ctrl+Alt+N | Puts a note on whatever app you're in |
| Ctrl+Alt+Q | Makes a note for any app |
| Ctrl+Alt+H | Hides or shows all your notes |
| Ctrl+Alt+G | Lets you click through your notes |

You can change these in Settings.

## Where stuff is

| Folder | What's in it |
| --- | --- |
| `app/src` | Everything you see: the windows, notes and settings |
| `app/src-tauri` | The part that watches your apps and saves your notes |
| `installer` | The setup program |

## Building it

It's made with Rust, Tauri and React. You need Node and Rust installed, then run `build.ps1`. The setup file ends up in the `build` folder.

## License

It's free. Use it, share it with your friends, whatever. Just don't sell it or say you made it. If you want to use my code in something, ask me first.

Made by @TheSaintCrowe
