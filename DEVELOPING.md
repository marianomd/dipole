# Developing Ferrite

For people who want to build Ferrite, change it or read the code. Using it on a radio: [README.md](README.md).

Ferrite is Rust on [Embassy](https://embassy.dev), for the AT32F403A in the RT-950 Pro.

## Set up

- git, [rustup](https://rustup.rs) and Python 3.
- The compiler is a pinned nightly (`rust-toolchain.toml`). rustup installs it, its components and the radio's target on the first build.
- The ARM binutils, for the fast-flash check and the size tools (`arm-none-eabi-readelf`, `-nm`, `-objdump`, `-addr2line`):
  - Fedora: `sudo dnf install arm-none-eabi-binutils-cs`
  - Debian and Ubuntu: `sudo apt install binutils-arm-none-eabi`
  - Arch: `sudo pacman -S arm-none-eabi-binutils`
  - macOS: `brew install arm-none-eabi-binutils`
- Everything else is in this repo, the chip drivers and the digital modes included.

## Commands

- The everyday commands are [just](https://just.systems) recipes: `just --list` shows them.
- First time: `just setup` makes `.venv` from `tools/requirements.txt`, installs the toolchain and cargo-nextest, and says what is missing.
- `just doctor` checks the installed versions against the pins.
- `just test`, `just image tx` and `just uitest` print summaries; test and image keep the full log in `target/just/`.
- Your settings: copy `.env.example` to `.env` (git-ignored).
- Your radios by name: copy `radios.example.toml` to `~/.config/ferrite/radios.toml`, or `just radio-add NAME`. A name works wherever a tool takes a port.
- No port given: `FERRITE_PORT`, then the default radio, then the only cable plugged in.
- Another machine for the heavy runs: `FERRITE_REMOTE=user@host:path` in `.env`, then `just remote test`.
- Recipes that need the private `../docs` say they skipped without it.
- The decoders' test data: `TESTDATA` if set, else `../testdata-private` (maintainers) if present, else `../testdata` (the public FerriteFW/testdata; its `fetch/all.sh` adds the third-party sets). Tests whose file is missing say skipped.

## Run it on the PC

```sh
cargo test        # the logic, the screens and the decoders
cargo simw        # the radio in a window, with a clickable front panel (-- --fresh starts at setup)
cargo sim         # every screen to target/sim/*.png
cargo simweb      # the simulator as wasm for a web page (sim-web/README.md)
```

The terminal (manual chapter 37) runs in the simulator too:

- `cargo simw` opens a pseudo-terminal as the radio's cable and prints how to connect (`screen /dev/ttys006 115200`, then Enter).
- `cargo simw -- --term-tcp 7300`, then `stty raw -echo; nc 127.0.0.1 7300; stty sane`.
- `cargo run -p ferrite-sim -- --term-headless 60`: no window, for scripts.

## Build for the radio

```sh
just setup                 # or: python3 -m venv .venv && .venv/bin/pip install -r tools/requirements.txt
tools/mkbtf.sh tx          # target/ferrite-tx.ffw (and .btf): the user build
tools/mkbtf.sh tx-bench    # target/ferrite-txbench.ffw: plus bench commands, Dry TX on at power-on
tools/mkbtf.sh reader      # target/ferrite-reader.btf: the read-only backup reader Console loads
```

- `mkbtf.sh` builds, checks what must sit in fast flash (`tools/slowcheck.py`), packs the image for the stock bootloader and the `.ffw` update file.
- Install your build with Ferrite Console (Install › Advanced, or Firmware Update), or over the cable: `.venv/bin/python tools/flash.py PORT target/ferrite-tx.ffw --backup backup.bin --dev-unsigned` (it refuses without a whole-chip backup).
- Your own builds aren't signed: Console takes them with "Allow unsigned files" ticked, `flash.py` with `--dev-unsigned`.
- Your own builds say "Unofficial" on About (and Console says "Unofficial firmware"): only the release workflow sets `FERRITE_OFFICIAL=1` (SELF-5.1). Changed something? Send it back ([CONTRIBUTING.md](CONTRIBUTING.md)); a build you share needs its own name ([TRADEMARKS.md](TRADEMARKS.md)).
- Flash the `.ffw`, not the bare `.btf`: the `.btf` leaves out the text and other parts kept in SPI flash.

## Receiver trace build

`sh tools/mkbtf.sh tx rf-trace` enables optional persistent receiver diagnostics on the normal TX build,
without bench commands. It appends RF events to the existing layout-3 event log at 0x2C0000–0x2DFFFF
(992 records), through the normal queued/CRC-protected store. No new partition or configuration field is added.
Source byte 8 identifies RF diagnostics; earlier source identifiers retain their values. Older clients may
show that source as unknown, or as their last known source; the record name still starts with RF.

`UI` selector 5 keeps admitted-carrier/audio transitions apart from current samples and reports cumulative
producer counts and queue/store losses. The final receiver path also reads REG_47 and the amplifier input
pins; these are control readbacks, not a measurement of acoustic output. Audio holds and mismatches are
checkpointed at most once every five seconds. Quiet sampling does not append SPI records. Reset adds a boot
marker and retains committed log entries. Traces include frequencies: export them privately, never as fixtures.

RF events keep uptime milliseconds in `id`, raw RSSI in `x`, and noise/SQL in the high/low bytes of `y`.
`RF gate` records use the receiver's flags and cached decision thresholds. `RF audio`/`RF hold` records use
the final route word `g`, actual REG_47 words `af`, and read-back REG_78/4F thresholds when a receiver is heard.
Their flag byte holds the chip bit, AM and detector mode, not the earlier admission decision. Chip 255 means
there is no current receiver measurement. `d` records diagnostic-queue/store losses, saturated at 65535.
The route word's bits are documented beside `Radio::trace_audio`; bit 15 reports a control/readback mismatch.
The home strip and dedicated scope use `RF scope gate`, `RF scope`/`RF scope hold` records. The home strip follows
the selected detector and ordinary AM admission, using the active slot's SQL level. Dedicated manual Listen
monitors audio; automatic Listen compares live RSSI to the captured red-line level, independently of SQL.
The trace's gate flags show this final decision; its SQL/calibration fields still identify the receiver setup.
A dedicated scope listen has
no A/B/C slot (255). A centre look lasts at least the default 70 ms, including at fast scope
dwell, so it can finish qualification; swept neighbours never contribute to the centre's detector history.
An outstanding candidate may extend that look by at most 50 ms; a quiet look keeps its ordinary duration.
`base_poll_ms` reports the most recently scheduled ordinary receive poll; the scope points retain their own
dwell. Awake AM with Software SQL polls every 10 ms, including while inspecting a hit in the squelch editor.
The poll choice does not mark the receiver busy for Battery Save. Audio qualification also retains the
slot, demodulation, tone and threshold context of its measurement, and expires when that context retunes.

## Before a commit

`UI` selector 0 includes the last transition to Home as `home from=... reason=... at=... idle=... count=...`.
The timestamps are uptime milliseconds and time since the last input. It distinguishes BACK, held BACK,
menu expiry, Low Power Mode and other actions, without adding flash writes or configuration fields.
The `state` line also reports the receiver's cumulative `lease_drops`.

`UI` what=5 also reports volatile `rf fast` and `rf steps` counters. Fast probe reasons are counted only
when the engine can use a sample (from 30 ms), with mutually exclusive quiet/RSSI/carrier/pending/settling/
unknown/SQL0 reasons. Short/full count completed quiet checks; `ms` sums their listening age and `max_ms`
is the maximum since boot; `at_ms` timestamps the last completed check. `cache_wait` and `extend` count polling ticks awaiting an entry or signal
confirmation; `reacquire` counts full acquisition restarts. Compare deltas over the same observation window.
These counters never append SPI events or change the receiver policy.

```sh
cargo test
cargo test -p uradio-bus -p bk4829 -p si4732 -p st7789 -p w25q -p keypad -p nmea --all-features
cargo clippy --all-targets -- -D warnings
cargo fw-clippy -- -D warnings           # the radio's build (also --features tx, tx-bench, bench)
cargo fw-reader-clippy -- -D warnings    # the reader
python3 tools/uitest.py --sim auto       # the UI tests on the simulator
```

CI on Forgejo (`.forgejo/workflows/release.yml`) runs all of these on a release, then builds, signs and attaches the files.

## Layout

| Path | What |
| --- | --- |
| [`firmware/`](firmware) | The image: start-up and the safe state, the HAL, the board's pins, the tasks |
| [`crates/ferrite-core`](crates/ferrite-core) | Plain logic, tested on the PC: messages, frequencies, the transmit checks, the flash map, the link protocol |
| [`crates/ferrite-ui`](crates/ferrite-ui) | The drawing layer and the widgets screens are made of |
| [`crates/ferrite-app`](crates/ferrite-app) | The screens and the UI state machine, run by the firmware and the simulators; the terminal (`src/term/`) |
| [`crates/ferrite-radio`](crates/ferrite-radio) | The chips' recipes: tuning, modes, squelch, transmit sequences |
| [`crates/ferrite-store`](crates/ferrite-store) | The SPI-flash store, safe against a power cut at any byte |
| [`drivers/`](drivers) | Chip drivers: BK4829, SI4732, ST7789, W25Q, keypad, NMEA |
| [`digimodes/`](digimodes) | AFSK and FX.25, APRS, POCSAG, DSC and their DSP |
| [`reader/`](reader) | The read-only backup reader |
| [`sim/`](sim), [`sim-web/`](sim-web) | The radio on the PC, with the firmware's own code |
| [`tools/`](tools) | Packing and flashing, the size and fast-flash checks, the UI and bench test runners |
| [`assets/`](assets), [`fonts/`](fonts) | The logo and the fonts (OFL, licences beside them) |

## Tasks

Each piece of hardware has one owning task. Others send it commands; owners announce events on one bus (`firmware/src/chan.rs`, types in `ferrite_core::msg`).

| Task | Runs on | Owns |
| --- | --- | --- |
| Input sampler | interrupt, highest | The knob and the keys' sampling |
| DSP | interrupt | The decoders, audio in (ADC1) and out (DAC1) |
| Radio | interrupt | Both BK4829s, the SI4732, the RF path pins, the PA drive |
| UI | thread | The display and what the keys mean; runs the APRS and decoder sides too |
| Storage | thread | SPI flash (writes only inside Ferrite's own ranges) |
| Link | thread | The cable and Bluetooth: the link protocol, the terminal, KISS |
| GPS | thread | The GPS module, position and time |

## Rules worth knowing

- **Fast and slow flash.** Code that runs per sample or per pixel, or from interrupt context, must sit in the zero-wait part of flash (`firmware/memory.x`). `tools/slowcheck.py` fails the build if it doesn't.
- **Generics are copied into every caller.** A generic with a real body is a thin shim over one non-generic function.
- **Never write** calibration (SPI 0x00F000-0x00FFFF), the update area (0x300000 and up) or the MCU's option bytes.
- **The spec is the manual** ([FerriteFW/docs](https://github.com/FerriteFW/docs)). A behaviour change is a numbered rule there, with a test naming it.

## Licence

[PolyForm Noncommercial 1.0.0](LICENSE.md). Contributions: see the CLA once the repo is public.

## Dipole user guide

`python tools/build_user_guide.py` assembles the complete offline guide; `--check` verifies it is current.
Install its Markdown/beautifulsoup4 dependencies from tools/requirements.txt. See docs/manual/README.md for
the pinned upstream reference, separately maintained Dipole topics and fingerprint review process.

HF catalogue format 2 keeps the same 96 KiB SPI region and header/table offsets. Each programme has its
original 64-bit packed fields; validity-date IDs follow as a bit-packed column with
`ceil(log2(date_table_count))` bits per programme. Format 1's ten-byte rows remain readable and validateable.
A `|USB`, `|LSB` or `|CW` rule suffix supplies modulation without replacing weekday/date constraints.
Both Python and Console import all EiBi categories, enforce the same table/slot limits, and share the
reception hints in `assets/hf-station-services.json`. This changes no settings, channels or calibration layout.
