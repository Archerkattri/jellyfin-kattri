//! Full-width hero banner: backdrop (or gradient placeholder), a left-to-transparent scrim,
//! title, truncated overview, and Play / More Info buttons. Content fades in when the item
//! changes. Network-free: the caller supplies the decoded backdrop texture, if any.

use super::ui_text;
use egui::{Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2, load::SizedTexture};
use kattri_i18n::ids;

use super::anim;
use super::row::{cover_uv, gradient_quad, layout_text, seed_colors};
use crate::theme::{self, Palette};

const SIDE_PAD: f32 = 40.0;
const BUTTON_H: f32 = 48.0;
const PLAY_W: f32 = 150.0;
const INFO_W: f32 = 150.0;
const BUTTON_GAP: f32 = 12.0;
const TEXT_MAX_W: f32 = 620.0;

#[derive(Clone, Copy)]
struct HeroLayout {
    left: f32,
    text_width: f32,
    title_size: f32,
    overview_size: f32,
    button_top: f32,
    play_rect: Rect,
    info_rect: Option<Rect>,
}

impl HeroLayout {
    fn new(rect: Rect, show_more_info: bool) -> Self {
        let side_pad = SIDE_PAD.min(rect.width().max(0.0) * 0.06);
        let content_width = (rect.width() - 2.0 * side_pad).max(0.0);
        let gap = if show_more_info { BUTTON_GAP } else { 0.0 };
        let desired_width = PLAY_W + if show_more_info { INFO_W + gap } else { 0.0 };
        let button_scale = (content_width / desired_width).clamp(0.0, 1.0);
        let play_width = PLAY_W * button_scale;
        let button_gap = gap * button_scale;
        let button_height = BUTTON_H.min(rect.height().max(0.0));
        let button_top = rect.bottom() - side_pad - button_height;
        let play_rect = Rect::from_min_size(
            Pos2::new(rect.left() + side_pad, button_top),
            Vec2::new(play_width, button_height),
        );
        let info_rect = show_more_info.then(|| {
            Rect::from_min_size(
                Pos2::new(rect.left() + side_pad + play_width + button_gap, button_top),
                Vec2::new(INFO_W * button_scale, button_height),
            )
        });
        let text_width = content_width.min(TEXT_MAX_W);
        let text_scale = (text_width / TEXT_MAX_W).clamp(0.75, 1.0);

        Self {
            left: rect.left() + side_pad,
            text_width,
            title_size: 54.0 * text_scale,
            overview_size: 18.0 * text_scale,
            button_top,
            play_rect,
            info_rect,
        }
    }
}

/// The item shown by the banner. `id` drives the change detection and placeholder colours.
pub struct HeroItem<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub subtitle: Option<&'a str>,
    pub overview: Option<&'a str>,
    pub backdrop: Option<SizedTexture>,
    pub logo: Option<SizedTexture>,
}

#[derive(Clone, Copy)]
pub struct HeroOptions {
    pub height: f32,
    /// Maximum overview lines before the text is elided.
    pub overview_lines: usize,
    pub show_more_info: bool,
    /// Duration (seconds) of the fade-in after the item changes.
    pub fade_secs: f32,
    pub palette: Palette,
    pub slide_index: usize,
    pub slide_count: usize,
    pub rotation_progress: Option<f32>,
    pub bar_tint: Option<Color32>,
}

