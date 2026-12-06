//! High-level embeddable [`VoxGlyphEngine`] facade for downstream Rust applications.
//!
//! Designed so any terminal app, TUI (`ratatui`), GUI (`egui`/`iced`), game (`bevy`/`wgpu`),
//! AI voice agent, or web backend can drive a 3D SDF talking avatar in a few lines of Rust.

use crate::render::canvas::{encode_frame, encode_lines, encode_plain_ascii};
use crate::render::{Camera, FrameBuffer, RaymarchConfig, RenderMode, render_scene_into};
use crate::sdf::characters::{AvatarRig, CharacterKind, ExpressionKind};
use crate::sdf::material::PaletteKind;
use crate::sdf::scene::{MorphHeadScene, MorphTimeline, SingleHeadScene};

#[cfg(feature = "audio")]
use crate::audio::lipsync::LipSyncTrack;

/// Ergonomic builder for [`VoxGlyphEngine`].
#[derive(Debug, Clone)]
pub struct VoxGlyphBuilder {
    character: CharacterKind,
    palette: Option<PaletteKind>,
    mode: RenderMode,
    expression: ExpressionKind,
    camera: Camera,
    config: RaymarchConfig,
    morph: bool,
    truecolor: bool,
    idle_enabled: bool,
}

impl Default for VoxGlyphBuilder {
    fn default() -> Self {
        Self {
            character: CharacterKind::Human,
            palette: None,
            mode: RenderMode::HalfBlock,
            expression: ExpressionKind::Neutral,
            camera: Camera::default(),
            config: RaymarchConfig::default(),
            morph: false,
            truecolor: true,
            idle_enabled: true,
        }
    }
}

impl VoxGlyphBuilder {
    pub fn character(mut self, character: CharacterKind) -> Self {
        self.character = character;
        self
    }

    pub fn palette(mut self, palette: PaletteKind) -> Self {
        self.palette = Some(palette);
        self
    }

    pub fn mode(mut self, mode: RenderMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn expression(mut self, expression: ExpressionKind) -> Self {
        self.expression = expression;
        self
    }

    pub fn camera(mut self, camera: Camera) -> Self {
        self.camera = camera;
        self
    }

    pub fn config(mut self, config: RaymarchConfig) -> Self {
        self.config = config;
        self
    }

    pub fn morph(mut self, enabled: bool) -> Self {
        self.morph = enabled;
        self
    }

    pub fn truecolor(mut self, enabled: bool) -> Self {
        self.truecolor = enabled;
        self
    }

    pub fn idle(mut self, enabled: bool) -> Self {
        self.idle_enabled = enabled;
        self
    }

    pub fn build(self) -> VoxGlyphEngine {
        let palette = self
            .palette
            .unwrap_or_else(|| self.character.default_palette());
        let mut rig = AvatarRig::new();
        rig.idle_enabled = self.idle_enabled;
        rig.set_expression_instant(self.expression);

        VoxGlyphEngine {
            character: self.character,
            palette,
            mode: self.mode,
            camera: self.camera,
            config: self.config,
            morph: self.morph,
            truecolor: self.truecolor,
            rig,
            morph_timeline: MorphTimeline::new(self.character, 2.2, 1.6),
            fb: FrameBuffer::new(4, 4),
            #[cfg(feature = "audio")]
            lipsync: None,
        }
    }
}

#[cfg(feature = "audio")]
#[derive(Debug, Clone)]
struct AttachedLipSync {
    track: LipSyncTrack,
    cursor_secs: f32,
}

/// Stateful, zero-allocation-per-frame 3D SDF talking-avatar engine.
///
/// Reuses its internal [`FrameBuffer`] across frames and supports rendering to:
/// - ANSI truecolor strings (`render_ansi`, `render_lines`)
/// - Plain monochrome ASCII (`render_plain_ascii`)
/// - Raw packed RGB24 / RGBA32 pixel buffers (`render_rgb`, `render_rgba`) for GUIs, games, and video
/// - Full [`FrameBuffer`] access (`render_framebuffer`)
#[derive(Debug, Clone)]
pub struct VoxGlyphEngine {
    pub character: CharacterKind,
    pub palette: PaletteKind,
    pub mode: RenderMode,
    pub camera: Camera,
    pub config: RaymarchConfig,
    pub morph: bool,
    pub truecolor: bool,
    pub rig: AvatarRig,
    pub morph_timeline: MorphTimeline,
    fb: FrameBuffer,
    #[cfg(feature = "audio")]
    lipsync: Option<AttachedLipSync>,
}

impl Default for VoxGlyphEngine {
    fn default() -> Self {
        Self::builder().build()
    }
}

impl VoxGlyphEngine {
    /// Create a [`VoxGlyphBuilder`] to configure the engine.
    pub fn builder() -> VoxGlyphBuilder {
        VoxGlyphBuilder::default()
    }

