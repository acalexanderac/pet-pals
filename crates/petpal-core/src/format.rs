use std::collections::HashMap;
use std::io::Cursor;

use serde::{Deserialize, Serialize};

use crate::types::{ActionKind, LoopMode, PersonalityPreset};

pub const MAX_BUNDLE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;
pub const MAX_ATLAS_DIM: u32 = 512;
pub const MAX_CELL_DIM: u32 = 128;
pub const MAX_FRAMES: usize = 64;

#[derive(Debug)]
pub enum FormatError {
    TooLarge(&'static str),
    InvalidContainer(&'static str),
    UnsupportedVersion(u32),
    InvalidManifest(String),
    InvalidPng(String),
    MissingEntry(&'static str),
}

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FormatError::TooLarge(s) => write!(f, "petpal resource exceeds limit: {s}"),
            FormatError::InvalidContainer(s) => write!(f, "invalid petpal container: {s}"),
            FormatError::UnsupportedVersion(v) => write!(f, "unsupported petpal version: {v}"),
            FormatError::InvalidManifest(s) => write!(f, "invalid manifest: {s}"),
            FormatError::InvalidPng(s) => write!(f, "invalid png: {s}"),
            FormatError::MissingEntry(s) => write!(f, "missing entry: {s}"),
        }
    }
}

