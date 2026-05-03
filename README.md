# dotamax-pets

Rust Codex pet runtime for real terminal sessions.

This started as a fork of `almonk/tui-pets`, which rendered Codex Pets with the
Kitty graphics protocol. This conversion renders the same spritesheet assets as
ANSI-colored Unicode braille through the local `dotmax` crate. Dotmax is the
conversion layer; the target here is the pet runtime: loading pet metadata,
choosing animation state, calibrating terminal art, and injecting into real
Codex terminal sessions.

## Install as `codex`

Install the native shim on a system:

```bash
bash dotamax_pets/scripts/install-codex-shim.sh
```

After install, typing `codex` runs:

```bash
dotamax-pets --session boba -- /path/to/real/codex
```

Runtime overrides:

```bash
DOTAMAX_PETS_DISABLE=1 codex
DOTAMAX_PETS_WIDTH=14 DOTAMAX_PETS_STYLE=detail codex
DOTAMAX_PETS_PET=/path/to/pet-folder codex
```

Uninstall:

```bash
bash dotamax_pets/scripts/uninstall-codex-shim.sh
```

## Runtime modes

Overlay mode takes over the terminal and is useful while tuning behavior:

```bash
cargo run --manifest-path dotamax_pets/Cargo.toml -- boba
```

Ambient mode paints the pet into the current terminal without alternate screen
takeover. This is the first session-injection mode:

```bash
cargo run --manifest-path dotamax_pets/Cargo.toml -- --ambient --anchor bottom-right --width 18 boba
```

Session mode launches a foreground command while the pet runs beside it. If no
command is supplied after `--`, it defaults to `codex`:

```bash
cargo run --manifest-path dotamax_pets/Cargo.toml -- --session --anchor bottom-right --width 18 boba -- codex
cargo run --manifest-path dotamax_pets/Cargo.toml -- --session boba -- codex --model gpt-5.3-codex
```

Bounded ambient run for testing:

```bash
cargo run --manifest-path dotamax_pets/Cargo.toml -- --ambient --max-frames 20 --width 18 boba
```

One-shot render for Codex output:

```bash
cargo run --manifest-path dotamax_pets/Cargo.toml -- --once boba
```

Render a specific animation or frame:

```bash
cargo run --manifest-path dotamax_pets/Cargo.toml -- --once --animation sip --width 18 boba
cargo run --manifest-path dotamax_pets/Cargo.toml -- --frame 48 --width 18 boba
```

Render a single prompt-safe row:

```bash
cargo run --manifest-path dotamax_pets/Cargo.toml -- --inline --animation idle --width 18 boba
```

## Art calibration

The original Codex sprites are not terminal-native art. Use calibration flags
while we evolve toward a dedicated Dotmax pet format:

```bash
cargo run --manifest-path dotamax_pets/Cargo.toml -- --once --width 18 --style balanced boba
cargo run --manifest-path dotamax_pets/Cargo.toml -- --once --width 18 --style detail --contrast 1.3 boba
cargo run --manifest-path dotamax_pets/Cargo.toml -- --once --width 18 --style silhouette boba
```

Available styles:

- `balanced`: default, dithered fill plus edges
- `detail`: more internal texture and contrast edges
- `silhouette`: raw alpha mask

## Controls

- `1` through `9` switches animation states.
- `space` plays the sip emote.
- Arrow keys move the pet.
- Mouse drag moves the pet.
- `+` and `-` resize the pet.
- `c` toggles color.
- `q` exits.

## Pet folders

The renderer accepts:

- a bundled pet id such as `boba`
- a path to a pet folder
- a path to a `pet.json` file

```bash
cargo run --manifest-path dotamax_pets/Cargo.toml -- ~/.codex/pets/chefito/
cargo run --manifest-path dotamax_pets/Cargo.toml -- ~/.codex/pets/chefito/pet.json
```
