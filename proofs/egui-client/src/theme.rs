use egui::{self, Color32, Stroke};
use kattri_settings::{GeneralSettings, ThemePreset};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

static CURRENT_PRESET: AtomicU8 = AtomicU8::new(0);
const NO_CUSTOM_COLOR: u32 = 0x0100_0000;
static CURRENT_CUSTOM_THEME_ENABLED: AtomicBool = AtomicBool::new(false);
static CURRENT_CUSTOM_ACCENT: AtomicU32 = AtomicU32::new(NO_CUSTOM_COLOR);
static CURRENT_CUSTOM_BACKGROUND: AtomicU32 = AtomicU32::new(NO_CUSTOM_COLOR);
static CURRENT_CUSTOM_SURFACE: AtomicU32 = AtomicU32::new(NO_CUSTOM_COLOR);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct CustomTheme {
    enabled: bool,
    accent: Option<[u8; 3]>,
    background: Option<[u8; 3]>,
    surface: Option<[u8; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ThemeCacheKey {
    requested: ThemePreset,
    resolved: ThemePreset,
    reduce_motion: bool,
    custom: CustomTheme,
}

fn pack_color(color: Option<[u8; 3]>) -> u32 {
    color.map_or(NO_CUSTOM_COLOR, |[r, g, b]| {
        (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)
    })
}

fn unpack_color(value: u32) -> Option<[u8; 3]> {
    (value != NO_CUSTOM_COLOR).then_some([
        ((value >> 16) & 0xff) as u8,
        ((value >> 8) & 0xff) as u8,
        (value & 0xff) as u8,
    ])
}

fn current_custom_theme() -> CustomTheme {
    CustomTheme {
        enabled: CURRENT_CUSTOM_THEME_ENABLED.load(Ordering::Relaxed),
        accent: unpack_color(CURRENT_CUSTOM_ACCENT.load(Ordering::Relaxed)),
        background: unpack_color(CURRENT_CUSTOM_BACKGROUND.load(Ordering::Relaxed)),
        surface: unpack_color(CURRENT_CUSTOM_SURFACE.load(Ordering::Relaxed)),
    }
}

fn publish_custom_theme(custom: CustomTheme) {
    CURRENT_CUSTOM_THEME_ENABLED.store(custom.enabled, Ordering::Relaxed);
    CURRENT_CUSTOM_ACCENT.store(pack_color(custom.accent), Ordering::Relaxed);
    CURRENT_CUSTOM_BACKGROUND.store(pack_color(custom.background), Ordering::Relaxed);
    CURRENT_CUSTOM_SURFACE.store(pack_color(custom.surface), Ordering::Relaxed);
}

fn current_preset() -> ThemePreset {
    match CURRENT_PRESET.load(Ordering::Relaxed) {
        1 => ThemePreset::WarmDark,
        2 => ThemePreset::Light,
        _ => ThemePreset::JellyfinDark,
    }
}

/// Set the preset used by the existing shared palette and apply entry points.
pub fn set_current_preset(preset: ThemePreset) {
    let value = match preset {
        ThemePreset::WarmDark => 1,
        ThemePreset::Light => 2,
        ThemePreset::JellyfinDark | ThemePreset::System => 0,
    };
    CURRENT_PRESET.store(value, Ordering::Relaxed);
}

#[cfg(test)]
fn apply(ctx: &egui::Context, reduce_motion: bool) {
    apply_to_context(
        ctx,
        ThemePreset::JellyfinDark,
        reduce_motion,
        CustomTheme::default(),
        false,
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub background: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub focus: Color32,
    pub divider: Color32,
    /// Warning copy that stays legible on this page.
    pub warning: Color32,
    /// Failure copy that stays legible on this page.
    pub danger: Color32,
}

pub const NIGHT_SLATE: Color32 = Color32::from_rgb(0x0A, 0x0A, 0x0C);
pub const PANEL: Color32 = Color32::from_rgb(0x15, 0x15, 0x17);
pub const RAISED: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x2D);
pub const PRIMARY_TEXT: Color32 = Color32::from_rgb(0xF5, 0xF5, 0xF7);
pub const MUTED_TEXT: Color32 = Color32::from_rgb(0xA1, 0xA1, 0xA6);
/// Warning and failure copy on the interface pages.
pub const WARNING_TEXT: Color32 = Color32::from_rgb(0xE8, 0xB9, 0x77);
pub const DANGER_TEXT: Color32 = Color32::from_rgb(0xF0, 0xA0, 0x99);
const SELECTION_BLUE: Color32 = Color32::from_rgb(0x48, 0x48, 0x4C);
const HOVER_FILL: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3E);
/// Fill of text fields, a step above the page so an empty field is still visible.
pub const FIELD: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x22);
/// Hairline border of text fields and quiet controls.
const HAIRLINE: Color32 = Color32::from_rgb(0x33, 0x33, 0x38);

