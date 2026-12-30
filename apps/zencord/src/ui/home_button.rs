//! The Home (Direct Messages) button at the top of the server list: the logo's
//! mark, white on a grey tile that turns red, as Discord's turns blurple.
//!
//! The tile doesn't take the theme's accent: white would disappear on a pale one.
//!
//! With another app icon picked (Settings → Appearance), the button shows
//! that one instead, unless it's told not to.

use super::app_icon::AppIconSpec;
use crate::style::Theme;
use eframe::egui::{self, Color32, Rect, TextureHandle, TextureOptions, Ui};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The logo's mark (assets/mark.svg), white: [`mark_color`] tints it.
const LOGO: &[u8] = include_bytes!("../../assets/mark.svg");

/// The logo's box on the 40 px tile.
const LOGO_SIZE: f32 = 26.0;

/// The tile's colour: at rest, or hovered / selected (`hot`).
fn fill(t: &Theme, hot: bool) -> Color32 {
    if hot { crate::style::RED } else { resting(t) }
}

/// The mark's colour on [`fill`]: white, but red on the Light theme's white tile.
fn mark_color(t: &Theme, hot: bool) -> Color32 {
    if t.light && !hot { crate::style::RED } else { Color32::WHITE }
}

/// The tile at rest: Discord's grey tile, or white over the Light theme's
/// pale rail. On see-through glass whatever is behind the window would show
/// through a translucent tile, so there it's solid.
fn resting(t: &Theme) -> Color32 {
    if t.light {
        return Color32::WHITE;
    }
    if t.glass {
        return Color32::from_rgb(0x2b, 0x2b, 0x30);
    }
    crate::style::rgba(150, 150, 160, 51)
}

/// A picked app icon's box: a little larger, as it's drawn with an edge.
const ICON_SIZE: f32 = 30.0;