    /// Create an engine with default settings for the given character.
    pub fn new(character: CharacterKind) -> Self {
        Self::builder().character(character).build()
    }

    pub fn set_character(&mut self, character: CharacterKind) {
        self.character = character;
        self.morph = false;
    }

    pub fn set_palette(&mut self, palette: PaletteKind) {
        self.palette = palette;
    }

    pub fn set_mode(&mut self, mode: RenderMode) {
        self.mode = mode;
    }

    pub fn set_expression(&mut self, expression: ExpressionKind) {
        self.rig.set_expression(expression);
    }

    pub fn set_expression_instant(&mut self, expression: ExpressionKind) {
        self.rig.set_expression_instant(expression);
    }

    pub fn set_morph(&mut self, enabled: bool) {
        if enabled && !self.morph {
            self.morph_timeline = MorphTimeline::new(self.character, 2.2, 1.6);
        }
        self.morph = enabled;
    }

    /// Drive mouth shape directly (e.g., from your own audio stream, viseme stream, or mic).
    pub fn set_mouth(&mut self, openness: f32, width: f32, pucker: f32) {
        self.rig.set_mouth(openness, width, pucker);
    }

    pub fn clear_mouth_override(&mut self) {
        self.rig.clear_mouth_override();
    }

    pub fn nudge_tilt(&mut self, dyaw: f32, dpitch: f32) {
        self.rig.nudge_tilt(dyaw, dpitch);
    }

    pub fn reset_tilt(&mut self) {
        self.rig.reset_tilt();
    }

    /// Attach a pre-analyzed [`LipSyncTrack`]; subsequent calls to [`step`](Self::step)
    /// automatically animate the 3D mouth in sync until the track ends.
    #[cfg(feature = "audio")]
    pub fn attach_lipsync(&mut self, track: LipSyncTrack) {
        self.lipsync = Some(AttachedLipSync {
            track,
            cursor_secs: 0.0,
        });
    }

    /// Seek an attached [`LipSyncTrack`] to an exact playback timestamp (in seconds).
    #[cfg(feature = "audio")]
    pub fn seek_lipsync(&mut self, timestamp_secs: f32) {
        if let Some(ls) = self.lipsync.as_mut() {
            ls.cursor_secs = timestamp_secs.max(0.0);
            let pose = ls.track.sample(ls.cursor_secs);
            self.rig.set_mouth(pose.openness, pose.width, pose.pucker);
        }
    }

    /// Detach any active [`LipSyncTrack`] and release mouth override.
    #[cfg(feature = "audio")]
    pub fn clear_lipsync(&mut self) {
        self.lipsync = None;
        self.rig.clear_mouth_override();
    }

    /// Returns `true` if an attached [`LipSyncTrack`] is still actively playing.
    #[cfg(feature = "audio")]
    pub fn is_speaking(&self) -> bool {
        self.lipsync
            .as_ref()
            .is_some_and(|ls| ls.cursor_secs <= ls.track.duration_secs)
    }

    /// Advance animation, breathing, blinks, expression blending, liquid morphing,
    /// and any attached lip-sync track by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.25);

        #[cfg(feature = "audio")]
        if let Some(ls) = self.lipsync.as_mut() {
            ls.cursor_secs += dt;
            if ls.cursor_secs <= ls.track.duration_secs + ls.track.hop_secs {
                let pose = ls.track.sample(ls.cursor_secs);
                self.rig.set_mouth(pose.openness, pose.width, pose.pucker);
            } else {
                self.lipsync = None;
                self.rig.clear_mouth_override();
            }
        }

