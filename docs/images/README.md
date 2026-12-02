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
