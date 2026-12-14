//! Embedded artwork is available on the first frame. Optional station icons are
//! downloaded and decoded on bounded workers. Only the UI creates GPU textures.
use crate::model::{web_url, Station};
use eframe::egui::{
    self, pos2, vec2, ColorImage, Context, Rect, TextureHandle, TextureOptions, Ui,
};
use image::{DynamicImage, ImageDecoder, ImageReader, Limits};
use include_dir::{include_dir, Dir};
use reqwest::blocking::Client;
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

static ASSETS: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/assets");
const MAX_DOWNLOAD: u64 = 2 * 1024 * 1024;
const MAX_PIXELS: u64 = 4 * 1024 * 1024;
const ICON_SIDE: u32 = 320;
const MAX_ICONS: usize = 96;
const RETRY_DELAY: Duration = Duration::from_secs(300);

// The OpenGL backend builds mipmaps at upload, not on every redraw.
const SAMPLING: TextureOptions =
    TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
const SIZES_PER_IMAGE: usize = 3;

// The default ICO decoder ranks color depth before area. A 16px BGRA entry can
// otherwise hide a 256px PNG marked with unspecified bit depth.
fn largest_ico(bytes: &[u8]) -> Option<Vec<u8>> {
    if !bytes.starts_with(&[0, 0, 1, 0]) || bytes.len() < 6 {
        return None;
    }
    let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
    if count <= 1 {
        return None;
    }
    let dir = bytes.get(6..6 + count * 16)?;
    let dimension = |n: u8| if n == 0 { 256 } else { u32::from(n) };
    let (_, entry, pixels) = dir
        .as_chunks::<16>()
        .0
        .iter()
        .filter_map(|entry| {
            let n = u32::from_le_bytes(entry[8..12].try_into().ok()?) as usize;
            let pos = u32::from_le_bytes(entry[12..16].try_into().ok()?) as usize;
            if n == 0 || pos < 6 + dir.len() {
                return None;
            }
            let pixels = bytes.get(pos..pos.checked_add(n)?)?;
            let score = (
                dimension(entry[0]) * dimension(entry[1]),
                u16::from_le_bytes([entry[6], entry[7]]),
            );
            Some((score, entry, pixels))
        })
        .max_by_key(|item| item.0)?;
    let mut icon = vec![0, 0, 1, 0, 1, 0];
    icon.extend_from_slice(&entry[..12]);
    icon.extend_from_slice(&22u32.to_le_bytes());
    icon.extend_from_slice(pixels);
    Some(icon)
}

fn scaled_size([w, h]: [usize; 2], scale: f32) -> [usize; 2] {
    [w, h].map(|n| ((n as f32 * scale).round() as usize).clamp(1, n))
}

// ColorImage already has premultiplied alpha. Convert the RGB channels to
// linear light before filtering and clamp Lanczos ringing at transparent edges.
fn resize_logo(src: &ColorImage, [w, h]: [usize; 2]) -> ColorImage {
    static LINEAR: std::sync::LazyLock<[u16; 256]> = std::sync::LazyLock::new(|| {
        std::array::from_fn(|i| {
            (egui::ecolor::linear_f32_from_gamma_u8(i as u8) * 65535.0).round() as u16
        })
    });
    let linear = image::ImageBuffer::from_fn(src.width() as u32, src.height() as u32, |x, y| {
        let c = src.pixels[y as usize * src.width() + x as usize];
        image::Rgba([
            LINEAR[c.r() as usize],
            LINEAR[c.g() as usize],
            LINEAR[c.b() as usize],
            u16::from(c.a()) * 257,
        ])
    });
    let (w, h) = (w as u32, h as u32);
    // A box prefilter bounds the Lanczos workload for very large originals.
    let reduced = if linear.width() > w * 4 && linear.height() > h * 4 {
        image::imageops::thumbnail(&linear, w * 3, h * 3)
    } else {
        linear
    };
    let filtered = image::imageops::resize(&reduced, w, h, image::imageops::FilterType::Lanczos3);
    let pixels = filtered
        .pixels()
        .map(|p| {
            let [r, g, b, a] = p.0;
            let rgb = |channel: u16| f32::from(channel.min(a)) / 65535.0;
            egui::Color32::from(egui::Rgba::from_rgba_premultiplied(
                rgb(r),
                rgb(g),
                rgb(b),
                f32::from(a) / 65535.0,
            ))
        })
        .collect();
    ColorImage {
        size: [w as usize, h as usize],
        pixels,
    }
}

