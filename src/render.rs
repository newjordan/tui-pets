use crate::pet::Pet;
use crossterm::{cursor::MoveTo, queue};
use dotmax::BrailleGrid;
use image::{imageops, Rgba, RgbaImage};
use std::{error::Error, io::{self, Write}};

const DEFAULT_ALPHA_THRESHOLD: u8 = 24;
const BAYER_4: [[f32; 4]; 4] = [
    [0.0, 0.5, 0.125, 0.625],
    [0.75, 0.25, 0.875, 0.375],
    [0.1875, 0.6875, 0.0625, 0.5625],
    [0.9375, 0.4375, 0.8125, 0.3125],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderStyle {
    Balanced,
    Silhouette,
    Detail,
}

#[derive(Clone, Copy, Debug)]
pub struct Calibration {
    pub alpha_threshold: u8,
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub style: RenderStyle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Debug)]
pub struct RenderedFrame {
    pub chars: Vec<Vec<char>>,
    pub colors: Vec<Vec<Option<Rgb>>>,
}

impl Default for Calibration {
    fn default() -> Self {
        Self {
            alpha_threshold: DEFAULT_ALPHA_THRESHOLD,
            brightness: 1.0,
            contrast: 1.18,
            saturation: 1.05,
            style: RenderStyle::Balanced,
        }
    }
}

impl RenderedFrame {
    pub fn width(&self) -> usize {
        self.chars.first().map_or(0, Vec::len)
    }

    pub fn height(&self) -> usize {
        self.chars.len()
    }
}

pub fn render_pet_frame(
    pet: &Pet,
    sheet: &RgbaImage,
    frame_index: usize,
    width_cells: usize,
    height_cells: Option<usize>,
    calibration: Calibration,
) -> Result<RenderedFrame, Box<dyn Error>> {
    if frame_index >= pet.frame_count() {
        return Err(format!(
            "frame {frame_index} out of range for {} frames",
            pet.frame_count()
        )
        .into());
    }

    let frame_x = (frame_index as u32 % pet.frame.columns) * pet.frame.width;
    let frame_y = (frame_index as u32 / pet.frame.columns) * pet.frame.height;
    let source = imageops::crop_imm(sheet, frame_x, frame_y, pet.frame.width, pet.frame.height)
        .to_image();
    let height_cells = resolved_height(pet, width_cells, height_cells);
    let dot_width = width_cells * 2;
    let dot_height = height_cells * 4;
    let resized = imageops::resize(
        &source,
        dot_width as u32,
        dot_height as u32,
        imageops::FilterType::Triangle,
    );

    let mut grid = BrailleGrid::new(width_cells, height_cells)?;
    let mut colors = vec![vec![None; width_cells]; height_cells];

    for cell_y in 0..height_cells {
        for cell_x in 0..width_cells {
            let mut sum_r = 0u32;
            let mut sum_g = 0u32;
            let mut sum_b = 0u32;
            let mut sum_a = 0u32;

            for dy in 0..4 {
                for dx in 0..2 {
                    let dot_x = cell_x * 2 + dx;
                    let dot_y = cell_y * 4 + dy;
                    let pixel = resized.get_pixel(dot_x as u32, dot_y as u32);
                    if should_set_dot(&resized, dot_x, dot_y, calibration) {
                        grid.set_dot(dot_x, dot_y)?;
                        let rgb = calibrated_rgb(pixel, calibration);
                        let alpha = u32::from(pixel.0[3]);
                        sum_r += u32::from(rgb.r) * alpha;
                        sum_g += u32::from(rgb.g) * alpha;
                        sum_b += u32::from(rgb.b) * alpha;
                        sum_a += alpha;
                    }
                }
            }

            if sum_a > 0 {
                colors[cell_y][cell_x] = Some(Rgb {
                    r: (sum_r / sum_a) as u8,
                    g: (sum_g / sum_a) as u8,
                    b: (sum_b / sum_a) as u8,
                });
            }
        }
    }

    Ok(RenderedFrame {
        chars: grid.to_unicode_grid(),
        colors,
    })
}

pub fn resolved_height(pet: &Pet, width_cells: usize, explicit_height: Option<usize>) -> usize {
    if let Some(height) = explicit_height {
        return height.max(2);
    }
    let dot_width = width_cells * 2;
    let aspect = pet.frame.height as f64 / pet.frame.width as f64;
    ((dot_width as f64 * aspect) / 4.0).round().max(2.0) as usize
}

pub fn write_frame(
    out: &mut impl Write,
    frame: &RenderedFrame,
    inline: bool,
    color: bool,
) -> io::Result<()> {
    if inline {
        if let Some(row) = frame.chars.first() {
            write_row(out, row, &frame.colors[0], color)?;
        }
        writeln!(out)?;
        return Ok(());
    }

    for (row_index, row) in frame.chars.iter().enumerate() {
        write_row(out, row, &frame.colors[row_index], color)?;
        writeln!(out)?;
    }
    Ok(())
}

