use crate::{
    config::{Anchor, Config, RuntimeMode},
    pet::{Pet, DEFAULT_ANIMATION},
    render::{clear_frame_at, render_pet_frame, resolved_height, write_frame, write_frame_at},
};
use crossterm::{
    cursor::{Hide, MoveTo, RestorePosition, SavePosition, Show},
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, MouseEventKind,
    },
    execute, queue,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use image::RgbaImage;
use std::{
    error::Error,
    io::{self, Write},
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

pub fn run(config: Config) -> Result<(), Box<dyn Error>> {
    let pet = Pet::load(&config.pet)?;
    let sheet = image::open(&pet.spritesheet_path)?.to_rgba8();
    let mut runtime = PetRuntime::new(pet, sheet, config);

    match runtime.config.mode {
        RuntimeMode::Overlay => runtime.run_overlay(),
        RuntimeMode::Ambient => runtime.run_ambient(),
        RuntimeMode::Session => runtime.run_session(),
        RuntimeMode::Once => runtime.render_once(false),
        RuntimeMode::Inline => runtime.render_once(true),
    }
}

struct PetRuntime {
    pet: Pet,
    sheet: RgbaImage,
    config: Config,
    state: RuntimeState,
}

struct RuntimeState {
    animation: String,
    animation_started: Instant,
    col: u16,
    row: u16,
    running: bool,
    message: String,
}

impl PetRuntime {
    fn new(pet: Pet, sheet: RgbaImage, config: Config) -> Self {
        Self {
            state: RuntimeState {
                animation: config.animation.clone(),
                animation_started: Instant::now(),
                col: 0,
                row: 3,
                running: true,
                message: String::new(),
            },
            pet,
            sheet,
            config,
        }
    }

    fn run_overlay(&mut self) -> Result<(), Box<dyn Error>> {
        let mut stdout = io::stdout();
        terminal::enable_raw_mode()?;
        execute!(stdout, EnterAlternateScreen, EnableMouseCapture, Hide)?;
        self.center_overlay();

        let result = self.loop_overlay();

        execute!(stdout, Show, DisableMouseCapture, LeaveAlternateScreen)?;
        terminal::disable_raw_mode()?;
        result
    }

    fn run_session(&mut self) -> Result<(), Box<dyn Error>> {
        let command = if self.config.session_command.is_empty() {
            vec!["codex".to_string()]
        } else {
            self.config.session_command.clone()
        };

        let stop = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop);
        let pet = self.pet.clone();
        let sheet = self.sheet.clone();
        let config = self.config.clone();

        let handle = thread::spawn(move || {
            let mut ambient = PetRuntime::new(pet, sheet, config);
            ambient
                .run_ambient_until(&stop_for_thread)
                .map_err(|error| error.to_string())
        });

        let status_result = Command::new(&command[0]).args(&command[1..]).status();

        stop.store(true, Ordering::Relaxed);
        let ambient_result = handle
            .join()
            .map_err(|_| "ambient pet runtime panicked".to_string())?;

        if let Err(message) = ambient_result {
            eprintln!("dotamax-pets ambient runtime: {message}");
        }

        let status = status_result?;
        std::process::exit(status.code().unwrap_or(1));
    }

    fn run_ambient(&mut self) -> Result<(), Box<dyn Error>> {
        let stop = AtomicBool::new(false);
        self.run_ambient_until(&stop)
    }

    fn run_ambient_until(&mut self, stop: &AtomicBool) -> Result<(), Box<dyn Error>> {
        let started = Instant::now();
        let mut rendered = 0usize;
        let mut previous: Option<(u16, u16, usize, usize)> = None;
        let mut stdout = io::stdout();

        loop {
            if stop.load(Ordering::Relaxed) {
                break;
            }

            if let Some(max_frames) = self.config.max_frames {
                if rendered >= max_frames {
                    break;
                }
            }
            if let Some(max_duration) = self.config.max_duration {
                if started.elapsed() >= max_duration {
                    break;
                }
            }

            let now = Instant::now();
            let frame_index = self.animation_frame_index(now);
            let frame = self.render_frame(frame_index)?;
            let (col, row) = anchored_position(
                self.config.anchor,
                frame.width() as u16,
                frame.height() as u16,
            );

            queue!(stdout, SavePosition, Hide)?;
            if let Some((old_col, old_row, old_width, old_height)) = previous {
                clear_frame_at(&mut stdout, old_width, old_height, old_col, old_row)?;
            }
            write_frame_at(&mut stdout, &frame, col, row, self.config.color)?;
            queue!(stdout, RestorePosition, Show)?;
            stdout.flush()?;

            previous = Some((col, row, frame.width(), frame.height()));
            rendered += 1;
            thread::sleep(self.current_frame_delay());
        }

        queue!(stdout, SavePosition)?;
        if let Some((old_col, old_row, old_width, old_height)) = previous {
            clear_frame_at(&mut stdout, old_width, old_height, old_col, old_row)?;
        }
        queue!(stdout, RestorePosition, Show)?;
        stdout.flush()?;
        Ok(())
    }

    fn render_once(&mut self, inline: bool) -> Result<(), Box<dyn Error>> {
        let frame_index = self.config.frame.unwrap_or_else(|| {
            self.pet
                .animations
                .get(&self.config.animation)
                .and_then(|animation| animation.frames.first().copied())
                .unwrap_or(0)
        });
        let frame = self.render_frame(frame_index)?;
        write_frame(&mut io::stdout(), &frame, inline, self.config.color)?;
        Ok(())
    }

    fn loop_overlay(&mut self) -> Result<(), Box<dyn Error>> {
        while self.state.running {
            self.render_overlay_screen()?;
            let until = Instant::now() + self.current_frame_delay();
            while Instant::now() < until {
                if event::poll(Duration::from_millis(10))? {
                    self.handle_event(event::read()?);
                }
            }
        }
        Ok(())
    }

    fn render_overlay_screen(&mut self) -> Result<(), Box<dyn Error>> {
        let frame_index = self.animation_frame_index(Instant::now());
        let frame = self.render_frame(frame_index)?;
        let mut stdout = io::stdout();
        queue!(stdout, MoveTo(0, 0), Clear(ClearType::All))?;
        writeln!(
            stdout,
            "{} ({})  {}  frame {}",
            self.pet.display_name, self.pet.id, self.state.animation, frame_index
        )?;
        writeln!(
            stdout,
            "runtime: overlay | 1-9 states | arrows/drag move | +/- scale | c color | q quit"
        )?;
        if !self.pet.description.is_empty() {
            writeln!(stdout, "{}", self.pet.description)?;
        }
        if !self.state.message.is_empty() {
            writeln!(stdout, "{}", self.state.message)?;
        }

        queue!(stdout, MoveTo(self.state.col, self.state.row))?;
        write_frame_at(
            &mut stdout,
            &frame,
            self.state.col,
            self.state.row,
            self.config.color,
        )?;
        stdout.flush()?;
        Ok(())
    }

    fn render_frame(
        &self,
        frame_index: usize,
    ) -> Result<crate::render::RenderedFrame, Box<dyn Error>> {
        render_pet_frame(
            &self.pet,
            &self.sheet,
            frame_index,
            self.config.width,
            self.config.height,
            self.config.calibration,
        )
    }

    fn current_frame_delay(&self) -> Duration {
        let fps = self.current_animation().fps.max(1.0);
        Duration::from_secs_f64(1.0 / fps)
    }

    fn current_animation(&self) -> crate::pet::Animation {
        self.pet.animation(&self.state.animation)
    }

    fn set_animation(&mut self, name: &str) {
        if self.pet.animations.contains_key(name) {
            self.state.animation = name.to_string();
            self.state.animation_started = Instant::now();
        }
    }

    fn animation_frame_index(&mut self, now: Instant) -> usize {
        let animation = self.current_animation();
        if animation.frames.is_empty() {
            return 0;
        }

        let elapsed = now
            .duration_since(self.state.animation_started)
            .as_secs_f64();
        let index = (elapsed * animation.fps.max(1.0)) as usize;
        if animation.looped {
            animation.frames[index % animation.frames.len()]
        } else if index >= animation.frames.len() {
            self.set_animation(&animation.fallback);
            self.current_animation().frames.first().copied().unwrap_or(0)
        } else {
            animation.frames[index]
        }
    }

    fn center_overlay(&mut self) {
        let (columns, rows) = terminal::size().unwrap_or((100, 32));
        let height = resolved_height(&self.pet, self.config.width, self.config.height);
        self.state.col = columns.saturating_sub(self.config.width as u16) / 2;
        self.state.row = 3 + rows.saturating_sub(height as u16 + 4) / 2;
    }

    fn handle_event(&mut self, event: Event) {
        match event {
            Event::Key(key) => self.handle_key(key.code),
            Event::Mouse(mouse) => match mouse.kind {
                MouseEventKind::Down(_) | MouseEventKind::Drag(_) => {
                    self.state.col = mouse.column;
                    self.state.row = mouse.row;
                    self.set_animation("wave");
                }
                MouseEventKind::Up(_) => self.set_animation("sip"),
                _ => {}
            },
            Event::Resize(_, _) => self.center_overlay(),
            _ => {}
        }
    }

    fn handle_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => self.state.running = false,
            KeyCode::Char('1') => self.set_animation(DEFAULT_ANIMATION),
            KeyCode::Char('2') => self.set_animation("move_left"),
            KeyCode::Char('3') => self.set_animation("move_right"),
            KeyCode::Char('4') => self.set_animation("wave"),
            KeyCode::Char('5') => self.set_animation("sit"),
            KeyCode::Char('6') => self.set_animation("sad"),
            KeyCode::Char('7') => self.set_animation("sleep"),
            KeyCode::Char('8') => self.set_animation("bounce"),
            KeyCode::Char('9') => self.set_animation("grumpy"),
            KeyCode::Char(' ') => self.set_animation("sip"),
            KeyCode::Char('+') | KeyCode::Char('=') => {
                self.config.width = (self.config.width + 2).min(80);
                self.state.message = format!("width {}", self.config.width);
            }
            KeyCode::Char('-') | KeyCode::Char('_') => {
                self.config.width = self.config.width.saturating_sub(2).max(4);
                self.state.message = format!("width {}", self.config.width);
            }
            KeyCode::Char('c') => {
                self.config.color = !self.config.color;
                self.state.message = format!(
                    "color {}",
                    if self.config.color { "on" } else { "off" }
                );
            }
            KeyCode::Left => {
                self.state.col = self.state.col.saturating_sub(1);
                self.set_animation("move_left");
            }
            KeyCode::Right => {
                self.state.col = self.state.col.saturating_add(1);
                self.set_animation("move_right");
            }
            KeyCode::Up => self.state.row = self.state.row.saturating_sub(1),
            KeyCode::Down => self.state.row = self.state.row.saturating_add(1),
            _ => {}
        }
    }
}

fn anchored_position(anchor: Anchor, width: u16, height: u16) -> (u16, u16) {
    let (columns, rows) = terminal::size().unwrap_or((100, 32));
    let margin_x = 2;
    let margin_y = 1;
    match anchor {
        Anchor::BottomRight => (
            columns.saturating_sub(width + margin_x),
            rows.saturating_sub(height + margin_y),
        ),
        Anchor::BottomLeft => (margin_x, rows.saturating_sub(height + margin_y)),
        Anchor::TopRight => (columns.saturating_sub(width + margin_x), margin_y),
        Anchor::TopLeft => (margin_x, margin_y),
        Anchor::Center => (
            columns.saturating_sub(width) / 2,
            rows.saturating_sub(height) / 2,
        ),
    }
}