/// Type scale, in points. Body text is 14 pt so long settings pages stay readable from a
/// laptop's viewing distance.
const SMALL_SIZE: f32 = 11.5;
const BODY_SIZE: f32 = 14.0;
const HEADING_SIZE: f32 = 22.0;

pub fn palette() -> Palette {
    palette_for_customization(current_preset(), current_custom_theme())
}

/// The palette the app last applied, for chrome drawn outside the client's own draw pass (the
/// host's status bar and notices), which never sees the app's settings directly.
pub fn active_palette() -> Palette {
    palette_for_customization(current_preset(), current_custom_theme())
}

/// Resolve a preset to the shared semantic palette.
pub fn palette_for(preset: ThemePreset) -> Palette {
    {
        match preset {
            ThemePreset::JellyfinDark | ThemePreset::System => Palette {
                background: NIGHT_SLATE,
                panel: PANEL,
                raised: RAISED,
                text: PRIMARY_TEXT,
                muted: MUTED_TEXT,
                accent: Color32::from_rgb(0xF5, 0xF5, 0xF7),
                focus: Color32::WHITE,
                divider: Color32::from_rgb(0x2C, 0x2C, 0x2F),
                warning: WARNING_TEXT,
                danger: DANGER_TEXT,
            },
            ThemePreset::Light => Palette {
                background: Color32::from_rgb(0xE8, 0xEC, 0xF2),
                panel: Color32::from_rgb(0xF5, 0xF7, 0xFA),
                raised: Color32::from_rgb(0xDC, 0xE2, 0xEC),
                text: Color32::from_rgb(0x13, 0x16, 0x1E),
                muted: Color32::from_rgb(0x4F, 0x58, 0x6B),
                accent: Color32::from_rgb(0xC8, 0x16, 0x1D),
                focus: Color32::from_rgb(0x1E, 0x29, 0x3B),
                divider: Color32::from_rgb(0xC4, 0xCC, 0xD9),
                warning: Color32::from_rgb(0x7A, 0x42, 0x00),
                danger: Color32::from_rgb(0xB9, 0x1C, 0x1C),
            },
            ThemePreset::WarmDark => Palette {
                background: Color32::from_rgb(0x18, 0x12, 0x10),
                panel: Color32::from_rgb(0x27, 0x1B, 0x16),
                raised: Color32::from_rgb(0x3B, 0x29, 0x20),
                text: Color32::from_rgb(0xFF, 0xF3, 0xE5),
                muted: Color32::from_rgb(0xD2, 0xB9, 0xA5),
                accent: Color32::from_rgb(0xFF, 0xB4, 0x5C),
                focus: Color32::from_rgb(0xFF, 0xD1, 0x7A),
                divider: Color32::from_rgb(0x55, 0x3B, 0x2E),
                warning: WARNING_TEXT,
                danger: DANGER_TEXT,
            },
        }
    }
}

/// Resolve optional profile colors without touching the shared active palette. Invalid color
/// combinations fall back safely; high contrast always keeps its fixed accessible palette.
fn palette_for_customization(preset: ThemePreset, custom: CustomTheme) -> Palette {
    let base = palette_for(preset);
    if !custom.enabled {
        return base;
    }

    let mut colors = base;
    let has_surface_override = custom.background.is_some() || custom.surface.is_some();
    if let Some(background) = custom.background {
        colors.background = color(background);
    }
    if let Some(surface) = custom.surface {
        colors.panel = color(surface);
    } else if custom.background.is_some() {
        colors.panel = colors.background;
    }
    if has_surface_override {
        colors.raised = colors.panel;
    }

    let mut surfaces = [colors.background, colors.panel, colors.raised];
    if has_surface_override && !has_neutral_contrast(surfaces, 4.5) {
        if custom.background.is_some() && custom.surface.is_some() {
            // Keep the requested page color when the two selected surfaces cannot share
            // readable foregrounds. The page remains customized and the panel follows it.
            colors.panel = colors.background;
            colors.raised = colors.background;
        } else if let Some(surface) = custom.surface {
            // Keep a lone selected surface effective when it cannot share foregrounds with the
            // preset. In that case it becomes the page and panel surface together.
            colors.background = color(surface);
            colors.panel = colors.background;
            colors.raised = colors.background;
        } else {
            // This branch is defensive: a single custom background is made one surface above.
            colors = base;
        }
        surfaces = [colors.background, colors.panel, colors.raised];
    }

    colors.text = contrast_safe_color(colors.text, &surfaces, 4.5);
    colors.muted = contrast_safe_color(colors.muted, &surfaces, 4.5);
    colors.warning = contrast_safe_color(colors.warning, &surfaces, 4.5);
    colors.danger = contrast_safe_color(colors.danger, &surfaces, 4.5);
    colors.focus = contrast_safe_color(colors.focus, &surfaces, 3.0);
    if let Some(accent) = custom.accent {
        colors.accent = color(accent);
    }
    colors.accent = contrast_safe_color(colors.accent, &surfaces, 4.5);
    colors
}

