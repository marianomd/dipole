# README screenshots

These images are generated from the simulator's built-in synthetic sample configuration.

From the repository root:

```sh
cargo run -p ferrite-sim --bin dipole-readme-shots -- docs/images
```

The generator starts with a fresh simulated radio and a fixed clock. It never connects to a serial port
or loads a user's saved settings. Frequency-check rates shown in these images are simulator examples.

HF survey screenshots come from the synthetic, fixed-clock simulator journey:

```sh
FERRITE_HFSCOPE_SHOTS="$PWD/docs/images" cargo test -p ferrite-sim --test hfscope
```

HF radio and station-list screenshots use the current firmware renderer, the built-in synthetic receiver
and observer position, a fixed clock and the bundled public EiBi catalogue:

```sh
FERRITE_HF_STATION_SHOTS="$PWD/docs/images" cargo test -p ferrite-sim --test hf_stations
```

`hf-station-name.png` shows the HF radio view and its Recent shortcut; `hf-stations-playing.png` shows
the resident list after tuning, with a completed Now filter, RF history and transmitter distance.
