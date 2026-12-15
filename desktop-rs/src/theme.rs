use std::sync::Arc;

use eframe::egui::{
    self, epaint::Shadow, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle,
};

const UI_FONT: &str = "Inter";
const MEDIUM_FAMILY: &str = "Inter Medium";
const SEMIBOLD_FAMILY: &str = "Inter SemiBold";
const MONO_FONT: &str = "JetBrains Mono";

pub fn medium_family() -> FontFamily {
    FontFamily::Name(MEDIUM_FAMILY.into())
}

pub fn semibold_family() -> FontFamily {
    FontFamily::Name(SEMIBOLD_FAMILY.into())
}

pub fn medium_font(size: f32) -> FontId {
    FontId::new(size, medium_family())
}

pub fn semibold_font(size: f32) -> FontId {
    FontId::new(size, semibold_family())
}

pub fn load_logo_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let image = image::load_from_memory(include_bytes!("../assets/github-desktop-logo.png"))
        .expect("embedded GitHub Desktop logo must decode")
        .to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let pixels = image.into_raw();
    ctx.load_texture(
        "github_desktop_logo",
        egui::ColorImage::from_rgba_unmultiplied(size, &pixels),
        egui::TextureOptions::LINEAR,
    )
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        UI_FONT.to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        MEDIUM_FAMILY.to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-Medium.ttf"
        ))),
    );
    fonts.font_data.insert(
        SEMIBOLD_FAMILY.to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/Inter-SemiBold.ttf"
        ))),
    );
    fonts.font_data.insert(
        MONO_FONT.to_owned(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../assets/fonts/JetBrainsMono-Regular.ttf"
        ))),
    );

    // Keep egui's built-in fallback fonts for glyphs missing from Inter and JetBrains Mono.
    let proportional_fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mono_fallback = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let mut proportional = vec![UI_FONT.to_owned()];
    proportional.extend(proportional_fallback.iter().cloned());
    let mut monospace = vec![MONO_FONT.to_owned()];
    monospace.extend(mono_fallback);
    let mut medium = vec![MEDIUM_FAMILY.to_owned(), UI_FONT.to_owned()];
    medium.extend(proportional_fallback.iter().cloned());
    let mut semibold = vec![SEMIBOLD_FAMILY.to_owned(), UI_FONT.to_owned()];
    semibold.extend(proportional_fallback);

    fonts
        .families
        .insert(FontFamily::Proportional, proportional);
    fonts.families.insert(FontFamily::Monospace, monospace);
    fonts.families.insert(medium_family(), medium);
    fonts.families.insert(semibold_family(), semibold);
    ctx.set_fonts(fonts);
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub top_bar: Color32,
    pub top_bar_text: Color32,
    pub top_bar_muted: Color32,
    pub top_button_bg: Color32,
    pub top_button_hover: Color32,
    pub top_button_border: Color32,
    pub bg: Color32,
    pub panel: Color32,
    pub panel_alt: Color32,
    pub overlay: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub input_border: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_fg: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub danger: Color32,
    pub modified: Color32,
    pub add_bg: Color32,
    pub add_gutter: Color32,
    pub add_fg: Color32,
    pub del_bg: Color32,
    pub del_gutter: Color32,
    pub del_fg: Color32,
    pub hunk_bg: Color32,
    pub hunk_fg: Color32,
    pub selection: Color32,
    pub hover: Color32,
    pub input_bg: Color32,
    pub button_bg: Color32,
    pub button_hover: Color32,
    pub disabled_bg: Color32,
    pub disabled_text: Color32,
    pub diff_gutter_text: Color32,
}