fn has_neutral_contrast(surfaces: [Color32; 3], minimum: f32) -> bool {
    (0..=255).any(|channel| {
        let neutral = Color32::from_gray(channel);
        surfaces
            .into_iter()
            .all(|surface| contrast_ratio(neutral, surface) >= minimum)
    })
}

fn contrast_safe_color(preferred: Color32, surfaces: &[Color32], minimum: f32) -> Color32 {
    let passes = |color: Color32| {
        surfaces
            .iter()
            .copied()
            .all(|surface| contrast_ratio(color, surface) >= minimum)
    };
    if passes(preferred) {
        return preferred;
    }

    let mut closest: Option<(u32, Color32)> = None;
    for target in [Color32::BLACK, Color32::WHITE] {
        for step in 1..=64 {
            let amount = step as f32 / 64.0;
            let candidate = Color32::from_rgb(
                blend_channel(preferred.r(), target.r(), amount),
                blend_channel(preferred.g(), target.g(), amount),
                blend_channel(preferred.b(), target.b(), amount),
            );
            if passes(candidate) {
                let distance = color_distance(preferred, candidate);
                if closest.is_none_or(|(best, _)| distance < best) {
                    closest = Some((distance, candidate));
                }
                break;
            }
        }
    }
    if let Some((_, color)) = closest {
        return color;
    }

    for channel in 0..=255 {
        let candidate = Color32::from_gray(channel);
        if passes(candidate) {
            let distance = color_distance(preferred, candidate);
            if closest.is_none_or(|(best, _)| distance < best) {
                closest = Some((distance, candidate));
            }
        }
    }
    closest.map_or(preferred, |(_, color)| color)
}

fn blend_channel(from: u8, to: u8, amount: f32) -> u8 {
    (f32::from(from) + (f32::from(to) - f32::from(from)) * amount).round() as u8
}

fn color_distance(left: Color32, right: Color32) -> u32 {
    let square = |a: u8, b: u8| (i32::from(a) - i32::from(b)).unsigned_abs().pow(2);
    square(left.r(), right.r()) + square(left.g(), right.g()) + square(left.b(), right.b())
}

/// Open-licensed interface font.
const UI_FONT: &[u8] = include_bytes!("../../../assets/fonts/Inter.ttf");

/// Install Inter, egui's proportional font, and the monospace fallback used for arrows and
/// geometric shapes (`◌`, `▾`).
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(UI_FONT)),
    );
    let monospace = fonts
        .families
        .get(&egui::FontFamily::Monospace)
        .and_then(|family| family.first().cloned());
    if let Some(proportional) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        proportional.insert(0, "inter".to_owned());
        if let Some(fallback) = monospace
            && !proportional.contains(&fallback)
        {
            proportional.push(fallback);
        }
    }
    install_system_fallback_fonts(&mut fonts);
    ctx.set_fonts(fonts);
}

