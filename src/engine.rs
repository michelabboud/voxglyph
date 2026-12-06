//! High-level embeddable [`VoxGlyphEngine`] facade for downstream Rust applications.
//!
//! Supports all 10 classic characters, all 25 anime characters, named character groups,
//! Rust [`CharacterPlugin`] extensions, and zero-code JSON character plugins.

use std::path::Path;
use std::sync::Arc;

use anyhow::Result;

use crate::render::canvas::{encode_frame, encode_lines, encode_plain_ascii};
use crate::render::{Camera, FrameBuffer, RaymarchConfig, RenderMode, render_scene_into};
use crate::sdf::characters::{AvatarRig, CharacterKind, ExpressionKind};
use crate::sdf::material::PaletteKind;
use crate::sdf::plugin::{CharacterPlugin, CharacterRegistry};
use crate::sdf::scene::{MorphTimeline, PluginHeadScene, PluginMorphScene, PluginMorphTimeline};

#[cfg(feature = "audio")]
use crate::audio::lipsync::LipSyncTrack;

/// Ergonomic builder for [`VoxGlyphEngine`].
#[derive(Debug, Clone)]
pub struct VoxGlyphBuilder {
    character_id: String,
    group: Option<String>,
    palette: Option<PaletteKind>,
    mode: RenderMode,
    expression: ExpressionKind,
    camera: Camera,
    config: RaymarchConfig,
    morph: bool,
    truecolor: bool,
    idle_enabled: bool,
    registry: Option<CharacterRegistry>,
}

impl Default for VoxGlyphBuilder {
    fn default() -> Self {
        Self {
            character_id: "human".to_string(),
            group: None,
            palette: None,
            mode: RenderMode::HalfBlock,
            expression: ExpressionKind::Neutral,
            camera: Camera::default(),
            config: RaymarchConfig::default(),
            morph: false,
            truecolor: true,
            idle_enabled: true,
            registry: None,
        }
    }
}

impl VoxGlyphBuilder {
    /// Select one of the 10 classic [`CharacterKind`] archetypes.
    pub fn character(mut self, character: CharacterKind) -> Self {
        self.character_id = character.name().to_string();
        self
    }

    /// Select any character by string ID (classic, anime, Rust plugin, or JSON plugin).
    pub fn character_id(mut self, id: impl Into<String>) -> Self {
        self.character_id = id.into();
        self
    }

    /// Restrict liquid morphing / cycling to a named character group (e.g. `"anime"`, `"classic"`).
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Provide a pre-configured [`CharacterRegistry`] with custom plugins or groups.
    pub fn registry(mut self, registry: CharacterRegistry) -> Self {
        self.registry = Some(registry);
        self
    }

    /// Explicitly override the color palette (disables per-character anime/plugin color overrides).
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
        let registry = self
            .registry
            .unwrap_or_else(CharacterRegistry::with_builtins);
        let active_plugin = registry
            .get(&self.character_id)
            .or_else(|| registry.all().into_iter().next())
            .expect("CharacterRegistry must contain at least one character");

        let character_id = active_plugin.id().to_string();
        let classic_kind = CharacterKind::from_name(&character_id).unwrap_or(CharacterKind::Human);
        let use_plugin_colors = self.palette.is_none();
        let palette = self
            .palette
            .unwrap_or_else(|| active_plugin.default_palette());

        let mut rig = AvatarRig::new();
        rig.idle_enabled = self.idle_enabled;
        rig.set_expression_instant(self.expression);

        let group_chars = match self.group.as_deref() {
            Some(g) => {
                let list = registry.characters_in_group(g);
                if list.is_empty() {
                    registry.all()
                } else {
                    list
                }
            }
            None => registry.all(),
        };
        let plugin_morph_timeline =
            PluginMorphTimeline::new(group_chars, Some(&character_id), 2.2, 1.6);