        self.rig.update(dt);
        if self.morph {
            self.morph_timeline.update(dt);
        }
    }

    /// Render the current avatar pose into the reusable internal [`FrameBuffer`] sized for
    /// a terminal grid of `(cols, rows)` using `self.mode`.
    pub fn render_framebuffer(&mut self, cols: usize, rows: usize) -> &FrameBuffer {
        let (pw, ph) = self.mode.pixel_dims(cols, rows);
        self.render_pixel_grid(pw, ph, self.mode)
    }

    /// Render a single ANSI multi-line terminal frame.
    pub fn render_ansi(&mut self, cols: usize, rows: usize) -> String {
        let mode = self.mode;
        let truecolor = self.truecolor;
        let fb = self.render_framebuffer(cols, rows);
        encode_frame(fb, mode, truecolor)
    }

    /// Render individual ANSI terminal lines (ideal for diff-buffered TUIs such as `ratatui`).
    pub fn render_lines(&mut self, cols: usize, rows: usize) -> Vec<String> {
        let mode = self.mode;
        let truecolor = self.truecolor;
        let fb = self.render_framebuffer(cols, rows);
        encode_lines(fb, mode, truecolor)
    }

    /// Render monochrome plain ASCII (no ANSI escape sequences).
    pub fn render_plain_ascii(&mut self, cols: usize, rows: usize) -> String {
        let fb = self.render_pixel_grid(cols.max(4), rows.max(4), RenderMode::Ascii);
        encode_plain_ascii(fb)
    }

    /// Render a square-pixel raw packed RGB24 buffer (`width * height * 3` bytes).
    ///
    /// Ready to upload directly to GPU textures (`wgpu`, `egui`, `bevy`), encode to PNG/MP4,
    /// or stream over binary WebSockets.
    pub fn render_rgb(&mut self, pixel_width: usize, pixel_height: usize) -> Vec<u8> {
        let fb = self.render_pixel_grid(
            pixel_width.max(4),
            pixel_height.max(4),
            RenderMode::HalfBlock,
        );
        let mut out = Vec::with_capacity(fb.pixels.len() * 3);
        for px in &fb.pixels {
            out.extend_from_slice(&px.rgb);
        }
        out
    }

    /// Render a square-pixel raw packed RGBA32 buffer (`width * height * 4` bytes).
    ///
    /// When `transparent_bg` is `true`, background rays have `alpha = 0` so you can
    /// composite the sculpted 3D avatar directly over games, desktop overlays, or UI panels.
    pub fn render_rgba(
        &mut self,
        pixel_width: usize,
        pixel_height: usize,
        transparent_bg: bool,
    ) -> Vec<u8> {
        let fb = self.render_pixel_grid(
            pixel_width.max(4),
            pixel_height.max(4),
            RenderMode::HalfBlock,
        );
        let mut out = Vec::with_capacity(fb.pixels.len() * 4);
        for px in &fb.pixels {
            let alpha = if transparent_bg && !px.hit { 0 } else { 255 };
            out.push(px.rgb[0]);
            out.push(px.rgb[1]);
            out.push(px.rgb[2]);
            out.push(alpha);
        }
        out
    }

    fn render_pixel_grid(
        &mut self,
        pixel_width: usize,
        pixel_height: usize,
        mode: RenderMode,
    ) -> &FrameBuffer {
        if self.fb.width != pixel_width || self.fb.height != pixel_height {
            self.fb = FrameBuffer::new(pixel_width, pixel_height);
        }

        if self.morph {
            let (a, b, alpha) = self.morph_timeline.current_pair();
            let scene = MorphHeadScene::new(a, b, alpha, &self.rig);
            render_scene_into(
                &scene,
                &mut self.fb,
                mode,
                &self.camera,
                self.palette,
                &self.config,
            );
        } else {
            let scene = SingleHeadScene::new(self.character, &self.rig);
            render_scene_into(
                &scene,
                &mut self.fb,
                mode,
                &self.camera,
                self.palette,
                &self.config,
            );
        }

        &self.fb
    }
}
