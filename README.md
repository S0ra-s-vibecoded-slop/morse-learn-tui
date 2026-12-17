# morse-learn-tui

A small terminal app for learning Morse code.

## Demo


https://github.com/user-attachments/assets/e483505b-055e-43f9-9a41-f2a285fd8133



## Run

```sh
cargo run --release
```

Saves MP3 recordings to the current directory.

## Options

- `--hold-dot-ms <ms>`: hold threshold for dot vs dash (default `220`)
- `--letter-gap-ms <ms>`: pause before a letter auto-commits (default `800`)

## Controls

- Hold `Space` to key a tone (short tap: dot, longer hold: dash)
- `Backspace`: delete current letter or last decoded character
- `r`: start/stop recording (prompts for an MP3 filename)
- `b`: toggle blind mode (hides the letter tree and numbers)
- `q` or `Esc`: quit

## License

MIT