const SETTLE_TIME: Duration = Duration::from_millis(140);

#[derive(Hash, Eq, PartialEq)]
enum JobKey {
    Decode(String),
    Scale(u64, [usize; 2]),
}

type Work = Box<dyn FnOnce() + Send>;

struct Pending {
    ready: mpsc::Receiver<Option<ColorImage>>,
    token: Arc<()>,
    frame: u64,
}

struct Motion {
    ctx: Context,
    viewport: Option<egui::Vec2>,
    until: Option<Instant>,
    queue: Option<mpsc::SyncSender<Work>>,
    pending: HashMap<JobKey, Pending>,
    frame: u64,
    uploaded: bool,
}

impl Motion {
    fn new(ctx: &Context) -> Self {
        Self {
            ctx: ctx.clone(),
            viewport: None,
            until: None,
            queue: None,
            pending: HashMap::new(),
            frame: 0,
            uploaded: false,
        }
    }

    fn begin_frame(&mut self, size: egui::Vec2, now: Instant) -> bool {
        self.uploaded = false;
        // Don't keep work for pictures that have scrolled off screen.
        self.pending.retain(|_, job| job.frame == self.frame);
        self.frame += 1;
        if self
            .viewport
            .replace(size)
            .is_some_and(|previous| previous != size)
        {
            if self.until.is_none() {
                self.pending
                    .retain(|key, _| matches!(key, JobKey::Decode(_)));
                if self.queue.is_none() {
                    let (tx, rx) = mpsc::sync_channel::<Work>(16);
                    if thread::Builder::new()
                        .name("radio-art-resize".into())
                        .spawn(move || {
                            for job in rx {
                                job();
                            }
                        })
                        .is_ok()
                    {
                        self.queue = Some(tx);
                    }
                }
            }
            self.until = Some(now + SETTLE_TIME);
        }
        if let Some(deadline) = self.until {
            if now < deadline {
                self.ctx.request_repaint_after(deadline - now);
                return true;
            }
            self.until = None;
        }
        false
    }

    // One CPU worker and a bounded queue. Dropping a pending entry cancels a
    // stale resize before it starts. An already running job can finish harmlessly.
    fn process(
        &mut self,
        key: JobKey,
        f: impl FnOnce() -> Option<ColorImage> + Send + 'static,
    ) -> Option<ColorImage> {
        if let Some(job) = self.pending.get_mut(&key) {
            job.frame = self.frame;
            if self.uploaded {
                self.ctx.request_repaint();
                return None;
            }
            match job.ready.try_recv() {
                Ok(result) => {
                    self.pending.remove(&key);
                    return result;
                }
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.pending.remove(&key);
                }
            }
        }
        let Some(queue) = &self.queue else { return f() };
        if self.pending.len() >= 16 {
            self.ctx.request_repaint_after(Duration::from_millis(16));
            return None;
        }
        let (sender, ready) = mpsc::channel();
        let pending = Pending {
            ready,
            token: Arc::new(()),
            frame: self.frame,
        };
        let valid = Arc::downgrade(&pending.token);
        let ctx = self.ctx.clone();
        let task: Work = Box::new(move || {
            if valid.strong_count() > 0 && sender.send(f()).is_ok() {
                ctx.request_repaint();
            }
        });
        if queue.try_send(task).is_ok() {
            self.pending.insert(key, pending);
        } else {
            self.ctx.request_repaint_after(Duration::from_millis(16));
        }
        None
    }
}

fn resample(source: &ColorImage, target: [usize; 2], cover: bool) -> ColorImage {
    if !cover {
        return resize_logo(source, target);
    }
    let bytes = source.pixels.iter().flat_map(|c| c.to_array()).collect();
    let rgba =
        image::RgbaImage::from_raw(source.width() as u32, source.height() as u32, bytes).unwrap();
    let small = image::imageops::thumbnail(&rgba, target[0] as u32, target[1] as u32);
    ColorImage::from_rgba_premultiplied(target, small.as_raw())
}

struct Picture {
    id: u64,
    source: Arc<ColorImage>,
    variants: Vec<TextureHandle>,
}