        VoxGlyphEngine {
            character: classic_kind,
            character_id,
            active_group: self.group,
            palette,
            use_plugin_colors,
            mode: self.mode,
            camera: self.camera,
            config: self.config,
            morph: self.morph,
            truecolor: self.truecolor,
            rig,
            morph_timeline: MorphTimeline::new(classic_kind, 2.2, 1.6),
            plugin_morph_timeline,
            registry,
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
#[derive(Debug, Clone)]
pub struct VoxGlyphEngine {
    pub character: CharacterKind,
    pub character_id: String,
    pub active_group: Option<String>,
    pub palette: PaletteKind,
    pub use_plugin_colors: bool,
    pub mode: RenderMode,
    pub camera: Camera,
    pub config: RaymarchConfig,
    pub morph: bool,
    pub truecolor: bool,
    pub rig: AvatarRig,
    pub morph_timeline: MorphTimeline,
    pub plugin_morph_timeline: PluginMorphTimeline,
    registry: CharacterRegistry,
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
    pub fn builder() -> VoxGlyphBuilder {
        VoxGlyphBuilder::default()
    }

    pub fn new(character: CharacterKind) -> Self {
        Self::builder().character(character).build()
    }

    /// Access the underlying [`CharacterRegistry`].
    pub fn registry(&self) -> &CharacterRegistry {
        &self.registry
    }

    /// Mutably access the [`CharacterRegistry`] to register plugins or manage groups.
    pub fn registry_mut(&mut self) -> &mut CharacterRegistry {
        &mut self.registry
    }

    /// Register a custom Rust [`CharacterPlugin`] directly on the engine.
    pub fn register_plugin(&mut self, plugin: Arc<dyn CharacterPlugin>) {
        self.registry.register(plugin);
    }

    /// Load a JSON character plugin file and register its character(s).
    pub fn load_plugin_file(&mut self, path: &Path) -> Result<Vec<String>> {
        self.registry.load_json_file(path)
    }

    /// Load all `*.json` character plugins from a directory.
    pub fn load_plugin_dir(&mut self, dir: &Path) -> Result<Vec<String>> {
        self.registry.load_plugin_dir(dir)
    }

    /// Define a custom named character group (e.g. `"favorites"`).
    pub fn create_group(&mut self, name: impl Into<String>, character_ids: &[&str]) {
        self.registry.create_group(name, character_ids);
    }

    pub fn set_character(&mut self, character: CharacterKind) {
        self.character = character;
        self.character_id = character.name().to_string();
        self.morph = false;
    }

    /// Switch active character by string ID (classic, anime, or plugin). Returns `true` if found.
    pub fn set_character_id(&mut self, id: &str) -> bool {
        let Some(plugin) = self.registry.get(id) else {
            return false;
        };
        self.character_id = plugin.id().to_string();
        if let Some(classic) = CharacterKind::from_name(&self.character_id) {
            self.character = classic;
        }
        if self.use_plugin_colors {
            self.palette = plugin.default_palette();
        }
        self.morph = false;
        true
    }

    /// Set the active character group used for liquid morphing (`"all"`, `"classic"`, `"anime"`, etc.).
    pub fn set_group(&mut self, group: impl Into<String>) {
        let g = group.into();
        let chars = self.registry.characters_in_group(&g);
        if !chars.is_empty() {
            self.plugin_morph_timeline =
                PluginMorphTimeline::new(chars, Some(&self.character_id), 2.2, 1.6);
        }
        self.active_group = Some(g);
    }

    pub fn set_palette(&mut self, palette: PaletteKind) {
        self.palette = palette;
        self.use_plugin_colors = false;
    }

    /// Restore each character's own signature anime/plugin colors.
    pub fn use_character_colors(&mut self) {
        self.use_plugin_colors = true;
        if let Some(plugin) = self.registry.get(&self.character_id) {
            self.palette = plugin.default_palette();
        }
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
            let seq = match self.active_group.as_deref() {
                Some(g) => {
                    let list = self.registry.characters_in_group(g);
                    if list.is_empty() {
                        self.registry.all()
                    } else {
                        list
                    }
                }
                None => self.registry.all(),
            };
            self.plugin_morph_timeline =
                PluginMorphTimeline::new(seq, Some(&self.character_id), 2.2, 1.6);
            self.morph_timeline = MorphTimeline::new(self.character, 2.2, 1.6);
        }
        self.morph = enabled;
    }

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

    #[cfg(feature = "audio")]
    pub fn attach_lipsync(&mut self, track: LipSyncTrack) {
        self.lipsync = Some(AttachedLipSync {
            track,
            cursor_secs: 0.0,
        });
    }

    #[cfg(feature = "audio")]
    pub fn seek_lipsync(&mut self, timestamp_secs: f32) {
        if let Some(ls) = self.lipsync.as_mut() {
            ls.cursor_secs = timestamp_secs.max(0.0);
            let pose = ls.track.sample(ls.cursor_secs);
            self.rig.set_mouth(pose.openness, pose.width, pose.pucker);
        }
    }

    #[cfg(feature = "audio")]
    pub fn clear_lipsync(&mut self) {
        self.lipsync = None;
        self.rig.clear_mouth_override();
    }

    #[cfg(feature = "audio")]
    pub fn is_speaking(&self) -> bool {
        self.lipsync
            .as_ref()
            .is_some_and(|ls| ls.cursor_secs <= ls.track.duration_secs)
    }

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
            self.plugin_morph_timeline.update(dt);
        }
    }

    pub fn render_framebuffer(&mut self, cols: usize, rows: usize) -> &FrameBuffer {
        let (pw, ph) = self.mode.pixel_dims(cols, rows);
        self.render_pixel_grid(pw, ph, self.mode)
    }

    pub fn render_ansi(&mut self, cols: usize, rows: usize) -> String {
        let mode = self.mode;
        let truecolor = self.truecolor;
        let fb = self.render_framebuffer(cols, rows);
        encode_frame(fb, mode, truecolor)
    }

    pub fn render_lines(&mut self, cols: usize, rows: usize) -> Vec<String> {
        let mode = self.mode;
        let truecolor = self.truecolor;
        let fb = self.render_framebuffer(cols, rows);
        encode_lines(fb, mode, truecolor)
    }

    pub fn render_plain_ascii(&mut self, cols: usize, rows: usize) -> String {
        let fb = self.render_pixel_grid(cols.max(4), rows.max(4), RenderMode::Ascii);
        encode_plain_ascii(fb)
    }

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

        if self.morph
            && let Some((a, b, alpha)) = self.plugin_morph_timeline.current_pair()
        {
            let scene = PluginMorphScene::new(a, b, alpha, &self.rig, self.use_plugin_colors);
            render_scene_into(
                &scene,
                &mut self.fb,
                mode,
                &self.camera,
                self.palette,
                &self.config,
            );
            return &self.fb;
        }

        if let Some(plugin) = self.registry.get(&self.character_id) {
            let scene = PluginHeadScene::new(plugin, &self.rig, self.use_plugin_colors);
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
