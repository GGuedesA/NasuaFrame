use std::collections::HashMap;

use image::{GrayImage, Luma, RgbaImage, imageops};
use nasua_core::reward::Word;

const SCALE: u32 = 2;
const NAMES_TOP: f32 = 0.37;
const NAMES_BOTTOM: f32 = 0.44;
pub const CARD_WIDTH: f32 = 0.2235;

pub fn names_strip(img: &RgbaImage) -> RgbaImage {
    let (w, h) = (img.width() as f32, img.height() as f32);
    let half = (2.0 * CARD_WIDTH * h).min(w / 2.0);
    let x = (w / 2.0 - half) as u32;
    let y = (NAMES_TOP * h) as u32;
    let width = (2.0 * half) as u32;
    let height = ((NAMES_BOTTOM - NAMES_TOP) * h) as u32;
    imageops::crop_imm(img, x, y, width, height).to_image()
}

pub fn prepare(img: &RgbaImage) -> GrayImage {
    let mut gray = imageops::grayscale(img);
    imageops::invert(&mut gray);
    upscale(&gray)
}

pub fn text_color(img: &RgbaImage, words: &[Word]) -> Option<[f32; 3]> {
    let scale = SCALE as f32;
    let mut bins: HashMap<[u8; 3], (u32, [f32; 3])> = HashMap::new();
    for word in words {
        let xs = (word.x / scale) as u32..(((word.x + word.width) / scale) as u32).min(img.width());
        let ys =
            (word.y / scale) as u32..(((word.y + word.height) / scale) as u32).min(img.height());
        for y in ys {
            for x in xs.clone() {
                let [r, g, b, _] = img.get_pixel(x, y).0;
                let rgb = [r, g, b].map(f32::from);
                if 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2] < 90.0 {
                    continue;
                }
                let bin = bins.entry([r >> 4, g >> 4, b >> 4]).or_default();
                bin.0 += 1;
                for (sum, value) in bin.1.iter_mut().zip(rgb) {
                    *sum += value;
                }
            }
        }
    }
    bins.into_values()
        .max_by_key(|(count, _)| *count)
        .map(|(count, sum)| sum.map(|v| v / count as f32))
}

pub fn by_color(img: &RgbaImage, color: [f32; 3]) -> GrayImage {
    let gray = GrayImage::from_fn(img.width(), img.height(), |x, y| {
        let pixel = img.get_pixel(x, y).0;
        let distance = (0..3)
            .map(|i| (f32::from(pixel[i]) - color[i]).powi(2))
            .sum::<f32>()
            .sqrt();
        Luma([(2.0 * distance).min(255.0) as u8])
    });
    upscale(&gray)
}

fn upscale(img: &GrayImage) -> GrayImage {
    imageops::resize(
        img,
        img.width() * SCALE,
        img.height() * SCALE,
        imageops::FilterType::Triangle,
    )
}

