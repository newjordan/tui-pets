use serde::Deserialize;
use std::{
    collections::HashMap,
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
};

pub const DEFAULT_ANIMATION: &str = "idle";

#[derive(Clone, Debug)]
pub struct Pet {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub spritesheet_path: PathBuf,
    pub frame: FrameSpec,
    pub animations: HashMap<String, Animation>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct FrameSpec {
    pub width: u32,
    pub height: u32,
    pub columns: u32,
    pub rows: u32,
}

#[derive(Clone, Debug)]
pub struct Animation {
    pub frames: Vec<usize>,
    pub fps: f64,
    pub looped: bool,
    pub fallback: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PetFile {
    id: Option<String>,
    display_name: Option<String>,
    description: Option<String>,
    spritesheet_path: Option<String>,
    frame: Option<FrameSpec>,
    animations: Option<HashMap<String, AnimationSpec>>,
}

#[derive(Clone, Debug, Deserialize)]
struct AnimationSpec {
    frames: Vec<usize>,
    fps: Option<f64>,
    #[serde(rename = "loop")]
    looped: Option<bool>,
    fallback: Option<String>,
}

impl Pet {
    pub fn load(value: &str) -> Result<Self, Box<dyn Error>> {
        let pet_dir = resolve_pet_dir(value)?;
        let config_path = pet_dir.join("pet.json");
        let raw = fs::read_to_string(&config_path)?;
        let file: PetFile = serde_json::from_str(&raw)?;
        let frame = file.frame.unwrap_or(FrameSpec {
            width: 192,
            height: 208,
            columns: 8,
            rows: 9,
        });
        let spritesheet = file
            .spritesheet_path
            .unwrap_or_else(|| "spritesheet.webp".to_string());
        let spritesheet_path = if Path::new(&spritesheet).is_absolute() {
            PathBuf::from(spritesheet)
        } else {
            pet_dir.join(spritesheet)
        };
        let id = file.id.unwrap_or_else(|| {
            pet_dir
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("pet")
                .to_string()
        });

        Ok(Self {
            display_name: file.display_name.unwrap_or_else(|| id.clone()),
            description: file.description.unwrap_or_default(),
            animations: load_animations(file.animations),
            id,
            spritesheet_path,
            frame,
        })
    }

    pub fn frame_count(&self) -> usize {
        (self.frame.columns * self.frame.rows) as usize
    }

    pub fn animation(&self, name: &str) -> Animation {
        self.animations
            .get(name)
            .cloned()
            .or_else(|| self.animations.get(DEFAULT_ANIMATION).cloned())
            .unwrap_or_else(default_idle_animation)
    }
}

pub fn default_idle_animation() -> Animation {
    Animation {
        frames: vec![0],
        fps: 5.0,
        looped: true,
        fallback: DEFAULT_ANIMATION.to_string(),
    }
}

fn load_animations(specs: Option<HashMap<String, AnimationSpec>>) -> HashMap<String, Animation> {
    let mut animations = default_animations();
    if let Some(specs) = specs {
        for (name, spec) in specs {
            if spec.frames.is_empty() {
                continue;
            }
            animations.insert(
                name.clone(),
                Animation {
                    frames: spec.frames,
                    fps: spec.fps.unwrap_or(8.0).max(1.0),
                    looped: spec.looped.unwrap_or(true),
                    fallback: spec
                        .fallback
                        .unwrap_or_else(|| DEFAULT_ANIMATION.to_string()),
                },
            );
        }
    }
    animations
}

fn default_animations() -> HashMap<String, Animation> {
    [
        ("idle", vec![0, 1, 2, 3, 4, 5], 5.0, true),
        ("move_left", vec![8, 9, 10, 11, 12, 13, 14, 15], 10.0, true),
        (
            "move_right",
            vec![16, 17, 18, 19, 20, 21, 22, 23],
            10.0,
            true,
        ),
        ("wave", vec![24, 25, 26, 27], 7.0, false),
        ("sit", vec![32, 33, 34, 35, 36], 6.0, true),
        ("sad", vec![40, 41, 42, 43, 44, 45, 46], 6.0, true),
        ("sleep", vec![43, 44, 47], 3.0, true),
        ("sip", vec![48, 49, 50, 51, 52, 53], 8.0, false),
        ("bounce", vec![56, 57, 58, 59, 60, 61], 9.0, false),
        ("grumpy", vec![64, 65, 66, 67, 68, 69], 6.0, false),
    ]
    .into_iter()
    .map(|(name, frames, fps, looped)| {
        (
            name.to_string(),
            Animation {
                frames,
                fps,
                looped,
                fallback: DEFAULT_ANIMATION.to_string(),
            },
        )
    })
    .collect()
}

fn resolve_pet_dir(value: &str) -> Result<PathBuf, Box<dyn Error>> {
    let raw = expand_home(value)?;
    let path = PathBuf::from(&raw);
    if is_path_like(value) {
        let path = if path.is_file() {
            path.parent()
                .ok_or_else(|| format!("could not resolve parent for {value}"))?
                .to_path_buf()
        } else {
            path
        };
        return Ok(path.canonicalize()?);
    }

    for base in candidate_roots()? {
        let candidate = base.join("pets").join(value);
        if candidate.join("pet.json").is_file() {
            return Ok(candidate);
        }
    }

    Err(format!("could not find pet {value}; pass a pet folder or pet.json path").into())
}

fn candidate_roots() -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut roots = Vec::new();
    roots.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let mut dir = env::current_dir()?;
    loop {
        roots.push(dir.clone());
        if !dir.pop() {
            break;
        }
    }
    if let Some(home) = env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".codex"));
    }
    Ok(roots)
}

fn is_path_like(value: &str) -> bool {
    value == "."
        || value == ".."
        || value.starts_with("~/")
        || value.starts_with("./")
        || value.starts_with("../")
        || value.contains(std::path::MAIN_SEPARATOR)
        || Path::new(value).is_absolute()
}

fn expand_home(value: &str) -> Result<String, Box<dyn Error>> {
    if value == "~" {
        return Ok(env::var("HOME")?);
    }
    if let Some(rest) = value.strip_prefix("~/") {
        return Ok(PathBuf::from(env::var("HOME")?)
            .join(rest)
            .to_string_lossy()
            .to_string());
    }
    Ok(value.to_string())
}

