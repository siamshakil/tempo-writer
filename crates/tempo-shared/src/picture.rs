//! Pictures from files, for the preview and the image pane. They are read in the background, so
//! that a large photo doesn't interrupt typing.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, TryRecvError, channel},
    time::SystemTime,
};

use eframe::egui::{self, ColorImage, TextureFilter, TextureHandle, TextureOptions, Vec2};
use image::{DynamicImage, ExtendedColorType, ImageDecoder as _, ImageReader, codecs::jpeg};

const EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];
/// Larger pictures are made smaller. This is still more than most screens show.
const MAX_SIDE: usize = 4096;
/// One for the pane and one for the preview.
const KEEP: usize = 2;

/// Whether a file with this name is a picture that can be shown.
pub fn is_picture(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(stem, extension)| {
        !stem.is_empty() && EXTENSIONS.iter().any(|e| extension.eq_ignore_ascii_case(e))
    })
}

#[derive(Clone)]
pub struct Picture {
    pub texture: TextureHandle,
    /// In pixels, as in the file.
    pub size: Vec2,
}

struct Loaded {
    pixels: ColorImage,
    size: Vec2,
}

enum State {
    Loading(Receiver<Result<Loaded, String>>),
    Done(Result<Picture, String>),
}

struct Item {
    path: PathBuf,
    /// To notice when another program changes the file.
    modified: Option<SystemTime>,
    state: State,
}

/// The pictures used last.
#[derive(Default)]
pub struct Pictures {
    /// The last one was used most recently.
    items: Vec<Item>,
}

impl Pictures {
    /// Starts reading a picture, unless it is there already and the file is still the same.
    pub fn request(&mut self, ctx: &egui::Context, path: &Path) {
        let modified = fs::metadata(path).and_then(|m| m.modified()).ok();
        if let Some(at) = self.items.iter().position(|item| item.path == path) {
            if self.items[at].modified == modified {
                return;
            }
            self.items.remove(at);
        }
        let (sender, receiver) = channel();
        let max_side = ctx.input(|i| i.max_texture_side).min(MAX_SIDE);
        let (thread_ctx, file) = (ctx.clone(), path.to_owned());
        std::thread::spawn(move || {
            // Nobody may be waiting for it any more.
            let _ = sender.send(load(&file, max_side));
            thread_ctx.request_repaint();
        });
        self.items.push(Item {
            path: path.to_owned(),
            modified,
            state: State::Loading(receiver),
        });
        let surplus = self.items.len().saturating_sub(KEEP);
        self.items.drain(..surplus);
    }

    /// The picture, or why it can't be shown. None while it is being read.
    pub fn get(&mut self, ctx: &egui::Context, path: &Path) -> Option<Result<Picture, String>> {
        let Some(at) = self.items.iter().position(|item| item.path == path) else {
            self.request(ctx, path);
            return None;
        };
        let mut item = self.items.remove(at);
        if let State::Loading(receiver) = &item.state {
            let result = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("it could not be read".to_owned())),
            };
            if let Some(result) = result {
                item.state = State::Done(result.map(|loaded| Picture {
                    texture: ctx.load_texture("picture", loaded.pixels, OPTIONS),
                    size: loaded.size,
                }));
            }
        }
        let shown = match &item.state {
            State::Loading(_) => None,
            State::Done(result) => Some(result.clone()),
        };
        self.items.push(item);
        shown
    }
}

/// Smooth, also when a large picture is shown small.
const OPTIONS: TextureOptions = TextureOptions {
    mipmap_mode: Some(TextureFilter::Linear),
    ..TextureOptions::LINEAR
};

/// Writes a picture to a new JPG file. An existing file is an error, never replaced.
pub fn save_jpg(picture: &ColorImage, path: &Path) -> io::Result<()> {
    /// Sharp enough for the text in screenshots.
    const QUALITY: u8 = 92;
    let [width, height] = picture.resolution().map(|side| side as u32);
    // JPG has no transparency, so what is behind it becomes white.
    let on_white = picture.pixels().iter().flat_map(|color| {
        let white = 255 - color.a();
        [color.r(), color.g(), color.b()].map(|c| c.saturating_add(white))
    });
    let on_white: Vec<u8> = on_white.collect();
    let mut bytes = Vec::new();
    jpeg::JpegEncoder::new_with_quality(&mut bytes, QUALITY)
        .encode(&on_white, width, height, ExtendedColorType::Rgb8)
        .map_err(io::Error::other)?;
    let mut file = fs::File::create_new(path)?;
    io::Write::write_all(&mut file, &bytes).inspect_err(|_| {
        let _ = fs::remove_file(path); // Half a picture is of no use.
    })
}