#[cfg(windows)]
pub fn read_names(
    strip: &RgbaImage,
    language: Option<&str>,
) -> windows::core::Result<(Vec<Word>, GrayImage)> {
    let gray = prepare(strip);
    let words = ocr::read(&gray, language)?;
    let Some(color) = text_color(strip, &words) else {
        return Ok((words, gray));
    };
    let colored = by_color(strip, color);
    Ok((ocr::read(&colored, language)?, colored))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[cfg(any(windows, test))]
impl Area {
    fn clip(self, inner: Area) -> Area {
        let (right, bottom) = (self.x + self.width as i32, self.y + self.height as i32);
        let x = inner.x.clamp(self.x, right);
        let y = inner.y.clamp(self.y, bottom);
        Area {
            x,
            y,
            width: (inner.x + inner.width as i32).clamp(x, right).abs_diff(x),
            height: (inner.y + inner.height as i32).clamp(y, bottom).abs_diff(y),
        }
    }
}

#[cfg(windows)]
fn primary() -> Result<xcap::Monitor, xcap::XCapError> {
    let monitors = xcap::Monitor::all()?;
    monitors
        .iter()
        .find(|m| m.is_primary().unwrap_or(false))
        .or(monitors.first())
        .cloned()
        .ok_or_else(|| xcap::XCapError::new("no monitor found"))
}

#[cfg(windows)]
pub fn capture_primary() -> Result<RgbaImage, xcap::XCapError> {
    primary()?.capture_image()
}

#[cfg(windows)]
pub fn capture_game(is_game: impl Fn(u32) -> bool) -> Result<(RgbaImage, Area), xcap::XCapError> {
    let size = |w: &xcap::Window| w.width().unwrap_or(0) * w.height().unwrap_or(0);
    let game = xcap::Window::all()?
        .into_iter()
        .filter(|w| w.pid().is_ok_and(&is_game) && !w.is_minimized().unwrap_or(true))
        .max_by_key(size);
    let monitor = match &game {
        Some(window) => window.current_monitor()?,
        None => primary()?,
    };
    let screen = Area {
        x: monitor.x()?,
        y: monitor.y()?,
        width: monitor.width()?,
        height: monitor.height()?,
    };
    let area = match &game {
        Some(window) => screen.clip(Area {
            x: window.x()?,
            y: window.y()?,
            width: window.width()?,
            height: window.height()?,
        }),
        None => screen,
    };
    let shot = monitor.capture_region(
        area.x.abs_diff(screen.x),
        area.y.abs_diff(screen.y),
        area.width,
        area.height,
    )?;
    Ok((shot, area))
}

#[cfg(windows)]
pub mod ocr {
    use image::GrayImage;
    use nasua_core::reward::Word;
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    use windows::core::{HSTRING, Result};

    pub fn languages() -> Result<Vec<String>> {
        OcrEngine::AvailableRecognizerLanguages()?
            .into_iter()
            .map(|l| l.LanguageTag().map(|t| t.to_string()))
            .collect()
    }

    /// none uses the windows language
    pub fn read(img: &GrayImage, language: Option<&str>) -> Result<Vec<Word>> {
        let engine = match language {
            Some(tag) => {
                OcrEngine::TryCreateFromLanguage(&Language::CreateLanguage(&HSTRING::from(tag))?)?
            }
            None => OcrEngine::TryCreateFromUserProfileLanguages()?,
        };

        let bgra: Vec<u8> = img
            .pixels()
            .flat_map(|p| [p.0[0], p.0[0], p.0[0], 255])
            .collect();
        let writer = DataWriter::new()?;
        writer.WriteBytes(&bgra)?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &writer.DetachBuffer()?,
            BitmapPixelFormat::Bgra8,
            img.width() as i32,
            img.height() as i32,
        )?;

        let result = engine.RecognizeAsync(&bitmap)?.join()?;
        let mut words = Vec::new();
        for (line, ocr_line) in result.Lines()?.into_iter().enumerate() {
            for word in ocr_line.Words()? {
                let rect = word.BoundingRect()?;
                words.push(Word {
                    text: word.Text()?.to_string(),
                    line,
                    x: rect.X,
                    y: rect.Y,
                    width: rect.Width,
                    height: rect.Height,
                });
            }
        }
        Ok(words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn names_strip_is_centered_and_scales_with_height() {
        let img = RgbaImage::new(1360, 716);
        let strip = names_strip(&img);
        assert_eq!(strip.width(), 640);
        assert_eq!(strip.height(), 50);

        let wide = names_strip(&RgbaImage::new(2720, 716));
        assert_eq!(wide.width(), 640);
    }

    #[test]
    fn prepare_turns_light_text_dark() {
        let img = RgbaImage::from_fn(4, 4, |x, _| {
            if x == 0 {
                Rgba([240, 240, 240, 255])
            } else {
                Rgba([10, 10, 10, 255])
            }
        });
        let out = prepare(&img);
        assert_eq!(out.dimensions(), (8, 8));
        assert!(out.get_pixel(0, 0).0[0] < 30);
        assert!(out.get_pixel(7, 7).0[0] > 230);
    }

    #[test]
    fn text_color_is_the_most_common_bright_color_in_the_words() {
        let img = RgbaImage::from_fn(10, 4, |x, _| match x {
            0..6 => Rgba([100, 170, 250, 255]),
            6..8 => Rgba([240, 190, 60, 255]),
            _ => Rgba([10, 10, 10, 255]),
        });
        let word = Word {
            text: "x".into(),
            line: 0,
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 8.0,
        };
        assert_eq!(text_color(&img, &[word]), Some([100.0, 170.0, 250.0]));
        assert_eq!(text_color(&img, &[]), None);
    }

    #[test]
    fn by_color_keeps_only_the_text_color() {
        let img = RgbaImage::from_fn(2, 1, |x, _| match x {
            0 => Rgba([100, 170, 250, 255]),
            _ => Rgba([240, 190, 60, 255]),
        });
        let out = by_color(&img, [100.0, 170.0, 250.0]);
        assert_eq!(out.get_pixel(0, 0).0[0], 0);
        assert_eq!(out.get_pixel(3, 1).0[0], 255);
    }

    fn area(x: i32, y: i32, width: u32, height: u32) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn clip_keeps_the_part_on_the_monitor() {
        let second = area(1920, 0, 2560, 1440);
        assert_eq!(second.clip(area(1920, 0, 2560, 1440)), second);
        assert_eq!(
            second.clip(area(2000, 100, 1280, 720)),
            area(2000, 100, 1280, 720)
        );
        assert_eq!(
            second.clip(area(1800, -50, 1280, 720)),
            area(1920, 0, 1160, 670)
        );
        assert_eq!(second.clip(area(0, 0, 800, 600)).width, 0);
    }
}
