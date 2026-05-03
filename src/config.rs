use crate::render::{Calibration, RenderStyle};
use std::{env, error::Error, str::FromStr, time::Duration};

const DEFAULT_PET: &str = "boba";
const DEFAULT_ANIMATION: &str = "idle";
const DEFAULT_WIDTH: usize = 24;

#[derive(Clone, Debug)]
pub struct Config {
    pub pet: String,
    pub animation: String,
    pub frame: Option<usize>,
    pub width: usize,
    pub height: Option<usize>,
    pub mode: RuntimeMode,
    pub color: bool,
    pub calibration: Calibration,
    pub anchor: Anchor,
    pub max_frames: Option<usize>,
    pub max_duration: Option<Duration>,
    pub session_command: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeMode {
    Overlay,
    Ambient,
    Session,
    Once,
    Inline,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Anchor {
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
    Center,
}

impl Config {
    pub fn parse() -> Result<Self, Box<dyn Error>> {
        let mut config = Self {
            pet: DEFAULT_PET.to_string(),
            animation: DEFAULT_ANIMATION.to_string(),
            frame: None,
            width: DEFAULT_WIDTH,
            height: None,
            mode: RuntimeMode::Overlay,
            color: true,
            calibration: Calibration::default(),
            anchor: Anchor::BottomRight,
            max_frames: None,
            max_duration: None,
            session_command: Vec::new(),
        };

        let mut args = env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--" => {
                    config.session_command.extend(args);
                    break;
                }
                "-h" | "--help" => {
                    print_help();
                    std::process::exit(0);
                }
                "--once" => config.mode = RuntimeMode::Once,
                "--inline" => config.mode = RuntimeMode::Inline,
                "--ambient" | "--inject" => config.mode = RuntimeMode::Ambient,
                "--session" => config.mode = RuntimeMode::Session,
                "--overlay" | "--interactive" => config.mode = RuntimeMode::Overlay,
                "--no-color" => config.color = false,
                "--animation" | "-a" => {
                    config.animation = next_arg(&mut args, &arg)?;
                }
                "--frame" | "-f" => {
                    config.frame = Some(next_arg(&mut args, &arg)?.parse()?);
                    if config.mode == RuntimeMode::Overlay {
                        config.mode = RuntimeMode::Once;
                    }
                }
                "--width" | "-w" => {
                    config.width = next_arg(&mut args, &arg)?.parse()?;
                }
                "--height" => {
                    config.height = Some(next_arg(&mut args, &arg)?.parse()?);
                }
                "--anchor" => {
                    config.anchor = next_arg(&mut args, &arg)?.parse()?;
                }
                "--max-frames" => {
                    config.max_frames = Some(next_arg(&mut args, &arg)?.parse()?);
                }
                "--duration-ms" => {
                    let millis: u64 = next_arg(&mut args, &arg)?.parse()?;
                    config.max_duration = Some(Duration::from_millis(millis));
                }
                "--style" => {
                    config.calibration.style = next_arg(&mut args, &arg)?.parse()?;
                }
                "--alpha-threshold" => {
                    config.calibration.alpha_threshold = next_arg(&mut args, &arg)?.parse()?;
                }
                "--brightness" => {
                    config.calibration.brightness = next_arg(&mut args, &arg)?.parse()?;
                }
                "--contrast" => {
                    config.calibration.contrast = next_arg(&mut args, &arg)?.parse()?;
                }
                "--saturation" => {
                    config.calibration.saturation = next_arg(&mut args, &arg)?.parse()?;
                }
                value if value.starts_with('-') => {
                    return Err(format!("unknown argument: {value}").into());
                }
                value => config.pet = value.to_string(),
            }
        }

        config.width = config.width.max(4);
        if let Some(height) = config.height {
            config.height = Some(height.max(2));
        }
        Ok(config)
    }
}

impl FromStr for Anchor {
    type Err = Box<dyn Error>;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "bottom-right" | "br" => Ok(Self::BottomRight),
            "bottom-left" | "bl" => Ok(Self::BottomLeft),
            "top-right" | "tr" => Ok(Self::TopRight),
            "top-left" | "tl" => Ok(Self::TopLeft),
            "center" | "c" => Ok(Self::Center),
            _ => Err(format!("unknown anchor: {value}").into()),
        }
    }
}

impl FromStr for RenderStyle {
    type Err = Box<dyn Error>;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "balanced" => Ok(Self::Balanced),
            "silhouette" => Ok(Self::Silhouette),
            "detail" => Ok(Self::Detail),
            _ => Err(format!("unknown render style: {value}").into()),
        }
    }
}

fn next_arg(
    args: &mut impl Iterator<Item = String>,
    flag: &str,
) -> Result<String, Box<dyn Error>> {
    args.next()
        .ok_or_else(|| format!("missing value for {flag}").into())
}

fn print_help() {
    println!(
        "\
dotamax-pets - Rust Codex pet runtime

Usage:
  dotamax-pets [pet] [options]

Runtime modes:
  --overlay              Full interactive alternate-screen pet runtime
  --ambient, --inject    Paint animated pet into current terminal without taking over
  --session              Run pet beside a foreground command
  --once                 Render one frame and exit
  --inline               Render one prompt-safe row and exit

Pet state:
  -a, --animation NAME   Animation state (default: idle)
  -f, --frame N          Absolute spritesheet frame index
  -w, --width N          Width in terminal cells (default: 24)
  --height N             Height in terminal cells
  --anchor NAME          bottom-right, bottom-left, top-right, top-left, center
  --max-frames N         Stop ambient mode after N frames
  --duration-ms N        Stop ambient mode after N milliseconds

Art calibration:
  --style NAME           balanced, silhouette, detail
  --alpha-threshold N    Alpha cutoff for visible pixels
  --brightness N         Brightness multiplier
  --contrast N           Contrast multiplier
  --saturation N         Saturation multiplier
  --no-color             Disable ANSI truecolor

Session mode:
  dotamax-pets --session boba -- codex
  dotamax-pets --session boba -- codex --model gpt-5.3-codex

Overlay controls:
  1-9 states, arrows/drag move, +/- scale, c toggles color, q exits
"
    );
}