impl Default for HeroOptions {
    fn default() -> Self {
        Self {
            height: 360.0,
            overview_lines: 3,
            show_more_info: true,
            fade_secs: 0.4,
            palette: theme::palette(),
            slide_index: 0,
            slide_count: 1,
            rotation_progress: None,
            bar_tint: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HeroResponse {
    pub play: bool,
    pub info: bool,
    pub jump_to: Option<usize>,
}

/// Persistent banner state: which item is showing and when it started showing.
#[derive(Default)]
pub struct HeroBanner {
    shown_id: Option<String>,
    changed_at: f64,
    /// Index into the caller-supplied candidate list. `None` means "use the first
    /// candidate"; the banner never advances on its own.
    rotation_index: Option<usize>,
    /// Synthetic clock value (seconds) of the last rotation, used to test timing
    /// without reading egui's input clock.
    last_advanced_at: Option<f64>,
}

#[cfg(test)]
#[test]
fn hero_rotation_waits_wraps_and_respects_pause() {
    let mut hero = HeroBanner::default();
    assert!(!hero.advance_if_due(0.0, 2, 5.0, false, false));
    assert_eq!(hero.rotation_delay(1.0, 5.0), Some(4.0));
    assert!(!hero.advance_if_due(4.0, 2, 5.0, false, false));
    assert!(hero.advance_if_due(5.0, 2, 5.0, false, false));
    assert_eq!(hero.rotation_index(), Some(1));
    assert!(!hero.advance_if_due(10.0, 2, 5.0, false, true));
    assert_eq!(hero.rotation_delay(10.0, 5.0), None);
    assert!(!hero.advance_if_due(11.0, 2, 5.0, false, false));
    assert!(hero.advance_if_due(16.0, 2, 5.0, false, false));
    assert_eq!(hero.rotation_index(), Some(0));
    assert!(!hero.advance_if_due(21.0, 2, 5.0, true, false));
    assert_eq!(hero.rotation_delay(21.0, 5.0), None);
}

impl HeroBanner {
    /// Advance to the next candidate when the rotation interval has elapsed.
    ///
    /// Returns the new candidate index. The caller is responsible for supplying
    /// the matching `HeroItem` on the next frame; this only updates internal state.
    /// Reduced motion, zero candidates, or a paused clock never advance.
    pub fn advance_if_due(
        &mut self,
        now: f64,
        candidate_count: usize,
        interval_seconds: f64,
        reduce_motion: bool,
        paused: bool,
    ) -> bool {
        if paused || reduce_motion || candidate_count < 2 || !interval_seconds.is_finite() {
            self.last_advanced_at = None;
            if reduce_motion || candidate_count < 2 {
                self.rotation_index = None;
            }
            return false;
        }
        let Some(baseline) = self.last_advanced_at else {
            self.last_advanced_at = Some(now);
            return false;
        };
        if now - baseline < interval_seconds {
            return false;
        }
        let current = self.rotation_index.unwrap_or(0);
        let next = (current + 1) % candidate_count.max(1);
        self.rotation_index = Some(next);
        self.last_advanced_at = Some(now);
        true
    }

    /// Reset the rotation to the first candidate (used when the candidate list
    /// changes or the viewer interacts). Kept for tests and callers.
    #[allow(dead_code)]
    pub fn reset_rotation(&mut self) {
        self.rotation_index = None;
        self.last_advanced_at = None;
    }

    pub fn rotation_delay(&self, now: f64, interval: f64) -> Option<f64> {
        self.last_advanced_at
            .map(|start| (interval - (now - start)).max(0.001))
    }

    pub fn rotation_index(&self) -> Option<usize> {
        self.rotation_index
    }

    pub fn set_rotation_index(&mut self, index: usize, now: f64) {
        self.rotation_index = Some(index);
        self.last_advanced_at = Some(now);
    }

    pub fn rotation_progress(&self, now: f64, interval: f64) -> Option<f32> {
        if interval <= 0.0 || !interval.is_finite() {
            return None;
        }
        self.last_advanced_at
            .map(|start| ((now - start) / interval).clamp(0.0, 1.0) as f32)
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        item: &HeroItem<'_>,
        opts: &HeroOptions,
    ) -> HeroResponse {
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        if self.shown_id.as_deref() != Some(item.id) {
            self.shown_id = Some(item.id.to_owned());
            self.changed_at = now;
        }
        let reduce_motion = ui.style().animation_time <= 0.0;
        let alpha = hero_alpha(now, self.changed_at, opts.fade_secs, reduce_motion);
        if alpha < 1.0 {
            ctx.request_repaint();
        }

        let width = ui.available_width().max(0.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, opts.height), Sense::hover());
        let painter = ui.painter_at(rect);
        let palette = opts.palette;

        // Backdrop: the image when present, otherwise a deterministic gradient.
        match item.backdrop {
            Some(backdrop) => {
                let uv = cover_uv(backdrop.size, rect.size());
                painter.image(backdrop.id, rect, uv, Color32::WHITE.gamma_multiply(alpha));
            }
            None => {
                let (top, bottom) = seed_colors(item.id);
                let (top, bottom) = (top.gamma_multiply(alpha), bottom.gamma_multiply(alpha));
                gradient_quad(&painter, rect, [top, top, bottom, bottom]);
            }
        }
        paint_scrim(&painter, rect, alpha, palette.background);

        // Text block, laid out upward from the buttons.
        let layout = HeroLayout::new(rect, opts.show_more_info);
        let block_bottom = layout.button_top - 18.0;
        let overview = item.overview.map(str::trim).filter(|text| !text.is_empty());

        let hero_text = if palette.background.r() > 128 {
            Color32::from_rgb(0xF8, 0xFA, 0xFC)
        } else {
            palette.text
        };
        let hero_muted = if palette.background.r() > 128 {
            Color32::from_rgb(0xDC, 0xE2, 0xEE)
        } else {
            palette.muted
        };

        let mut overview_top = block_bottom;
        if let Some(text) = overview {
            let galley = layout_text(
                &painter,
                text,
                FontId::proportional(layout.overview_size),
                hero_muted.gamma_multiply(alpha),
                layout.text_width,
                opts.overview_lines.max(1),
            );
            overview_top = block_bottom - galley.size().y;
            painter.galley(
                Pos2::new(layout.left, overview_top),
                galley,
                hero_muted.gamma_multiply(alpha),
            );
        }
        let subtitle = item.subtitle.map(str::trim).filter(|text| !text.is_empty());
        let mut subtitle_top = if overview.is_some() {
            overview_top - 10.0
        } else {
            block_bottom
        };
        if let Some(sub) = subtitle {
            let sub_color = hero_text.gamma_multiply(alpha * 0.88);
            let sub_galley = layout_text(
                &painter,
                sub,
                FontId::proportional((layout.overview_size + 1.0).max(15.0)),
                sub_color,
                layout.text_width,
                1,
            );
            subtitle_top -= sub_galley.size().y;
            painter.galley(Pos2::new(layout.left, subtitle_top), sub_galley, sub_color);
        }
        let title_bottom = if subtitle.is_some() {
            subtitle_top - 6.0
        } else if overview.is_some() {
            overview_top - 12.0
        } else {
            block_bottom
        };
        if let Some(logo) = item.logo {
            let max_w = layout.text_width.min(320.0);
            let max_h = 92.0;
            let raw = logo.size;
            let scale = (max_w / raw.x.max(1.0))
                .min(max_h / raw.y.max(1.0))
                .min(1.0);
            let draw_size = egui::vec2((raw.x * scale).max(1.0), (raw.y * scale).max(1.0));
            let logo_rect = egui::Rect::from_min_size(
                Pos2::new(layout.left, title_bottom - draw_size.y),
                draw_size,
            );
            painter.image(
                logo.id,
                logo_rect,
                egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE.gamma_multiply(alpha),
            );
        } else {
            let title_galley = layout_text(
                &painter,
                item.title,
                FontId::proportional(layout.title_size),
                hero_text.gamma_multiply(alpha),
                layout.text_width,
                2,
            );
            let title_top = title_bottom - title_galley.size().y;
            painter.galley(
                Pos2::new(layout.left, title_top),
                title_galley,
                hero_text.gamma_multiply(alpha),
            );
        }

        let play_fg = if palette.background.r() > 128 {
            Color32::WHITE
        } else {
            palette.background
        };
        let play = ui.put(
            layout.play_rect,
            egui::Button::new(
                RichText::new(ui_text(ids::PLAYBACK_BUTTON_PLAY))
                    .size(18.0)
                    .strong()
                    .color(play_fg),
            )
            .fill(palette.accent)
            .stroke(Stroke::NONE)
            .corner_radius(egui::CornerRadius::same((BUTTON_H / 2.0) as u8))
            .min_size(layout.play_rect.size()),
        );
        let mut info = false;
        if let Some(info_rect) = layout.info_rect {
            let (info_fill, info_stroke) = if palette.background.r() > 128 {
                (
                    Color32::from_black_alpha(128),
                    Stroke::new(1.0, Color32::from_white_alpha(64)),
                )
            } else {
                (Color32::from_white_alpha(46), Stroke::NONE)
            };
            info = ui
                .put(
                    info_rect,
                    egui::Button::new(
                        RichText::new(ui_text(ids::HERO_BUTTON_MORE_INFO))
                            .size(18.0)
                            .color(hero_text),
                    )
                    .fill(info_fill)
                    .stroke(info_stroke)
                    .corner_radius(egui::CornerRadius::same((BUTTON_H / 2.0) as u8))
                    .min_size(info_rect.size()),
                )
                .clicked();
        }

        let mut jump_to = None;
        if opts.slide_count > 1 {
            let dot_count = opts.slide_count.min(12);
            let active_dot = opts.slide_index % opts.slide_count;
            let dot_gap = 7.0;
            let active_w = 18.0;
            let dot_size = 6.0;
            let total_w = active_w
                + (dot_count.saturating_sub(1) as f32) * dot_size
                + (dot_count.saturating_sub(1) as f32) * dot_gap;
            let mut x = rect.center().x - total_w * 0.5;
            let y = rect.bottom() - 18.0;
            for i in 0..dot_count {
                let is_active = i == active_dot;
                let w = if is_active { active_w } else { dot_size };
                let dot_rect =
                    Rect::from_min_size(Pos2::new(x, y - dot_size * 0.5), Vec2::new(w, dot_size));
                let hit = ui.interact(
                    dot_rect.expand(4.0),
                    ui.scope_id().with(("hero_dot", i)),
                    Sense::click(),
                );
                if hit.clicked() {
                    jump_to = Some(i);
                }
                let color = if is_active {
                    Color32::WHITE.gamma_multiply(0.95)
                } else if hit.hovered() {
                    Color32::WHITE.gamma_multiply(0.75)
                } else {
                    Color32::WHITE.gamma_multiply(0.36)
                };
                painter.rect_filled(dot_rect, egui::CornerRadius::same(3), color);
                x += w + dot_gap;
            }
            if let Some(progress) = opts.rotation_progress {
                let bar_h = 2.5;
                let track = Rect::from_min_max(
                    rect.left_top(),
                    Pos2::new(rect.right(), rect.top() + bar_h),
                );
                painter.rect_filled(track, 0.0, Color32::from_white_alpha(20));
                let fill = Rect::from_min_max(
                    track.left_top(),
                    Pos2::new(
                        track.left() + track.width() * progress.clamp(0.0, 1.0),
                        track.bottom(),
                    ),
                );
                let tint = opts.bar_tint.unwrap_or(palette.accent);
                let translucent_tint =
                    Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), 155);
                painter.rect_filled(fill, 0.0, translucent_tint);
                ctx.request_repaint_after(std::time::Duration::from_millis(33));
            }
        }

        HeroResponse {
            play: play.clicked(),
            info,
            jump_to,
        }
    }
}