impl Palette {
    /// Modus (MonARCH) light tokens: white surfaces over a blue-gray canvas, iris accent.
    pub fn light() -> Self {
        Self {
            dark: false,
            top_bar: Color32::from_rgb(255, 255, 255),
            top_bar_text: Color32::from_rgb(18, 22, 29),
            top_bar_muted: Color32::from_rgb(92, 102, 122),
            top_button_bg: Color32::from_rgb(247, 248, 251),
            top_button_hover: Color32::from_rgb(238, 241, 246),
            top_button_border: Color32::from_rgb(220, 225, 234),
            bg: Color32::from_rgb(238, 241, 246),
            panel: Color32::from_rgb(255, 255, 255),
            panel_alt: Color32::from_rgb(247, 248, 251),
            overlay: Color32::from_rgb(255, 255, 255),
            border: Color32::from_rgb(220, 225, 234),
            border_strong: Color32::from_rgb(196, 203, 216),
            input_border: Color32::from_rgb(128, 138, 156),
            text: Color32::from_rgb(18, 22, 29),
            text_muted: Color32::from_rgb(74, 84, 104),
            text_faint: Color32::from_rgb(92, 102, 122),
            accent: Color32::from_rgb(74, 84, 214),
            accent_hover: Color32::from_rgb(80, 92, 230),
            accent_fg: Color32::from_rgb(74, 84, 214),
            accent_soft: Color32::from_rgb(222, 225, 243),
            success: Color32::from_rgb(8, 115, 79),
            danger: Color32::from_rgb(181, 49, 49),
            modified: Color32::from_rgb(147, 84, 10),
            add_bg: Color32::from_rgb(211, 231, 230),
            add_gutter: Color32::from_rgb(184, 221, 213),
            add_fg: Color32::from_rgb(8, 115, 79),
            del_bg: Color32::from_rgb(235, 220, 225),
            del_gutter: Color32::from_rgb(232, 200, 204),
            del_fg: Color32::from_rgb(181, 49, 49),
            hunk_bg: Color32::from_rgb(222, 225, 243),
            hunk_fg: Color32::from_rgb(74, 84, 214),
            selection: Color32::from_rgb(212, 216, 241),
            hover: Color32::from_rgb(240, 243, 248),
            input_bg: Color32::from_rgb(247, 248, 251),
            button_bg: Color32::from_rgb(247, 248, 251),
            button_hover: Color32::from_rgb(238, 241, 246),
            disabled_bg: Color32::from_rgb(228, 232, 240),
            disabled_text: Color32::from_rgb(90, 100, 120),
            diff_gutter_text: Color32::from_rgb(74, 84, 104),
        }
    }

    /// Modus (MonARCH) dark tokens: deep blue-tinted charcoal with an iris accent.
    pub fn dark() -> Self {
        Self {
            dark: true,
            top_bar: Color32::from_rgb(18, 22, 29),
            top_bar_text: Color32::from_rgb(226, 230, 238),
            top_bar_muted: Color32::from_rgb(138, 147, 166),
            top_button_bg: Color32::from_rgb(23, 28, 37),
            top_button_hover: Color32::from_rgb(29, 35, 46),
            top_button_border: Color32::from_rgb(42, 49, 64),
            bg: Color32::from_rgb(14, 17, 22),
            panel: Color32::from_rgb(18, 22, 29),
            panel_alt: Color32::from_rgb(23, 28, 37),
            overlay: Color32::from_rgb(29, 35, 46),
            border: Color32::from_rgb(29, 35, 46),
            border_strong: Color32::from_rgb(42, 49, 64),
            input_border: Color32::from_rgb(102, 112, 130),
            text: Color32::from_rgb(226, 230, 238),
            text_muted: Color32::from_rgb(169, 177, 194),
            text_faint: Color32::from_rgb(138, 147, 166),
            accent: Color32::from_rgb(85, 97, 236),
            accent_hover: Color32::from_rgb(74, 84, 214),
            accent_fg: Color32::from_rgb(149, 159, 248),
            accent_soft: Color32::from_rgb(23, 27, 48),
            success: Color32::from_rgb(52, 211, 153),
            danger: Color32::from_rgb(242, 109, 109),
            modified: Color32::from_rgb(245, 166, 35),
            add_bg: Color32::from_rgb(19, 40, 38),
            add_gutter: Color32::from_rgb(23, 64, 53),
            add_fg: Color32::from_rgb(52, 211, 153),
            del_bg: Color32::from_rgb(41, 28, 32),
            del_gutter: Color32::from_rgb(69, 39, 43),
            del_fg: Color32::from_rgb(242, 109, 109),
            hunk_bg: Color32::from_rgb(23, 27, 48),
            hunk_fg: Color32::from_rgb(149, 159, 248),
            selection: Color32::from_rgb(26, 31, 57),
            hover: Color32::from_rgb(23, 28, 37),
            input_bg: Color32::from_rgb(23, 28, 37),
            button_bg: Color32::from_rgb(23, 28, 37),
            button_hover: Color32::from_rgb(29, 35, 46),
            disabled_bg: Color32::from_rgb(29, 35, 46),
            disabled_text: Color32::from_rgb(138, 147, 166),
            diff_gutter_text: Color32::from_rgb(169, 177, 194),
        }
    }
}