pub fn write_frame_at(
    out: &mut impl Write,
    frame: &RenderedFrame,
    col: u16,
    row: u16,
    color: bool,
) -> io::Result<()> {
    for (row_index, chars) in frame.chars.iter().enumerate() {
        queue!(out, MoveTo(col, row + row_index as u16))?;
        write_row(out, chars, &frame.colors[row_index], color)?;
    }
    Ok(())
}

pub fn clear_frame_at(
    out: &mut impl Write,
    width: usize,
    height: usize,
    col: u16,
    row: u16,
) -> io::Result<()> {
    let blank = " ".repeat(width);
    for row_index in 0..height {
        queue!(out, MoveTo(col, row + row_index as u16))?;
        write!(out, "{blank}")?;
    }
    Ok(())
}

fn write_row(
    out: &mut impl Write,
    row: &[char],
    colors: &[Option<Rgb>],
    color: bool,
) -> io::Result<()> {
    for (index, ch) in row.iter().enumerate() {
        if *ch == '\u{2800}' {
            write!(out, " ")?;
            continue;
        }
        if color {
            if let Some(rgb) = colors[index] {
                write!(
                    out,
                    "\x1b[38;2;{};{};{}m{}\x1b[0m",
                    rgb.r, rgb.g, rgb.b, ch
                )?;
            } else {
                write!(out, "{ch}")?;
            }
        } else {
            write!(out, "{ch}")?;
        }
    }
    Ok(())
}

fn should_set_dot(image: &RgbaImage, x: usize, y: usize, calibration: Calibration) -> bool {
    let pixel = image.get_pixel(x as u32, y as u32);
    if !visible(pixel, calibration.alpha_threshold) {
        return false;
    }

    match calibration.style {
        RenderStyle::Silhouette => true,
        RenderStyle::Balanced => is_alpha_edge(image, x, y, calibration.alpha_threshold)
            || dithered_strength(pixel, x, y, calibration) > 0.0,
        RenderStyle::Detail => is_detail_edge(image, x, y, calibration.alpha_threshold)
            || dithered_strength(pixel, x, y, calibration) > -0.15,
    }
}

fn dithered_strength(pixel: &Rgba<u8>, x: usize, y: usize, calibration: Calibration) -> f32 {
    let rgb = calibrated_rgb(pixel, calibration);
    let luma = luminance(rgb) / 255.0;
    let alpha = f32::from(pixel.0[3]) / 255.0;
    let darkness = 1.0 - luma;
    let threshold = BAYER_4[y % 4][x % 4];
    let strength = darkness * 0.82 + alpha * 0.18;
    strength - threshold
}

fn is_alpha_edge(image: &RgbaImage, x: usize, y: usize, threshold: u8) -> bool {
    let width = image.width() as i32;
    let height = image.height() as i32;
    let x = x as i32;
    let y = y as i32;
    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        let nx = x + dx;
        let ny = y + dy;
        if nx < 0 || ny < 0 || nx >= width || ny >= height {
            return true;
        }
        if !visible(image.get_pixel(nx as u32, ny as u32), threshold) {
            return true;
        }
    }
    false
}

fn is_detail_edge(image: &RgbaImage, x: usize, y: usize, threshold: u8) -> bool {
    if is_alpha_edge(image, x, y, threshold) {
        return true;
    }

    let base = luminance(calibrated_rgb(
        image.get_pixel(x as u32, y as u32),
        Calibration::default(),
    ));
    let width = image.width() as i32;
    let height = image.height() as i32;
    let x = x as i32;
    let y = y as i32;
    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        let nx = x + dx;
        let ny = y + dy;
        if nx < 0 || ny < 0 || nx >= width || ny >= height {
            continue;
        }
        let other = luminance(calibrated_rgb(
            image.get_pixel(nx as u32, ny as u32),
            Calibration::default(),
        ));
        if (base - other).abs() > 42.0 {
            return true;
        }
    }
    false
}

fn visible(pixel: &Rgba<u8>, alpha_threshold: u8) -> bool {
    pixel.0[3] > alpha_threshold
}

fn calibrated_rgb(pixel: &Rgba<u8>, calibration: Calibration) -> Rgb {
    let mut r = f32::from(pixel.0[0]) / 255.0;
    let mut g = f32::from(pixel.0[1]) / 255.0;
    let mut b = f32::from(pixel.0[2]) / 255.0;

    let gray = r * 0.2126 + g * 0.7152 + b * 0.0722;
    r = gray + (r - gray) * calibration.saturation;
    g = gray + (g - gray) * calibration.saturation;
    b = gray + (b - gray) * calibration.saturation;

    r = ((r - 0.5) * calibration.contrast + 0.5) * calibration.brightness;
    g = ((g - 0.5) * calibration.contrast + 0.5) * calibration.brightness;
    b = ((b - 0.5) * calibration.contrast + 0.5) * calibration.brightness;

    Rgb {
        r: to_u8(r),
        g: to_u8(g),
        b: to_u8(b),
    }
}

fn luminance(rgb: Rgb) -> f32 {
    f32::from(rgb.r) * 0.2126 + f32::from(rgb.g) * 0.7152 + f32::from(rgb.b) * 0.0722
}

fn to_u8(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