/// The picked app icon the button shows instead of the logo.
#[derive(Clone, Copy, Default)]
struct Shown(Option<&'static AppIconSpec>);

fn shown_id() -> egui::Id {
    egui::Id::new("home_button_icon")
}

/// Shows `icon` from now on; the logo for none or ZenCord's own.
pub fn show_icon(ctx: &egui::Context, icon: Option<&'static AppIconSpec>) {
    ctx.data_mut(|d| {
        d.insert_temp(shown_id(), Shown(icon.filter(|i| !i.is_default())));
        d.remove::<Textures>(egui::Id::new("home_logo_textures"));
    });
}

/// The logo's textures by size in pixels: one per zoom, and the bigger
/// ones the macOS theme's Dock grows it to.
#[derive(Clone, Default)]
struct Textures(Arc<Mutex<HashMap<u32, TextureHandle>>>);

/// The picked app icon `px` pixels square.
fn icon_picture(icon: &AppIconSpec, px: u32) -> Option<egui::ColorImage> {
    let whole = image::load_from_memory(icon.bytes).ok()?.into_rgba8();
    let (uv, side) = (icon.preview_uv(), whole.width() as f32);
    let at = |v: f32| (v * side).round() as u32;
    let middle = image::imageops::crop_imm(&whole, at(uv.min.x), at(uv.min.y), at(uv.width()), at(uv.height())).to_image();
    Some(egui::ColorImage::from_rgba_unmultiplied([px as usize; 2], super::own_icon::resized(&middle, px).as_raw()))
}

/// The logo (or `icon`) `px` pixels square, rasterised the first time it's asked for.
fn logo(ctx: &egui::Context, icon: Option<&AppIconSpec>, px: u32) -> Option<TextureHandle> {
    let cache: Textures = ctx.data_mut(|d| d.get_temp_mut_or_default::<Textures>(egui::Id::new("home_logo_textures")).clone());
    let mut textures = cache.0.lock().ok()?;
    if let Some(t) = textures.get(&px) {
        return Some(t.clone());
    }
    let image = match icon.and_then(|i| icon_picture(i, px)) {
        Some(picture) => picture,
        None => egui_extras::image::load_svg_bytes_with_size(LOGO, Some(egui::SizeHint::Size(px, px))).map_err(|e| log::warn!("home logo: {e}")).ok()?,
    };
    let tex = ctx.load_texture(format!("zencord-logo-{px}"), image, TextureOptions::LINEAR);
    textures.insert(px, tex.clone());
    Some(tex)
}

/// The size the logo is drawn at, in pixels: `scale` (how much the Dock
/// grows the tile) in quarter steps, so the few sizes it passes through are
/// each rasterised once and never scaled up.
fn logo_px(size: f32, pixels_per_point: f32, scale: f32) -> u32 {
    (size * pixels_per_point * super::dock::sharp_step(scale)).round().max(1.0) as u32
}

/// Paint the Home tile at `rest` (as laid out; the Dock's transform, if any,
/// is applied around this), drawn `scale` times its size, `hot` while
/// hovered or selected.
pub fn paint(ui: &Ui, t: &Theme, rest: Rect, scale: f32, hot: bool) {
    super::fill_squircle(ui.painter(), rest, fill(t, hot));
    let Shown(icon) = ui.data(|d| d.get_temp(shown_id())).unwrap_or_default();
    let size = if icon.is_some() { ICON_SIZE } else { LOGO_SIZE };
    let Some(tex) = logo(ui.ctx(), icon, logo_px(size, ui.ctx().pixels_per_point(), scale)) else { return };
    let r = ui.painter().round_rect_to_pixels(Rect::from_center_size(rest.center(), egui::vec2(size, size)));
    ui.painter().image(tex.id(), r, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), if icon.is_some() { Color32::WHITE } else { mark_color(t, hot) });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG contrast of two opaque colours.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let lum = |c: Color32| {
            let lin = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
        };
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// A translucent fill as it lands on `under`.
    fn over(fill: Color32, under: Color32) -> Color32 {
        let a = fill.a() as f32 / 255.0;
        let mix = |f: u8, u: u8| (f as f32 + u as f32 * (1.0 - a)).round() as u8;
        Color32::from_rgb(mix(fill.r(), under.r()), mix(fill.g(), under.g()), mix(fill.b(), under.b()))
    }

    /// The mark stands out (3:1, WCAG's bar for graphics) from the tile in
    /// every theme, at rest and hot, whatever the accent.
    #[test]
    fn the_tile_contrasts_with_the_mark() {
        for (base, glass) in [("dark", false), ("ash", false), ("onyx", false), ("light", false), ("dark", true)] {
            for accent in [Color32::WHITE, Color32::from_rgb(0xff, 0x8c, 0x1a), crate::style::RED] {
                let t = Theme { accent, glass, ..Theme::preset(base) };
                for hot in [false, true] {
                    let c = contrast(mark_color(&t, hot), over(fill(&t, hot), t.bg_tertiary));
                    assert!(c >= 3.0, "{base} glass {glass} hot {hot}: {c:.2}");
                }
            }
        }
    }

    /// Whole sizes per zoom, quarter steps while the Dock grows it, never
    /// smaller than drawn.
    #[test]
    fn logo_sizes() {
        assert_eq!(logo_px(24.0, 1.0, 1.0), 24);
        assert_eq!(logo_px(24.0, 1.25, 1.0), 30);
        assert_eq!(logo_px(24.0, 1.0, 1.1), 30);
        assert_eq!(logo_px(24.0, 1.0, 1.5), 36);
        assert_eq!(logo_px(24.0, 2.0, 1.5), 72);
        for s in [1.0, 1.01, 1.2, 1.26, 1.49, 1.5] {
            assert!(logo_px(LOGO_SIZE, 1.5, s) as f32 >= LOGO_SIZE * 1.5 * s - 0.5, "{s}");
        }
    }

    /// The mark rasterises: white eyes, nothing between them, transparent corners.
    #[test]
    fn logo_rasterises() {
        let img = egui_extras::image::load_svg_bytes_with_size(LOGO, Some(egui::SizeHint::Size(48, 48))).unwrap();
        assert_eq!(img.size, [48, 48]);
        let at = |x: usize, y: usize| img.pixels[y * 48 + x];
        assert_eq!(at(0, 0).a(), 0);
        assert_eq!(at(17, 21), Color32::WHITE);
        assert_eq!(at(29, 21), Color32::WHITE);
        assert_eq!(at(23, 21).a(), 0);
    }
}