pub fn apply_style(ctx: &egui::Context, palette: &Palette) {
    let mut visuals = if palette.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };

    visuals.panel_fill = palette.bg;
    visuals.window_fill = palette.overlay;
    visuals.extreme_bg_color = palette.input_bg;
    visuals.faint_bg_color = palette.panel;
    visuals.window_stroke = Stroke::new(1.0_f32, palette.border_strong);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.window_shadow = Shadow {
        offset: [0, 8],
        blur: 36,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if palette.dark { 130 } else { 38 }),
    };
    visuals.selection.bg_fill = palette.selection;
    visuals.selection.stroke = Stroke::new(1.0_f32, palette.accent);
    visuals.hyperlink_color = palette.accent_fg;
    visuals.weak_text_color = Some(palette.text_faint);
    visuals.warn_fg_color = palette.modified;
    visuals.error_fg_color = palette.danger;

    visuals.widgets.noninteractive.bg_fill = palette.bg;
    visuals.widgets.noninteractive.weak_bg_fill = palette.panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.border_strong);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.noninteractive.expansion = 0.0;

    visuals.widgets.inactive.bg_fill = palette.button_bg;
    visuals.widgets.inactive.weak_bg_fill = palette.button_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
    visuals.widgets.inactive.expansion = 0.0;

    visuals.widgets.hovered.bg_fill = palette.button_hover;
    visuals.widgets.hovered.weak_bg_fill = palette.button_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.border_strong);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
    visuals.widgets.hovered.expansion = 0.0;

    visuals.widgets.active.bg_fill = palette.accent_soft;
    visuals.widgets.active.weak_bg_fill = palette.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, palette.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);
    visuals.widgets.active.expansion = 0.0;

    visuals.widgets.open.bg_fill = palette.button_hover;
    visuals.widgets.open.weak_bg_fill = palette.button_hover;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, palette.border_strong);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.open.corner_radius = CornerRadius::same(6);
    visuals.widgets.open.expansion = 0.0;

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.interact_size.y = 30.0;
    style.spacing.scroll.floating = true;
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating_width = 5.0;
    style.spacing.scroll.bar_inner_margin = 4.0;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(13.5, FontFamily::Proportional));
    style
        .text_styles
        .insert(TextStyle::Button, medium_font(13.0));
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(11.5, FontFamily::Proportional),
    );
    style
        .text_styles
        .insert(TextStyle::Heading, semibold_font(17.0));
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(12.5, FontFamily::Monospace),
    );
    ctx.set_style(style);
}

pub fn on_color(background: Color32) -> Color32 {
    let linear = |value: u8| {
        let channel = f32::from(value) / 255.0;
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * linear(background.r())
        + 0.7152 * linear(background.g())
        + 0.0722 * linear(background.b());
    let dark = Color32::from_rgb(14, 17, 22);
    let dark_luminance =
        0.2126 * linear(dark.r()) + 0.7152 * linear(dark.g()) + 0.0722 * linear(dark.b());
    let white_contrast = 1.05 / (luminance + 0.05);
    let dark_contrast = (luminance + 0.05) / (dark_luminance + 0.05);
    if white_contrast >= dark_contrast {
        Color32::WHITE
    } else {
        dark
    }
}

pub fn avatar_color(seed: &str) -> Color32 {
    const COLORS: [Color32; 8] = [
        Color32::from_rgb(91, 103, 241),
        Color32::from_rgb(52, 211, 153),
        Color32::from_rgb(124, 58, 237),
        Color32::from_rgb(245, 166, 35),
        Color32::from_rgb(242, 109, 109),
        Color32::from_rgb(34, 211, 238),
        Color32::from_rgb(14, 116, 144),
        Color32::from_rgb(185, 154, 248),
    ];
    let hash = seed.bytes().fold(0u32, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as u32)
    });
    COLORS[(hash as usize) % COLORS.len()]
}
