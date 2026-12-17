# morse-learn-tui

A small terminal app for learning Morse code.

## Screenshots

![screenshot 1](screenshots/screenshot1.png)

![screenshot 2](screenshots/screenshot2.png)

## Run

```sh
cargo run --release
```

Saves MP3 recordings to the current directory.

## Controls

- Hold `Space` to key a tone (short tap: dot, longer hold: dash)
- `Backspace`: delete current letter or last decoded character
- `r`: start/stop recording (prompts for an MP3 filename)
- `q` or `Esc`: quit

## License

MIT