impl std::error::Error for FormatError {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    pub sprite: SpriteSpec,
    #[serde(default)]
    pub anchor: AnchorSpec,
    #[serde(default)]
    pub hitboxes: Vec<HitboxSpec>,
    pub actions: HashMap<String, ActionSpec>,
    #[serde(default)]
    pub personality: PersonalitySpec,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpriteSpec {
    pub atlas: String,
    pub cell: [u32; 2],
    pub columns: u32,
    #[serde(default = "default_facing")]
    pub facing: String,
}

fn default_facing() -> String {
    "right".to_string()
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct AnchorSpec {
    pub foot: [i32; 2],
    pub sink: i32,
}

impl Default for AnchorSpec {
    fn default() -> Self {
        Self {
            foot: [24, 45],
            sink: 2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HitboxSpec {
    pub name: String,
    pub rect: [i32; 4], // x, y, w, h in source cell coords
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FrameDuration {
    Uniform(u32),
    PerFrame(Vec<u32>),
}

impl FrameDuration {
    pub fn ms_for(&self, idx: usize) -> u32 {
        match self {
            FrameDuration::Uniform(ms) => (*ms).clamp(30, 5000),
            FrameDuration::PerFrame(v) => v
                .get(idx)
                .copied()
                .or_else(|| v.last().copied())
                .unwrap_or(150)
                .clamp(30, 5000),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MotionSpec {
    pub speed: f32, // source px / sec
    #[serde(default = "default_true")]
    pub mirror: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionSpec {
    pub frames: Vec<u32>,
    pub ms: FrameDuration,
    #[serde(default)]
    pub r#loop: LoopMode,
    #[serde(default = "default_weight")]
    pub weight: u32,
    #[serde(default)]
    pub motion: Option<MotionSpec>,
    #[serde(default)]
    pub particles: Vec<String>,
}

fn default_weight() -> u32 {
    1
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PersonalitySpec {
    #[serde(default)]
    pub preset: PersonalityPreset,
    #[serde(default = "default_afk_secs")]
    pub afk_sleep_secs: u64,
    #[serde(default = "default_zoomie_chance")]
    pub zoomie_chance: f32,
}

fn default_afk_secs() -> u64 {
    180
}

fn default_zoomie_chance() -> f32 {
    0.22
}

impl Default for PersonalitySpec {
    fn default() -> Self {
        Self {
            preset: PersonalityPreset::Velcro,
            afk_sleep_secs: default_afk_secs(),
            zoomie_chance: default_zoomie_chance(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Atlas {
    pub width: u32,
    pub height: u32,
    /// Premultiplied 0xAARRGGBB (little-endian BGRA bytes, native for Win32 DIB / macOS / X11).
    pub pixels: Vec<u32>,
}

#[derive(Debug, Clone)]
pub struct PetBundle {
    pub manifest: Manifest,
    pub atlas: Atlas,
}

impl PetBundle {
    pub fn action(&self, kind: ActionKind) -> &ActionSpec {
        self.manifest
            .actions
            .get(kind.as_str())
            .or_else(|| self.manifest.actions.get("idle"))
            .expect("validated pet bundle always has idle action")
    }

    pub fn load_bytes(bytes: &[u8]) -> Result<Self, FormatError> {
        if bytes.len() > MAX_BUNDLE_BYTES {
            return Err(FormatError::TooLarge("bundle > 4 MB"));
        }

        // Check if this is a PNG Trading Card with an embedded `pPAL` chunk.
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            let embedded = extract_ppal_chunk(bytes)?;
            return Self::load_zip_bytes(embedded);
        }

        Self::load_zip_bytes(bytes)
    }

    fn load_zip_bytes(bytes: &[u8]) -> Result<Self, FormatError> {
        let entries = parse_stored_zip(bytes)?;
        let manifest_raw = entries
            .get("manifest.json")
            .ok_or(FormatError::MissingEntry("manifest.json"))?;
        if manifest_raw.len() > MAX_MANIFEST_BYTES {
            return Err(FormatError::TooLarge("manifest.json > 64 KB"));
        }
        let manifest: Manifest = serde_json::from_slice(manifest_raw)
            .map_err(|e| FormatError::InvalidManifest(e.to_string()))?;

        validate_manifest(&manifest)?;

        let atlas_raw = entries
            .get(manifest.sprite.atlas.as_str())
            .ok_or(FormatError::MissingEntry("atlas.png"))?;
        let atlas = decode_png_premul(atlas_raw)?;

        // Ensure referenced frames fit inside the decoded atlas.
        let cell_w = manifest.sprite.cell[0];
        let cell_h = manifest.sprite.cell[1];
        let cols = manifest.sprite.columns;
        for (name, act) in &manifest.actions {
            for &idx in &act.frames {
                let cx = (idx % cols) * cell_w;
                let cy = (idx / cols) * cell_h;
                if cx + cell_w > atlas.width || cy + cell_h > atlas.height {
                    return Err(FormatError::InvalidManifest(format!(
                        "action '{name}' frame {idx} out of atlas bounds ({}x{})",
                        atlas.width, atlas.height
                    )));
                }
            }
        }

        Ok(Self { manifest, atlas })
    }
}

fn validate_manifest(m: &Manifest) -> Result<(), FormatError> {
    if m.format != "petpal" {
        return Err(FormatError::InvalidManifest(format!(
            "expected format='petpal', got '{}'",
            m.format
        )));
    }
    if m.version != 1 {
        return Err(FormatError::UnsupportedVersion(m.version));
    }
    let [cw, ch] = m.sprite.cell;
    if cw == 0 || ch == 0 || cw > MAX_CELL_DIM || ch > MAX_CELL_DIM {
        return Err(FormatError::InvalidManifest(format!(
            "invalid cell size {cw}x{ch}"
        )));
    }
    if m.sprite.columns == 0 || m.sprite.columns > 32 {
        return Err(FormatError::InvalidManifest("invalid columns".into()));
    }
    for req in ActionKind::ALL {
        let act = m.actions.get(req.as_str()).ok_or_else(|| {
            FormatError::InvalidManifest(format!("missing required action '{}'", req.as_str()))
        })?;
        if act.frames.is_empty() || act.frames.len() > MAX_FRAMES {
            return Err(FormatError::InvalidManifest(format!(
                "action '{}' invalid frame count {}",
                req.as_str(),
                act.frames.len()
            )));
        }
    }
    Ok(())
}

/// Premultiply straight RGBA8 to little-endian 0xAARRGGBB (BGRA in memory).
#[inline]
pub fn premul_rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    if a == 0 {
        return 0;
    }
    if a == 255 {
        return (255u32 << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
    }
    let aa = a as u32;
    let pr = ((r as u32 * aa + 127) / 255) & 0xFF;
    let pg = ((g as u32 * aa + 127) / 255) & 0xFF;
    let pb = ((b as u32 * aa + 127) / 255) & 0xFF;
    (aa << 24) | (pr << 16) | (pg << 8) | pb
}

/// Inspect PNG IHDR dimensions BEFORE allocating any pixel buffer, then decode to premul 0xAARRGGBB.
pub fn decode_png_premul(raw: &[u8]) -> Result<Atlas, FormatError> {
    if raw.len() < 24 || !raw.starts_with(b"\x89PNG\r\n\x1a\n") || &raw[12..16] != b"IHDR" {
        return Err(FormatError::InvalidPng("missing PNG signature/IHDR".into()));
    }
    let ihdr_w = u32::from_be_bytes([raw[16], raw[17], raw[18], raw[19]]);
    let ihdr_h = u32::from_be_bytes([raw[20], raw[21], raw[22], raw[23]]);
    if ihdr_w == 0 || ihdr_h == 0 || ihdr_w > MAX_ATLAS_DIM || ihdr_h > MAX_ATLAS_DIM {
        return Err(FormatError::TooLarge("atlas dimensions exceed 512x512"));
    }

    let mut limits = png::Limits::default();
    limits.bytes = 2 * 1024 * 1024;
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(raw), limits);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| FormatError::InvalidPng(e.to_string()))?;

    let info = reader.info();
    if info.width > MAX_ATLAS_DIM || info.height > MAX_ATLAS_DIM {
        return Err(FormatError::TooLarge("atlas dimensions exceed 512x512"));
    }

    let buf_size = reader
        .output_buffer_size()
        .ok_or(FormatError::TooLarge("PNG output buffer overflow"))?;
    let mut buf = vec![0u8; buf_size];
    let out = reader
        .next_frame(&mut buf)
        .map_err(|e| FormatError::InvalidPng(e.to_string()))?;
    let data = &buf[..out.buffer_size()];

    let px_count = (out.width as usize) * (out.height as usize);
    let mut pixels = Vec::with_capacity(px_count);

    match out.color_type {
        png::ColorType::Rgba => {
            for chunk in data.chunks_exact(4) {
                pixels.push(premul_rgba(chunk[0], chunk[1], chunk[2], chunk[3]));
            }
        }
        png::ColorType::Rgb => {
            for chunk in data.chunks_exact(3) {
                pixels.push(premul_rgba(chunk[0], chunk[1], chunk[2], 255));
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for chunk in data.chunks_exact(2) {
                pixels.push(premul_rgba(chunk[0], chunk[0], chunk[0], chunk[1]));
            }
        }
        png::ColorType::Grayscale => {
            for &g in data {
                pixels.push(premul_rgba(g, g, g, 255));
            }
        }
        other => {
            return Err(FormatError::InvalidPng(format!(
                "unsupported color type: {other:?}"
            )));
        }
    }

    Ok(Atlas {
        width: out.width,
        height: out.height,
        pixels,
    })
}

/// Extract the embedded `.petpal` ZIP bytes from a PNG Trading Card's `pPAL` chunk.
pub fn extract_ppal_chunk(png_bytes: &[u8]) -> Result<&[u8], FormatError> {
    if png_bytes.len() < 8 || !png_bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(FormatError::InvalidContainer("not a PNG"));
    }
    let mut off = 8usize;
    while off + 12 <= png_bytes.len() {
        let len = u32::from_be_bytes([
            png_bytes[off],
            png_bytes[off + 1],
            png_bytes[off + 2],
            png_bytes[off + 3],
        ]) as usize;
        let ctype = &png_bytes[off + 4..off + 8];
        let data_start = off + 8;
        let data_end = data_start
            .checked_add(len)
            .ok_or(FormatError::InvalidContainer("PNG chunk overflow"))?;
        let next_off = data_end
            .checked_add(4)
            .ok_or(FormatError::InvalidContainer("PNG CRC overflow"))?;
        if next_off > png_bytes.len() {
            return Err(FormatError::InvalidContainer("truncated PNG chunk"));
        }
        if ctype == b"pPAL" {
            return Ok(&png_bytes[data_start..data_end]);
        }
        if ctype == b"IEND" {
            break;
        }
        off = next_off;
    }
    Err(FormatError::MissingEntry("pPAL chunk in PNG"))
}

/// Minimal, zero-dependency stored-only ZIP parser (no deflate bombs, no disk extraction).
pub fn parse_stored_zip(bytes: &[u8]) -> Result<HashMap<&str, &[u8]>, FormatError> {
    if bytes.len() < 22 {
        return Err(FormatError::InvalidContainer("file too small for ZIP"));
    }

    // Locate End of Central Directory (0x06054b50) within last 65557 bytes.
    let min_eocd = bytes.len().saturating_sub(22 + 65535);
    let mut eocd_off = None;
    let mut i = bytes.len() - 22;
    loop {
        if &bytes[i..i + 4] == b"PK\x05\x06" {
            eocd_off = Some(i);
            break;
        }
        if i == min_eocd {
            break;
        }
        i -= 1;
    }
    let eocd = eocd_off.ok_or(FormatError::InvalidContainer("missing ZIP EOCD"))?;

    let entry_count = u16::from_le_bytes([bytes[eocd + 10], bytes[eocd + 11]]) as usize;
    let cd_size = u32::from_le_bytes([
        bytes[eocd + 12],
        bytes[eocd + 13],
        bytes[eocd + 14],
        bytes[eocd + 15],
    ]) as usize;
    let cd_off = u32::from_le_bytes([
        bytes[eocd + 16],
        bytes[eocd + 17],
        bytes[eocd + 18],
        bytes[eocd + 19],
    ]) as usize;

    if entry_count > 64 || cd_off.checked_add(cd_size).map_or(true, |end| end > bytes.len()) {
        return Err(FormatError::InvalidContainer("invalid ZIP central directory"));
    }

    let mut out = HashMap::with_capacity(entry_count);
    let mut pos = cd_off;
    for _ in 0..entry_count {
        if pos + 46 > cd_off + cd_size || &bytes[pos..pos + 4] != b"PK\x01\x02" {
            return Err(FormatError::InvalidContainer("bad central directory header"));
        }
        let method = u16::from_le_bytes([bytes[pos + 10], bytes[pos + 11]]);
        if method != 0 {
            return Err(FormatError::InvalidContainer(
                "only STORED (uncompressed) ZIP entries are allowed in .petpal v1",
            ));
        }
        let comp_size = u32::from_le_bytes([
            bytes[pos + 20],
            bytes[pos + 21],
            bytes[pos + 22],
            bytes[pos + 23],
        ]) as usize;
        let uncomp_size = u32::from_le_bytes([
            bytes[pos + 24],
            bytes[pos + 25],
            bytes[pos + 26],
            bytes[pos + 27],
        ]) as usize;
        if comp_size != uncomp_size {
            return Err(FormatError::InvalidContainer("mismatched STORED entry sizes"));
        }
        let name_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
        let lfh_off = u32::from_le_bytes([
            bytes[pos + 42],
            bytes[pos + 43],
            bytes[pos + 44],
            bytes[pos + 45],
        ]) as usize;

        let name_end = pos
            .checked_add(46)
            .and_then(|v| v.checked_add(name_len))
            .ok_or(FormatError::InvalidContainer("CD entry overflow"))?;
        let next_cd = name_end
            .checked_add(extra_len)
            .and_then(|v| v.checked_add(comment_len))
            .ok_or(FormatError::InvalidContainer("CD entry overflow"))?;
        if next_cd > cd_off + cd_size {
            return Err(FormatError::InvalidContainer("truncated CD entry"));
        }
        let name = std::str::from_utf8(&bytes[pos + 46..name_end])
            .map_err(|_| FormatError::InvalidContainer("non-UTF8 entry name"))?;
        if name.is_empty()
            || name.contains("..")
            || name.starts_with('/')
            || name.starts_with('\\')
            || name.contains(':')
        {
            return Err(FormatError::InvalidContainer("unsafe ZIP entry name"));
        }
        pos = next_cd;

        // Read local file header to find exact payload slice.
        let lfh_hdr_end = lfh_off
            .checked_add(30)
            .ok_or(FormatError::InvalidContainer("LFH offset overflow"))?;
        if lfh_hdr_end > bytes.len() || &bytes[lfh_off..lfh_off + 4] != b"PK\x03\x04" {
            return Err(FormatError::InvalidContainer("bad local file header"));
        }
        let lfh_name_len = u16::from_le_bytes([bytes[lfh_off + 26], bytes[lfh_off + 27]]) as usize;
        let lfh_extra_len = u16::from_le_bytes([bytes[lfh_off + 28], bytes[lfh_off + 29]]) as usize;
        let data_start = lfh_hdr_end
            .checked_add(lfh_name_len)
            .and_then(|v| v.checked_add(lfh_extra_len))
            .ok_or(FormatError::InvalidContainer("entry data offset overflow"))?;
        let data_end = data_start
            .checked_add(comp_size)
            .ok_or(FormatError::InvalidContainer("entry data overflow"))?;
        if data_end > bytes.len() {
            return Err(FormatError::InvalidContainer("truncated entry data"));
        }

        out.insert(name, &bytes[data_start..data_end]);
    }

    Ok(out)
}

/// Minimal stored-only ZIP writer (useful for tests & exporting `.petpal` bundles).
pub fn write_stored_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut cd = Vec::new();

    for &(name, data) in entries {
        let lfh_off = buf.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        let name_bytes = name.as_bytes();
        let name_len = name_bytes.len() as u16;

        // Local file header
        buf.extend_from_slice(b"PK\x03\x04");
        buf.extend_from_slice(&20u16.to_le_bytes()); // version
        buf.extend_from_slice(&0u16.to_le_bytes()); // flags
        buf.extend_from_slice(&0u16.to_le_bytes()); // method = STORE
        buf.extend_from_slice(&0u16.to_le_bytes()); // time
        buf.extend_from_slice(&0u16.to_le_bytes()); // date
        buf.extend_from_slice(&crc.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
        buf.extend_from_slice(&size.to_le_bytes());
        buf.extend_from_slice(&name_len.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes()); // extra len
        buf.extend_from_slice(name_bytes);
        buf.extend_from_slice(data);

        // Central directory header
        cd.extend_from_slice(b"PK\x01\x02");
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&crc.to_le_bytes());
        cd.extend_from_slice(&size.to_le_bytes());
        cd.extend_from_slice(&size.to_le_bytes());
        cd.extend_from_slice(&name_len.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(&lfh_off.to_le_bytes());
        cd.extend_from_slice(name_bytes);
    }

    let cd_off = buf.len() as u32;
    let cd_size = cd.len() as u32;
    let count = entries.len() as u16;
    buf.extend_from_slice(&cd);

    // EOCD
    buf.extend_from_slice(b"PK\x05\x06");
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&count.to_le_bytes());
    buf.extend_from_slice(&count.to_le_bytes());
    buf.extend_from_slice(&cd_size.to_le_bytes());
    buf.extend_from_slice(&cd_off.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());

    buf
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}