impl Picture {
    fn new(source: ColorImage) -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            source: Arc::new(source),
            variants: Vec::new(),
        }
    }

    fn size(&self) -> egui::Vec2 {
        vec2(self.source.width() as f32, self.source.height() as f32)
    }

    fn texture(&mut self, motion: &mut Motion, frame: Rect, cover: bool) -> TextureHandle {
        let physical = frame.size() * motion.ctx.pixels_per_point();
        let size = self.size();
        let x = physical.x / size.x;
        let y = physical.y / size.y;
        let gpu_limit = motion.ctx.input(|i| i.max_texture_side) as f32 / size.x.max(size.y);
        let scale = if cover {
            // Fixed resolution steps for resizable panels. Glow handles the final
            // fractional reduction with trilinear filtering.
            let mut step = 1.0;
            while step > 0.125 && (step * 0.5 >= x.max(y) || step > gpu_limit) {
                step *= 0.5;
            }
            step
        } else {
            x.min(y).min(1.0)
        };
        let target = scaled_size(self.source.size, scale.min(gpu_limit));
        if let Some(i) = self.variants.iter().position(|t| t.size() == target) {
            let texture = self.variants.remove(i);
            self.variants.push(texture.clone());
            return texture;
        }
        let fallback = self.variants.iter().max_by_key(|t| t.size()[0]);
        // The layout can change by a pixel every frame while dragging. Use a
        // previously uploaded mip chain, including across cover size thresholds.
        if motion.until.is_some() {
            if let Some(texture) = fallback {
                return texture.clone();
            }
        }
        let key = JobKey::Scale(self.id, target);
        let source = self.source.clone();
        let pixels = if let Some(texture) = fallback {
            if target == source.size {
                if motion.uploaded && motion.queue.is_some() {
                    motion.ctx.request_repaint();
                    return texture.clone();
                }
                source
            } else {
                let Some(pixels) =
                    motion.process(key, move || Some(resample(&source, target, cover)))
                else {
                    return texture.clone();
                };
                Arc::new(pixels)
            }
        } else if target == source.size || (motion.queue.is_some() && gpu_limit >= 1.0) {
            if target != source.size && motion.until.is_none() {
                motion.ctx.request_repaint();
            }
            source
        } else {
            // Keep first paint synchronous when the window opens.
            Arc::new(resample(&source, target, cover))
        };
        let texture =
            motion
                .ctx
                .load_texture("radio-art", egui::ImageData::Color(pixels), SAMPLING);
        motion.uploaded = true;
        if self.variants.len() == SIZES_PER_IMAGE {
            drop(self.variants.remove(0));
        }
        self.variants.push(texture.clone());
        texture
    }

    fn paint(&mut self, motion: &mut Motion, ui: &Ui, r: Rect, radius: f32, cover: bool) {
        let (mut frame, uv) = placement(self.size(), r, cover);
        let texture = self.texture(motion, frame, cover);
        if !cover && motion.until.is_none() {
            let ppp = ui.ctx().pixels_per_point();
            let snap = |p: egui::Pos2| pos2((p.x * ppp).round() / ppp, (p.y * ppp).round() / ppp);
            let min = snap(frame.min);
            frame =
                Rect::from_min_size(min, (frame.size() * ppp).round().max(vec2(1.0, 1.0)) / ppp);
        }
        egui::Image::from_texture(&texture)
            .uv(uv)
            .corner_radius(radius)
            .paint_at(ui, frame);
    }
}

fn decode(bytes: &[u8], max_side: u32) -> Option<ColorImage> {
    let icon = largest_ico(bytes);
    let bytes = icon.as_deref().unwrap_or(bytes);
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(32 * 1024 * 1024);
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    reader.limits(limits);
    let decoder = reader.into_decoder().ok()?;
    let (w, h) = decoder.dimensions();
    if w == 0
        || h == 0
        || u64::from(w) * u64::from(h) > MAX_PIXELS
        || decoder.total_bytes() > 32 * 1024 * 1024
    {
        return None;
    }
    let pixels = DynamicImage::from_decoder(decoder).ok()?.into_rgba8();
    let source = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], pixels.as_raw());
    if w.max(h) > max_side {
        let target = scaled_size(source.size, max_side as f32 / w.max(h) as f32);
        return Some(resize_logo(&source, target));
    }
    Some(source)
}