fn load(path: &Path, max_side: usize) -> Result<Loaded, String> {
    let read = || -> image::ImageResult<DynamicImage> {
        // By its content, as the file's name can be wrong.
        let reader = ImageReader::open(path)?.with_guessed_format()?;
        let mut decoder = reader.into_decoder()?;
        // Phones store photos on their side, with a note on how to turn them.
        let orientation = decoder.orientation()?;
        let mut picture = DynamicImage::from_decoder(decoder)?;
        picture.apply_orientation(orientation);
        Ok(picture)
    };
    let mut picture = read().map_err(|e| e.to_string())?;
    let size = Vec2::new(picture.width() as f32, picture.height() as f32);
    let max_side = u32::try_from(max_side).unwrap_or(u32::MAX);
    if picture.width().max(picture.height()) > max_side {
        picture = picture.thumbnail(max_side, max_side);
    }
    let pixels = picture.into_rgba8();
    let sides = [pixels.width() as usize, pixels.height() as usize];
    Ok(Loaded {
        pixels: ColorImage::from_rgba_unmultiplied(sides, &pixels),
        size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_pictures_by_name() {
        for name in ["a.png", "B.JPG", "my photo.v2.jpeg", "x/y.webp", "নকশা.bmp"] {
            assert!(is_picture(name), "{name}");
        }
        for name in ["a", "png", ".png", "a.md", "a.svg", "a.png.md", "v1.2"] {
            assert!(!is_picture(name), "{name}");
        }
    }

    #[test]
    fn saves_as_jpg_on_white_and_never_over_a_file() {
        let path = std::env::temp_dir().join(format!("tempo-save-{}.jpg", std::process::id()));
        let _ = fs::remove_file(&path);
        // The left half is red, and the right one transparent.
        let red = |i: usize| {
            if i % 40 < 20 {
                [220, 20, 20, 255]
            } else {
                [0; 4]
            }
        };
        let pixels: Vec<u8> = (0..40 * 16).flat_map(red).collect();
        let picture = ColorImage::from_rgba_unmultiplied([40, 16], &pixels);
        save_jpg(&picture, &path).unwrap();
        let saved = load(&path, 99).unwrap().pixels;
        assert_eq!(saved.resolution(), [40, 16]);
        let [left, right] = [saved.pixels()[2], saved.pixels()[37]];
        assert!(left.r() > 200 && left.g() < 45, "{left:?}");
        assert!(right.r() > 245 && right.g() > 245, "{right:?}");
        let error = save_jpg(&picture, &path).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn reads_every_format_and_shrinks_large_ones() {
        let dir = std::env::temp_dir().join(format!("tempo-pictures-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let picture = image::RgbImage::from_pixel(60, 20, image::Rgb([200, 30, 40]));
        for extension in EXTENSIONS {
            let path = dir.join(format!("a.{extension}"));
            picture.save(&path).unwrap();
            let loaded = load(&path, 30).unwrap();
            assert_eq!(loaded.size, Vec2::new(60.0, 20.0), "{extension}");
            assert_eq!(loaded.pixels.resolution(), [30, 10], "{extension}");
            let color = loaded.pixels.pixels()[0];
            let near = |a: u8, b: u8| a.abs_diff(b) < 12;
            assert!(near(color.r(), 200) && near(color.g(), 30), "{extension}");
        }
        // The content counts, not the name.
        fs::rename(dir.join("a.png"), dir.join("b.jpg")).unwrap();
        assert_eq!(
            load(&dir.join("b.jpg"), 99).unwrap().pixels.resolution(),
            [60, 20]
        );
        fs::write(dir.join("text.png"), "no picture").unwrap();
        assert!(load(&dir.join("text.png"), 99).is_err());
        assert!(load(&dir.join("gone.png"), 99).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