fn hero_alpha(now: f64, changed_at: f64, duration: f32, reduce_motion: bool) -> f32 {
    if reduce_motion {
        1.0
    } else {
        anim::fade_alpha((now - changed_at).max(0.0), duration)
    }
}

/// Darkens the left side (behind the text) and the bottom edge, fading to transparent.
fn paint_scrim(painter: &egui::Painter, rect: Rect, alpha: f32, page: Color32) {
    // Keep a dark cinematic scrim behind hero artwork and ClearLogos even in light mode,
    // avoiding a milky white vignette while gently blending only the bottom edge into the page.
    let dark = Color32::from_black_alpha(190).gamma_multiply(alpha);
    let clear = Color32::TRANSPARENT;
    let page_solid = page.gamma_multiply(alpha);

    let left_band = Rect::from_min_max(
        rect.left_top(),
        Pos2::new(rect.left() + rect.width() * 0.58, rect.bottom()),
    );
    gradient_quad(painter, left_band, [dark, clear, clear, dark]);

    if page.r() > 128 {
        let lower_dark = Color32::from_black_alpha(150).gamma_multiply(alpha);
        let text_band = Rect::from_min_max(
            Pos2::new(rect.left(), rect.top() + rect.height() * 0.45),
            Pos2::new(rect.right(), rect.top() + rect.height() * 0.90),
        );
        gradient_quad(painter, text_band, [clear, clear, lower_dark, lower_dark]);

        let edge_band = Rect::from_min_max(
            Pos2::new(rect.left(), rect.top() + rect.height() * 0.88),
            rect.right_bottom(),
        );
        gradient_quad(painter, edge_band, [clear, clear, page_solid, page_solid]);
    } else {
        let bottom_band = Rect::from_min_max(
            Pos2::new(rect.left(), rect.top() + rect.height() * 0.45),
            rect.right_bottom(),
        );
        gradient_quad(painter, bottom_band, [clear, clear, page_solid, page_solid]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_options_are_sane() {
        let opts = HeroOptions::default();
        assert!(opts.height > 0.0);
        assert!(opts.overview_lines >= 1);
        assert!(opts.fade_secs > 0.0);
    }

    #[test]
    fn hero_response_defaults_to_no_action() {
        assert_eq!(
            HeroResponse::default(),
            HeroResponse {
                play: false,
                info: false,
                jump_to: None,
            }
        );
    }

    #[test]
    fn responsive_layout_keeps_text_and_actions_inside_narrow_and_wide_heroes() {
        for width in [320.0, 960.0] {
            let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 360.0));
            let layout = HeroLayout::new(rect, true);
            let info_rect = layout.info_rect.expect("More Info is enabled");

            assert!(layout.text_width > 0.0 && layout.text_width <= rect.width());
            assert!(layout.left >= rect.left());
            assert!(layout.left + layout.text_width <= rect.right());
            assert!(layout.play_rect.width() > 0.0);
            assert!(info_rect.width() > 0.0);
            assert!(rect.contains_rect(layout.play_rect));
            assert!(rect.contains_rect(info_rect));
            assert!(layout.play_rect.right() <= info_rect.left());
        }
    }

    #[test]
    fn responsive_layout_keeps_play_reachable_without_more_info() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(320.0, 360.0));
        let layout = HeroLayout::new(rect, false);

        assert!(layout.info_rect.is_none());
        assert!(layout.play_rect.width() > 0.0);
        assert!(rect.contains_rect(layout.play_rect));
    }

    #[test]
    fn hero_fade_respects_normal_and_reduced_motion() {
        assert_eq!(hero_alpha(10.0, 10.0, 0.4, false), 0.0);
        assert!(hero_alpha(10.2, 10.0, 0.4, false) > 0.0);
        assert_eq!(hero_alpha(10.0, 10.0, 0.4, true), 1.0);
    }
}