fn download(client: &Client, url: &str) -> Option<ColorImage> {
    let response = client.get(url).header("Accept", "image/*").send().ok()?;
    if !response.status().is_success()
        || response.content_length().is_some_and(|n| n > MAX_DOWNLOAD)
    {
        return None;
    }
    // Enforce the same limit on chunked responses and incorrect Content-Length values.
    let mut bytes = Vec::new();
    response
        .take(MAX_DOWNLOAD + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_DOWNLOAD {
        return None;
    }
    decode(&bytes, ICON_SIDE)
}

struct Cached {
    picture: Option<Picture>,
    loaded: Instant,
    last_used: Instant,
}

struct Remote {
    jobs: mpsc::SyncSender<String>,
    ready: mpsc::Receiver<(String, Option<ColorImage>)>,
    pending: HashSet<String>,
    cache: HashMap<String, Cached>,
}

impl Remote {
    fn new(ctx: &Context) -> Self {
        let (jobs, receiver) = mpsc::sync_channel::<String>(24);
        let receiver = Arc::new(Mutex::new(receiver));
        let (sender, ready) = mpsc::sync_channel(6);
        for i in 0..3 {
            let receiver = receiver.clone();
            let sender = sender.clone();
            let ctx = ctx.clone();
            let _ = thread::Builder::new()
                .name(format!("station-art-{i}"))
                .spawn(move || {
                    let client = Client::builder()
                        .user_agent(concat!("InternetRadioDesktop/", env!("CARGO_PKG_VERSION")))
                        .connect_timeout(Duration::from_secs(3))
                        .timeout(Duration::from_secs(6))
                        .redirect(reqwest::redirect::Policy::limited(4))
                        .build()
                        .ok();
                    loop {
                        // Hold the receiver lock just long enough to take a single job.
                        let job = match receiver.lock() {
                            Ok(queue) => queue.recv(),
                            Err(_) => break,
                        };
                        let Ok(url) = job else { break };
                        let image = client.as_ref().and_then(|client| download(client, &url));
                        if sender.send((url, image)).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                    }
                });
        }
        Self {
            jobs,
            ready,
            pending: HashSet::new(),
            cache: HashMap::new(),
        }
    }

    fn collect_ready(&mut self) {
        while let Ok((url, image)) = self.ready.try_recv() {
            self.pending.remove(&url);
            if self.cache.len() >= MAX_ICONS {
                if let Some(key) = self
                    .cache
                    .iter()
                    .min_by_key(|(_, entry)| entry.last_used)
                    .map(|(key, _)| key.clone())
                {
                    self.cache.remove(&key);
                }
            }
            let now = Instant::now();
            self.cache.insert(
                url,
                Cached {
                    picture: image.map(Picture::new),
                    loaded: now,
                    last_used: now,
                },
            );
        }
    }

    fn picture(&mut self, source: &str) -> Option<&mut Picture> {
        self.collect_ready();
        let url = web_url(source)?;
        if self
            .cache
            .get(&url)
            .is_some_and(|entry| entry.picture.is_some() || entry.loaded.elapsed() < RETRY_DELAY)
        {
            let entry = self.cache.get_mut(&url)?;
            entry.last_used = Instant::now();
            return entry.picture.as_mut();
        }
        if !self.pending.contains(&url) && self.jobs.try_send(url.clone()).is_ok() {
            self.pending.insert(url);
        }
        None
    }
}

pub struct Art {
    motion: Motion,
    bundled: HashMap<String, Picture>,
    covers: HashMap<[u8; 32], (u64, Option<Picture>)>,
    remote: Option<Remote>,
}

impl Art {
    pub fn new(ctx: &Context, online: bool) -> Self {
        Self {
            motion: Motion::new(ctx),
            bundled: HashMap::new(),
            covers: HashMap::new(),
            remote: online.then(|| Remote::new(ctx)),
        }
    }

    pub fn begin_frame(&mut self, size: egui::Vec2, now: Instant) -> bool {
        self.motion.begin_frame(size, now)
    }

    fn embedded<'a>(
        bundled: &'a mut HashMap<String, Picture>,
        motion: &mut Motion,
        path: &str,
    ) -> Option<&'a mut Picture> {
        if path.contains("..")
            || path.contains("//")
            || path.contains('\x5c')
            || path.contains("./")
        {
            return None;
        }
        if !bundled.contains_key(path) {
            let file = ASSETS.get_file(path)?;
            let key = JobKey::Decode(path.to_owned());
            let source = if motion.queue.is_some() {
                // A previously hidden cover may enter the viewport mid-drag.
                // Keep its first upload GPU-compatible before handing it to
                // the UI, even on adapters with a 2048px texture limit.
                let limit = motion.ctx.input(|i| i.max_texture_side).max(1);
                motion.process(key, move || {
                    let source = decode(file.contents(), 4096)?;
                    let largest = source.width().max(source.height());
                    if largest <= limit {
                        return Some(source);
                    }
                    let divisor = largest.div_ceil(limit).next_power_of_two();
                    let target = scaled_size(source.size, 1.0 / divisor as f32);
                    Some(resample(&source, target, true))
                })?
            } else {
                decode(file.contents(), 4096)?
            };
            bundled.insert(path.to_owned(), Picture::new(source));
        }
        bundled.get_mut(path)
    }

    pub fn flag(&mut self, ui: &Ui, code: &str, area: Rect) -> bool {
        if code.len() != 2
            || !code.bytes().all(|c| c.is_ascii_alphabetic())
            || !ui.is_rect_visible(area)
        {
            return false;
        }
        let path = format!("flags/{}.png", code.to_ascii_lowercase());
        let Some(flag) = Self::embedded(&mut self.bundled, &mut self.motion, &path) else {
            return false;
        };
        // Preserve the flag's own aspect ratio, including square and non-rectangular designs.
        flag.paint(&mut self.motion, ui, area, 3., false);
        true
    }

    pub fn image(&mut self, ui: &Ui, path: &str, r: Rect, radius: f32) -> bool {
        if !r.is_positive() || !ui.is_rect_visible(r) {
            return false;
        }
        let Some(picture) = Self::embedded(&mut self.bundled, &mut self.motion, path) else {
            return false;
        };
        picture.paint(&mut self.motion, ui, r, radius, true);
        true
    }

    pub fn cover(&mut self, ui: &Ui, cover: &crate::covers::Cover, r: Rect, radius: f32) -> bool {
        use crate::covers::{Cover, SIDE};
        if !r.is_positive() || !ui.is_rect_visible(r) {
            return false;
        }
        let (key, jpeg) = match cover {
            Cover::Plain => return false,
            Cover::Preset(path) => return self.image(ui, path, r, radius),
            Cover::Photo { key, jpeg } => (key, jpeg),
        };
        // Key by thumbnail content so an edited folder never shows the old picture.
        if self.covers.len() >= 64 && !self.covers.contains_key(key) {
            if let Some(oldest) = self
                .covers
                .iter()
                .min_by_key(|(_, entry)| entry.0)
                .map(|(id, _)| *id)
            {
                self.covers.remove(&oldest);
            }
        }
        let (frame, image) = self
            .covers
            .entry(*key)
            .or_insert_with(|| (0, decode(jpeg, SIDE).map(Picture::new)));
        *frame = self.motion.frame;
        let Some(picture) = image else { return false };
        picture.paint(&mut self.motion, ui, r, radius, true);
        true
    }

    pub fn logo(&mut self, ui: &Ui, s: &Station, r: Rect, radius: f32) -> bool {
        if !r.is_positive() || !ui.is_rect_visible(r) {
            return false;
        }
        if let Some(path) = s
            .local_logo
            .strip_prefix("assets/")
            .filter(|p| p.starts_with("logos/"))
        {
            if let Some(picture) = Self::embedded(&mut self.bundled, &mut self.motion, path) {
                picture.paint(&mut self.motion, ui, r, radius, false);
                return true;
            }
            // A local image waiting for the resize worker should not also
            // trigger a duplicate network request.
            if self
                .motion
                .pending
                .contains_key(&JobKey::Decode(path.to_owned()))
                || (self.motion.until.is_some() && ASSETS.get_file(path).is_some())
            {
                return false;
            }
        }
        if let Some(picture) = self
            .remote
            .as_mut()
            .and_then(|remote| remote.picture(&s.logo))
        {
            picture.paint(&mut self.motion, ui, r, radius, false);
            return true;
        }
        false
    }
}