fn install_system_fallback_fonts(fonts: &mut egui::FontDefinitions) {
    const MAX_FALLBACK_FONT_BYTES: u64 = 24 * 1024 * 1024;
    #[cfg(target_os = "windows")]
    let candidates: &[&str] = &[
        r"C:\Windows\Fonts\tahoma.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\YuGothR.ttc",
    ];
    #[cfg(target_os = "macos")]
    let candidates: &[&str] = &[
        "/System/Library/Fonts/SFArabic.ttf",
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
    ];
    #[cfg(all(unix, not(target_os = "macos")))]
    let candidates: &[&str] = &[
        "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ];
    #[cfg(not(any(target_os = "windows", unix)))]
    let candidates: &[&str] = &[];

    let mut loaded = 0usize;
    for (idx, path) in candidates.iter().enumerate() {
        if loaded >= 2 {
            break;
        }
        let Ok(meta) = std::fs::metadata(path) else {
            continue;
        };
        if meta.len() == 0 || meta.len() > MAX_FALLBACK_FONT_BYTES {
            continue;
        }
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let key = format!("sys_fallback_{idx}");
        fonts.font_data.insert(
            key.clone(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        if let Some(proportional) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            proportional.push(key);
        }
        loaded += 1;
    }
}

/// Apply the active profile's General settings, including its optional theme colors.
pub fn apply_with_general_settings(ctx: &egui::Context, general: &GeneralSettings) {
    apply_with_custom_theme(
        ctx,
        general.theme_preset,
        general.reduce_motion,
        CustomTheme {
            enabled: general.custom_theme_enabled,
            accent: general.custom_accent,
            background: general.custom_background,
            surface: general.custom_surface,
        },
    );
}

fn apply_with_custom_theme(
    ctx: &egui::Context,
    requested: ThemePreset,
    reduce_motion: bool,
    custom: CustomTheme,
) {
    apply_to_context(ctx, requested, reduce_motion, custom, true);
}

fn apply_to_context(
    ctx: &egui::Context,
    requested: ThemePreset,
    reduce_motion: bool,
    custom: CustomTheme,
    publish_active: bool,
) {
    let preset = resolve_preset(requested);
    if publish_active {
        set_current_preset(preset);
        publish_custom_theme(custom);
    }
    // The whole style is rebuilt only when its key changes. The draw loop calls this before each
    // pass, so unchanged colors and accessibility flags must not trigger another style update.
    let applied = egui::Id::unique("kattri-theme-applied");
    let wanted = ThemeCacheKey {
        requested,
        resolved: preset,
        reduce_motion,
        custom,
    };
    if ctx.data(|data| data.get_temp::<ThemeCacheKey>(applied)) == Some(wanted) {
        return;
    }
    ctx.data_mut(|data| data.insert_temp(applied, wanted));
    let colors = palette_for_customization(preset, custom);
    let custom_surfaces =
        custom.enabled && (custom.background.is_some() || custom.surface.is_some());
    let light_mode = preset == ThemePreset::Light;
    ctx.set_theme(if light_mode {
        egui::ThemePreference::Light
    } else {
        egui::ThemePreference::Dark
    });
    ctx.global_style_mut(|style| {
        let hover_fill = if custom_surfaces {
            colors.raised
        } else if preset == ThemePreset::WarmDark {
            Color32::from_rgb(0x4A, 0x35, 0x28)
        } else if light_mode {
            Color32::from_rgb(0xCF, 0xD7, 0xE4)
        } else {
            HOVER_FILL
        };
        let active_fill = if custom_surfaces {
            colors.raised
        } else {
            match preset {
                ThemePreset::WarmDark => Color32::from_rgb(0x4A, 0x35, 0x28),
                ThemePreset::Light => Color32::from_rgb(0xC2, 0xCC, 0xDC),
                ThemePreset::JellyfinDark | ThemePreset::System => SELECTION_BLUE,
            }
        };
        style.visuals = if light_mode {
            egui::Visuals::light()
        } else {
            egui::Visuals::dark()
        };
        style.visuals.panel_fill = colors.background;
        style.visuals.window_fill = if custom_surfaces {
            Color32::from_rgba_unmultiplied(
                colors.panel.r(),
                colors.panel.g(),
                colors.panel.b(),
                242,
            )
        } else if preset == ThemePreset::WarmDark {
            Color32::from_rgba_unmultiplied(0x27, 0x1B, 0x16, 242)
        } else if light_mode {
            Color32::from_rgba_unmultiplied(0xF5, 0xF7, 0xFA, 248)
        } else {
            Color32::from_rgba_unmultiplied(24, 26, 32, 242)
        };
        style.visuals.window_stroke = Stroke::new(
            1.0,
            if light_mode {
                colors.divider
            } else {
                Color32::from_white_alpha(28)
            },
        );
        style.visuals.popup_shadow = egui::epaint::Shadow {
            offset: [0, 8],
            blur: 20,
            spread: 0,
            color: Color32::from_black_alpha(if light_mode { 48 } else { 140 }),
        };
        style.visuals.window_shadow = style.visuals.popup_shadow;
        style.visuals.extreme_bg_color = colors.background;
        style.visuals.text_edit_bg_color = Some(if custom_surfaces {
            colors.panel
        } else if preset == ThemePreset::WarmDark {
            Color32::from_rgb(0x30, 0x22, 0x1B)
        } else if light_mode {
            colors.panel
        } else {
            FIELD
        });
        style.visuals.faint_bg_color = colors.panel;
        // A global text override would mask the dark foreground on blue active controls.
        style.visuals.override_text_color = None;
        style.visuals.selection.bg_fill = active_fill;
        style.visuals.selection.stroke = Stroke::new(1.0, colors.text);
        style.visuals.widgets.noninteractive.bg_fill = colors.panel;
        style.visuals.widgets.noninteractive.weak_bg_fill = colors.panel;
        style.visuals.widgets.noninteractive.fg_stroke.color = colors.text;
        style.visuals.widgets.inactive.bg_fill = colors.raised;
        style.visuals.widgets.inactive.weak_bg_fill = colors.raised;
        style.visuals.widgets.inactive.fg_stroke.color = colors.text;
        // A hairline outlines text fields and checkboxes, which otherwise vanish on the page.
        style.visuals.widgets.inactive.bg_stroke =
            Stroke::new(1.0, if light_mode { colors.divider } else { HAIRLINE });
        style.visuals.widgets.hovered.bg_fill = hover_fill;
        style.visuals.widgets.hovered.weak_bg_fill = hover_fill;
        style.visuals.widgets.hovered.fg_stroke.color = colors.text;
        // egui draws `strong()` text, and the text of a pressed widget, in this foreground, so it
        // must be light. Pressed widgets get a mid-grey fill (a deep blue in high contrast).
        style.visuals.widgets.active.bg_fill = active_fill;
        style.visuals.widgets.active.weak_bg_fill = active_fill;
        style.visuals.widgets.active.fg_stroke.color = colors.text;
        // egui 0.36 resolves keyboard-focused widgets through the active visual state.
        style.visuals.widgets.active.bg_stroke = Stroke::new(2.5, colors.focus);
        style.visuals.widgets.open.bg_fill = hover_fill;
        style.visuals.widgets.open.weak_bg_fill = hover_fill;
        style.visuals.widgets.open.fg_stroke = Stroke::new(1.0, colors.text);
        style.visuals.widgets.open.bg_stroke = Stroke::new(1.0, colors.divider);
        style.visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(10);
        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(10);
        style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(10);
        style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(10);
        style.visuals.widgets.open.corner_radius = egui::CornerRadius::same(10);
        style.visuals.window_corner_radius = egui::CornerRadius::same(18);
        style.visuals.menu_corner_radius = egui::CornerRadius::same(14);
        style.spacing.item_spacing = egui::vec2(14.0, 10.0);
        style.spacing.button_padding = egui::vec2(14.0, 7.0);
        style.spacing.interact_size.y = 30.0;
        // Sliders fill the track up to the handle, as system controls do.
        style.visuals.slider_trailing_fill = true;
        style.spacing.slider_width = 200.0;
        for (text_style, size) in [
            (egui::TextStyle::Small, SMALL_SIZE),
            (egui::TextStyle::Body, BODY_SIZE),
            (egui::TextStyle::Button, BODY_SIZE),
            (egui::TextStyle::Heading, HEADING_SIZE),
        ] {
            if let Some(font) = style.text_styles.get_mut(&text_style) {
                font.size = size;
            }
        }
        style.animation_time = if reduce_motion { 0.0 } else { 0.12 };
    });
}

/// Resolve a saved preset to one of the two dark themes. Light and System are accepted for
/// backward compatibility but never produce a light interface.
fn resolve_preset(preset: ThemePreset) -> ThemePreset {
    match preset {
        ThemePreset::WarmDark => ThemePreset::WarmDark,
        ThemePreset::Light => ThemePreset::Light,
        ThemePreset::JellyfinDark | ThemePreset::System => ThemePreset::JellyfinDark,
    }
}

/// Scale the whole interface to the chosen size. egui repaints only when the factor changes.
#[cfg(any(test, not(target_os = "android")))]
pub fn apply_interface_size(ctx: &egui::Context, size: kattri_settings::InterfaceSize) {
    let factor = size.zoom_factor();
    if (ctx.zoom_factor() - factor).abs() > f32::EPSILON {
        ctx.set_zoom_factor(factor);
    }
}

pub fn color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// WCAG 2.1 contrast ratio, from 1.0 to 21.0.
fn contrast_ratio(foreground: Color32, background: Color32) -> f32 {
    fn luminance(color: Color32) -> f32 {
        let linear = |channel: u8| {
            let channel = f32::from(channel) / 255.0;
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };

        0.2126 * linear(color.r()) + 0.7152 * linear(color.g()) + 0.0722 * linear(color.b())
    }

    let foreground = luminance(foreground);
    let background = luminance(background);
    (foreground.max(background) + 0.05) / (foreground.min(background) + 0.05)
}

/// WCAG 2.1 AA minimum for normal text.
#[cfg(test)]
const AA_TEXT_MIN: f32 = 4.5;

/// WCAG 2.1 AA minimum for a non-text focus indicator.
#[cfg(test)]
const AA_NON_TEXT_MIN: f32 = 3.0;

/// The text and focus pairs of the default (not high-contrast) theme, each with its AA minimum.
#[cfg(test)]
fn default_theme_pairs() -> Vec<(&'static str, Color32, Color32, f32)> {
    let colors = palette_for(ThemePreset::JellyfinDark);
    vec![
        (
            "text on background",
            colors.text,
            colors.background,
            AA_TEXT_MIN,
        ),
        ("text on panel", colors.text, colors.panel, AA_TEXT_MIN),
        ("text on raised", colors.text, colors.raised, AA_TEXT_MIN),
        (
            "muted text on background",
            colors.muted,
            colors.background,
            AA_TEXT_MIN,
        ),
        (
            "muted text on panel",
            colors.muted,
            colors.panel,
            AA_TEXT_MIN,
        ),
        (
            "muted text on raised",
            colors.muted,
            colors.raised,
            AA_TEXT_MIN,
        ),
        (
            "text on hovered control",
            colors.text,
            HOVER_FILL,
            AA_TEXT_MIN,
        ),
        (
            "background on accent (active control)",
            colors.background,
            colors.accent,
            AA_TEXT_MIN,
        ),
        (
            "focus ring on background",
            colors.focus,
            colors.background,
            AA_NON_TEXT_MIN,
        ),
        (
            "focus ring on panel",
            colors.focus,
            colors.panel,
            AA_NON_TEXT_MIN,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_ratio_passes_and_fails_known_pairs() {
        // Black on white is the 21:1 maximum.
        let maximum = contrast_ratio(Color32::BLACK, Color32::WHITE);
        assert!(
            (maximum - 21.0).abs() < 0.01,
            "black on white was {maximum}"
        );

        // #767676 on white is 4.54:1, the lightest grey that passes AA text.
        let passing = contrast_ratio(Color32::from_rgb(0x76, 0x76, 0x76), Color32::WHITE);
        assert!(passing >= AA_TEXT_MIN, "#767676 on white was {passing}");

        // #777777 on white is 4.48:1, just under the AA text minimum.
        let failing = contrast_ratio(Color32::from_rgb(0x77, 0x77, 0x77), Color32::WHITE);
        assert!(failing < AA_TEXT_MIN, "#777777 on white was {failing}");
    }

    #[test]
    fn default_theme_text_and_focus_pairs_meet_wcag_aa() {
        for (name, foreground, background, minimum) in default_theme_pairs() {
            let ratio = contrast_ratio(foreground, background);
            assert!(
                ratio >= minimum,
                "{name}: {ratio:.2}:1 is below the {minimum}:1 minimum"
            );
        }
    }

    #[test]
    fn palette_text_and_focus_keep_contrast_on_each_surface() {
        {
            let colors = palette_for(ThemePreset::JellyfinDark);
            for surface in [colors.background, colors.panel, colors.raised] {
                assert!(contrast_ratio(colors.text, surface) >= 7.0);
                assert!(contrast_ratio(colors.muted, surface) >= 4.5);
                assert!(contrast_ratio(colors.focus, surface) >= 3.0);
            }
            assert!(contrast_ratio(colors.background, colors.accent) >= 4.5);
            assert!(contrast_ratio(colors.text, SELECTION_BLUE) >= 4.5);
        }
    }

    #[test]
    fn palette_uses_apple_tv_surfaces_and_white_focus() {
        {
            let colors = palette_for(ThemePreset::JellyfinDark);
            assert_eq!(colors.background, Color32::from_rgb(0x0A, 0x0A, 0x0C));
            assert_eq!(colors.panel, Color32::from_rgb(0x15, 0x15, 0x17));
            assert_eq!(colors.focus, Color32::WHITE);
        }

        // The theme selects with a near-white accent.
        assert_eq!(
            palette_for(ThemePreset::JellyfinDark).accent,
            Color32::from_rgb(0xF5, 0xF5, 0xF7)
        );
    }

    #[test]
    fn apply_uses_consistent_widget_geometry_and_motion_setting() {
        let ctx = egui::Context::default();
        apply(&ctx, true);
        let style = ctx.style_of(egui::Theme::Dark);

        assert_eq!(style.visuals.override_text_color, None);
        assert_eq!(
            style.visuals.text_color(),
            palette_for(ThemePreset::JellyfinDark).text
        );
        assert!(
            contrast_ratio(
                style.visuals.selection.stroke.color,
                style.visuals.selection.bg_fill
            ) >= AA_TEXT_MIN
        );
        assert!(
            contrast_ratio(
                style.visuals.widgets.active.fg_stroke.color,
                style.visuals.widgets.active.bg_fill,
            ) >= 4.5
        );

        assert_eq!(style.spacing.item_spacing, egui::vec2(14.0, 10.0));
        assert_eq!(style.spacing.button_padding, egui::vec2(14.0, 7.0));
        assert_eq!(
            style.visuals.widgets.inactive.corner_radius,
            egui::CornerRadius::same(10)
        );
        assert_eq!(
            style.visuals.widgets.hovered.corner_radius,
            egui::CornerRadius::same(10)
        );
        assert_eq!(
            style.visuals.widgets.active.corner_radius,
            egui::CornerRadius::same(10)
        );
        assert_eq!(style.animation_time, 0.0);
        assert_eq!(style.visuals.text_edit_bg_color(), FIELD);
        assert_eq!(
            style
                .text_styles
                .get(&egui::TextStyle::Body)
                .map(|f| f.size),
            Some(BODY_SIZE)
        );
    }

    #[test]
    fn the_style_is_rebuilt_only_when_the_flags_change() {
        let ctx = egui::Context::default();
        apply(&ctx, false);

        // A marker the theme would overwrite: the second call with the same flags must leave it
        // alone, which is how the per-frame rebuild is skipped.
        ctx.global_style_mut(|style| style.spacing.item_spacing = egui::vec2(1.0, 1.0));
        apply(&ctx, false);
        assert_eq!(
            ctx.style_of(egui::Theme::Dark).spacing.item_spacing,
            egui::vec2(1.0, 1.0),
            "unchanged flags skip the rebuild"
        );

        // A flag change rebuilds the whole style, marker included.
        apply(&ctx, true);
        assert_eq!(
            ctx.style_of(egui::Theme::Dark).spacing.item_spacing,
            egui::vec2(14.0, 10.0)
        );
    }

    #[test]
    fn the_style_cache_tracks_custom_colors_and_skips_unchanged_colors() {
        let ctx = egui::Context::default();
        let mut custom = CustomTheme {
            enabled: true,
            background: Some([18, 28, 42]),
            ..CustomTheme::default()
        };
        let apply_custom = |custom| {
            apply_to_context(&ctx, ThemePreset::JellyfinDark, false, custom, false);
        };
        apply_custom(custom);
        assert_eq!(
            ctx.style_of(egui::Theme::Dark).visuals.panel_fill,
            Color32::from_rgb(18, 28, 42)
        );

        ctx.global_style_mut(|style| style.spacing.item_spacing = egui::vec2(1.0, 1.0));
        apply_custom(custom);
        assert_eq!(
            ctx.style_of(egui::Theme::Dark).spacing.item_spacing,
            egui::vec2(1.0, 1.0),
            "unchanged colors skip the rebuild"
        );

        custom.background = Some([38, 20, 48]);
        apply_custom(custom);
        assert_eq!(
            ctx.style_of(egui::Theme::Dark).visuals.panel_fill,
            Color32::from_rgb(38, 20, 48)
        );
        assert_eq!(
            ctx.style_of(egui::Theme::Dark).spacing.item_spacing,
            egui::vec2(14.0, 10.0),
            "a color change rebuilds the style"
        );
    }

    #[test]
    fn the_interface_size_sets_the_zoom_factor() {
        use kattri_settings::InterfaceSize;
        let ctx = egui::Context::default();
        for size in InterfaceSize::ALL {
            apply_interface_size(&ctx, size);
            // egui applies a new zoom factor at the start of the next frame.
            let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
            output.textures_delta.clear();
            assert_eq!(ctx.zoom_factor(), size.zoom_factor());
        }
    }

    #[test]
    fn every_preset_keeps_text_and_focus_contrast_on_its_surfaces() {
        for preset in [
            ThemePreset::JellyfinDark,
            ThemePreset::WarmDark,
            ThemePreset::Light,
            ThemePreset::System,
        ] {
            let colors = palette_for(preset);
            for surface in [colors.background, colors.panel, colors.raised] {
                assert!(
                    contrast_ratio(colors.text, surface) >= 7.0,
                    "{preset:?} text is below 7:1 on {surface:?}"
                );
                assert!(
                    contrast_ratio(colors.muted, surface) >= AA_TEXT_MIN,
                    "{preset:?} muted text is below AA on {surface:?}"
                );
                assert!(
                    contrast_ratio(colors.focus, surface) >= 3.0,
                    "{preset:?} focus ring is below 3:1 on {surface:?}"
                );
                assert!(
                    contrast_ratio(colors.danger, surface) >= AA_TEXT_MIN,
                    "{preset:?} failure copy is below AA on {surface:?}"
                );
                assert!(
                    contrast_ratio(colors.warning, surface) >= AA_TEXT_MIN,
                    "{preset:?} warning copy is below AA on {surface:?}"
                );
            }
        }
    }

    #[test]
    fn presets_have_distinct_surfaces() {
        let dark = palette_for(ThemePreset::JellyfinDark);
        let warm = palette_for(ThemePreset::WarmDark);
        assert_ne!(dark.background, warm.background);
        assert_ne!(dark.accent, warm.accent);
        assert_eq!(dark.focus, Color32::WHITE);
    }

    fn assert_custom_palette_contrast(colors: Palette) {
        let surfaces = [colors.background, colors.panel, colors.raised];
        for surface in surfaces {
            assert!(contrast_ratio(colors.text, surface) >= AA_TEXT_MIN);
            assert!(contrast_ratio(colors.muted, surface) >= AA_TEXT_MIN);
            assert!(contrast_ratio(colors.warning, surface) >= AA_TEXT_MIN);
            assert!(contrast_ratio(colors.danger, surface) >= AA_TEXT_MIN);
            assert!(contrast_ratio(colors.focus, surface) >= AA_NON_TEXT_MIN);
            assert!(contrast_ratio(colors.accent, surface) >= AA_TEXT_MIN);
        }
        assert!(contrast_ratio(colors.background, colors.accent) >= AA_TEXT_MIN);
    }

    #[test]
    fn disabled_custom_theme_preserves_each_preset_exactly() {
        for preset in [
            ThemePreset::JellyfinDark,
            ThemePreset::WarmDark,
            ThemePreset::Light,
            ThemePreset::System,
        ] {
            assert_eq!(
                palette_for_customization(
                    preset,
                    CustomTheme {
                        enabled: false,
                        accent: Some([255, 0, 255]),
                        background: Some([255, 255, 255]),
                        surface: Some([0, 0, 0]),
                    },
                ),
                palette_for(preset)
            );
        }
    }

    #[test]
    fn custom_palette_keeps_contrast_for_black_white_and_saturated_choices() {
        let black_and_white = palette_for_customization(
            ThemePreset::JellyfinDark,
            CustomTheme {
                enabled: true,
                accent: Some([0, 255, 255]),
                background: Some([0, 0, 0]),
                surface: Some([255, 255, 255]),
            },
        );
        assert_eq!(black_and_white.background, Color32::BLACK);
        assert_eq!(black_and_white.panel, Color32::WHITE);
        assert_custom_palette_contrast(black_and_white);

        let saturated = palette_for_customization(
            ThemePreset::WarmDark,
            CustomTheme {
                enabled: true,
                accent: Some([255, 0, 255]),
                background: Some([255, 0, 0]),
                surface: Some([0, 0, 255]),
            },
        );
        assert_eq!(saturated.background, Color32::from_rgb(255, 0, 0));
        assert_eq!(saturated.panel, saturated.background);
        assert_custom_palette_contrast(saturated);
    }

    #[test]
    fn light_and_dark_presets_keep_accessible_contrast() {
        let light = palette_for(ThemePreset::Light);
        assert!(contrast_ratio(light.text, light.background) >= 4.5);
        assert!(contrast_ratio(light.text, light.panel) >= 4.5);
        assert!(contrast_ratio(light.muted, light.background) >= 4.5);

        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            apply_to_context(
                ui.ctx(),
                ThemePreset::Light,
                true,
                CustomTheme::default(),
                false,
            );
            assert!(!ui.ctx().global_style().visuals.dark_mode);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn text_fields_stand_out_from_the_page_and_keep_text_contrast() {
        let colors = palette_for(ThemePreset::JellyfinDark);
        assert_ne!(FIELD, colors.background);
        assert!(contrast_ratio(colors.text, FIELD) >= 7.0);
        assert!(contrast_ratio(colors.muted, FIELD) >= AA_TEXT_MIN);
    }

    #[test]
    fn proportional_text_falls_back_to_a_font_with_arrows() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
        output.textures_delta.clear();
        for ch in ['←', '→', '↑', '↓', '◌', '▾'] {
            let has_glyph =
                ctx.fonts_mut(|fonts| fonts.has_glyph(&egui::FontId::proportional(14.0), ch));
            assert!(has_glyph, "no glyph for {ch}");
        }
    }
}