// Fill artwork frames with a centered crop. Logos keep the full image and aspect ratio.
fn placement(size: egui::Vec2, target: Rect, cover: bool) -> (Rect, Rect) {
    let sx = target.width() / size.x;
    let sy = target.height() / size.y;
    if cover {
        let scale = sx.max(sy);
        let uv = Rect::from_center_size(pos2(0.5, 0.5), vec2(sx / scale, sy / scale));
        (target, uv)
    } else {
        let frame = Rect::from_center_size(target.center(), size * sx.min(sy));
        (frame, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backgrounds_crop_from_the_center_and_logos_are_not_distorted() {
        let target = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 100.0));
        let size = vec2(200.0, 100.0);
        let (frame, uv) = placement(size, target, true);
        assert_eq!(frame, target);
        assert_eq!(uv.min, pos2(0.25, 0.0));
        assert_eq!(uv.max, pos2(0.75, 1.0));
        let (frame, uv) = placement(size, target, false);
        assert_eq!(frame.center(), target.center());
        assert_eq!(frame.size(), vec2(100.0, 50.0));
        assert_eq!(uv.size(), vec2(1.0, 1.0));
    }

    #[test]
    fn logo_filters_in_linear_light_without_transparent_color_bleed() {
        let src = ColorImage::from_rgba_unmultiplied([2, 1], &[255, 0, 0, 255, 0, 0, 255, 0]);
        let pixel = resize_logo(&src, [1, 1]).pixels[0];
        assert!((126..=129).contains(&pixel.a()));
        assert!((185..=190).contains(&pixel.r()));
        assert_eq!((pixel.g(), pixel.b()), (0, 0));
    }

    #[test]
    fn ico_prefers_resolution_over_a_lower_resolution_depth_hint() {
        let mut bytes = ASSETS.get_file("icon.ico").unwrap().contents().to_vec();
        let count = u16::from_le_bytes([bytes[4], bytes[5]]) as usize;
        for entry in bytes[6..6 + count * 16].as_chunks_mut::<16>().0 {
            if entry[0] == 0 && entry[1] == 0 {
                entry[6..8].fill(0);
            }
        }
        let icon = decode(&bytes, ICON_SIDE).unwrap();
        assert_eq!(icon.size, [256, 256]);
    }

    #[test]
    fn logo_cache_tracks_real_pixels_and_keeps_only_recent_sizes() {
        let ctx = Context::default();
        let mut input = egui::RawInput::default();
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(2.0);
        let mut motion = Motion::new(&ctx);
        let mut logo = Picture::new(ColorImage::new([128, 64], egui::Color32::WHITE));
        let _ = ctx.run(input, |_| {
            let rect = |width| Rect::from_min_size(pos2(0., 0.), vec2(width, width * 0.5));
            let handle = logo.texture(&mut motion, rect(48.), false);
            assert_eq!(handle.size(), [96, 48]);
            assert_eq!(
                handle.id(),
                logo.texture(&mut motion, rect(48.), false).id()
            );
            for width in [24., 32., 40., 52., 128.] {
                let _ = logo.texture(&mut motion, rect(width), false);
            }
            assert_eq!(logo.variants.len(), SIZES_PER_IMAGE);
            assert_eq!(logo.variants.last().unwrap().size(), [128, 64]);
            assert_eq!(logo.texture(&mut motion, rect(16.), true).size(), [32, 16]);
        });
    }

    #[test]
    fn dragging_reuses_uploaded_textures_then_refines_only_the_final_size() {
        let ctx = Context::default();
        let mut art = Art::new(&ctx, false);
        let mut logo = Picture::new(ColorImage::new([160, 160], egui::Color32::WHITE));
        let mut cover = Picture::new(ColorImage::new([240, 80], egui::Color32::WHITE));
        let start = Instant::now();
        let mut draw = |offset: u32, ms: u64, dragging: bool| {
            let d = offset as f32;
            let mut sizes = [[0, 0]; 2];
            let out = ctx.run(Default::default(), |_| {
                assert_eq!(
                    art.begin_frame(vec2(900. + d, 600.), start + Duration::from_millis(ms)),
                    dragging
                );
                let a = Rect::from_min_size(egui::Pos2::ZERO, vec2(48. + d, 48. + d));
                let b = Rect::from_min_size(egui::Pos2::ZERO, vec2(70. + d * 2., 32.));
                sizes[0] = logo.texture(&mut art.motion, a, false).size();
                sizes[1] = cover.texture(&mut art.motion, b, true).size();
            });
            let uploads = out
                .textures_delta
                .set
                .iter()
                .filter(|(_, delta)| matches!(&delta.image, egui::ImageData::Color(_)))
                .count();
            (sizes, uploads)
        };
        let initial = [[48, 48], [120, 40]];
        assert_eq!(draw(0, 0, false), (initial, 2));
        let mut ms = 0;
        for offset in (1..=64).chain((20..64).rev()).chain(21..=64) {
            ms += 8;
            assert_eq!(draw(offset, ms, true), (initial, 0));
        }
        assert_eq!(draw(64, ms + 139, true), (initial, 0));
        // Reversing direction again cancels any in-flight refinement of the old width.
        let (_, uploads) = draw(64, ms + 140, false);
        assert!(uploads <= 1);
        assert_eq!(draw(63, ms + 148, true).1, 0);
        let wait_start = Instant::now();
        let mut total = 0;
        loop {
            let (sizes, uploads) = draw(63, ms + 288, false);
            total += uploads;
            assert!(uploads <= 1 && total <= 2);
            if sizes == [[111, 111], [240, 80]] {
                break;
            }
            assert!(
                wait_start.elapsed() < Duration::from_secs(5),
                "resize did not finish"
            );
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(draw(63, ms + 300, false).1, 0);
    }

    #[test]
    fn bundled_catalog_and_artwork_are_complete() {
        let stations: Vec<Station> =
            serde_json::from_slice(include_bytes!("../assets/stations.json")).unwrap();
        assert!(!stations.is_empty());
        let mut ids = HashSet::new();
        let mut urls = HashSet::new();
        let mut logos = HashSet::new();
        let check = |path: &str| {
            let file = ASSETS
                .get_file(path)
                .unwrap_or_else(|| panic!("missing {path}"));
            assert!(decode(file.contents(), 4096).is_some(), "unreadable {path}");
        };
        for s in &stations {
            assert!(
                !s.id.is_empty() && ids.insert(&s.id),
                "station ID: {}",
                s.id
            );
            assert!(!s.name.trim().is_empty(), "unnamed station {}", s.id);
            let url = web_url(&s.url).expect("invalid station URL");
            assert!(urls.insert(url), "duplicate stream: {}", s.id);
            if !s.local_logo.is_empty() && logos.insert(&s.local_logo) {
                assert!(s.local_logo.starts_with("assets/logos/"));
                check(s.local_logo.strip_prefix("assets/").unwrap());
            }
        }
        let mut tags = HashSet::new();
        let mut images = HashSet::new();
        for (tag, _, name) in crate::feed::GENRES {
            assert!(tags.insert(tag), "duplicate genre: {tag}");
            assert!(
                stations.iter().any(|s| s.tags.iter().any(|t| t == tag)),
                "empty genre: {tag}"
            );
            if images.insert(name) {
                check(&format!("genre_{name}.jpg"));
            }
        }
        let flags = ASSETS.get_dir("flags").unwrap();
        assert_eq!(flags.files().count(), 250);
        for file in flags.files() {
            check(file.path().to_str().unwrap());
        }
        for station in stations.iter().filter(|s| !s.code.is_empty()) {
            let code = station.code.to_ascii_lowercase();
            assert!(
                ASSETS.get_file(format!("flags/{code}.png")).is_some(),
                "missing flag: {code}"
            );
        }
        for name in ["icon", "wave", "north", "city", "ether"] {
            check(&format!("{name}.png"));
        }
    }

    #[test]
    fn offline_mode_loads_bundled_artwork_without_any_workers() {
        let ctx = Context::default();
        let mut art = Art::new(&ctx, false);
        let station: Station =
            serde_json::from_str::<Vec<Station>>(include_str!("../assets/stations.json"))
                .unwrap()
                .remove(0);
        assert!(art.remote.is_none());
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let r = Rect::from_min_size(ui.max_rect().min, vec2(96.0, 96.0));
                assert!(art.image(ui, "genre_jazz.jpg", r, 8.0));
                assert!(art.logo(ui, &station, r, 6.0));
                assert!(!art.image(ui, "missing.png", r, 8.0));
                let unknown = Station {
                    logo: "https://example.org/station.png".into(),
                    ..Default::default()
                };
                assert!(!art.logo(ui, &unknown, r, 6.0));
            });
        });
        assert_eq!(art.bundled.len(), 2);
        assert!(decode(b"not an image", ICON_SIDE).is_none());
    }
}
