//! Visual language: a restrained black / white / gray palette, IBM Plex
//! typography and the egui style derived from it.

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke, TextStyle,
    Visuals,
};

use crate::model::ThemeMode;

pub const SIDEBAR_WIDTH: f32 = 268.0;
pub const CONTENT_MAX_WIDTH: f32 = 780.0;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub panel: Color32,
    pub elevated: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub border: Color32,
    pub strong_border: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub code_bg: Color32,
    pub inline_code_bg: Color32,
    pub selection: Color32,
    pub syn_keyword: Color32,
    pub syn_string: Color32,
    pub syn_number: Color32,
    pub syn_comment: Color32,
    pub syn_type: Color32,
    pub syn_function: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            dark: true,
            bg: Color32::from_rgb(0x0A, 0x0A, 0x0B),
            panel: Color32::from_rgb(0x0F, 0x0F, 0x12),
            elevated: Color32::from_rgb(0x17, 0x17, 0x1A),
            hover: Color32::from_rgb(0x1E, 0x1E, 0x22),
            active: Color32::from_rgb(0x27, 0x27, 0x2C),
            text: Color32::from_rgb(0xEC, 0xEC, 0xEE),
            muted: Color32::from_rgb(0x8C, 0x8C, 0x95),
            faint: Color32::from_rgb(0x60, 0x60, 0x68),
            border: Color32::from_rgb(0x23, 0x23, 0x27),
            strong_border: Color32::from_rgb(0x33, 0x33, 0x39),
            accent: Color32::from_rgb(0xF2, 0xF2, 0xF5),
            on_accent: Color32::from_rgb(0x0A, 0x0A, 0x0B),
            danger: Color32::from_rgb(0xE2, 0x7D, 0x7D),
            success: Color32::from_rgb(0x7C, 0xC0, 0x92),
            warning: Color32::from_rgb(0xD8, 0xB0, 0x72),
            code_bg: Color32::from_rgb(0x11, 0x11, 0x14),
            inline_code_bg: Color32::from_rgb(0x1F, 0x1F, 0x24),
            selection: Color32::from_rgb(0x2C, 0x3A, 0x5A),
            syn_keyword: Color32::from_rgb(0xA9, 0xA2, 0xE0),
            syn_string: Color32::from_rgb(0x9C, 0xC6, 0xA6),
            syn_number: Color32::from_rgb(0xD7, 0xBD, 0x92),
            syn_comment: Color32::from_rgb(0x67, 0x67, 0x70),
            syn_type: Color32::from_rgb(0x8C, 0xC2, 0xCF),
            syn_function: Color32::from_rgb(0xD3, 0xC6, 0xA4),
        }
    }

    pub fn light() -> Self {
        Self {
            dark: false,
            bg: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            panel: Color32::from_rgb(0xFA, 0xFA, 0xFA),
            elevated: Color32::from_rgb(0xF4, 0xF4, 0xF5),
            hover: Color32::from_rgb(0xEF, 0xEF, 0xF1),
            active: Color32::from_rgb(0xE7, 0xE7, 0xEA),
            text: Color32::from_rgb(0x11, 0x11, 0x13),
            muted: Color32::from_rgb(0x68, 0x68, 0x70),
            faint: Color32::from_rgb(0x9B, 0x9B, 0xA3),
            border: Color32::from_rgb(0xE6, 0xE6, 0xE9),
            strong_border: Color32::from_rgb(0xD4, 0xD4, 0xD9),
            accent: Color32::from_rgb(0x11, 0x11, 0x13),
            on_accent: Color32::from_rgb(0xFF, 0xFF, 0xFF),
            danger: Color32::from_rgb(0xB4, 0x3B, 0x3B),
            success: Color32::from_rgb(0x2F, 0x7A, 0x4B),
            warning: Color32::from_rgb(0x8F, 0x64, 0x14),
            code_bg: Color32::from_rgb(0xF7, 0xF7, 0xF8),
            inline_code_bg: Color32::from_rgb(0xF0, 0xF0, 0xF2),
            selection: Color32::from_rgb(0xD8, 0xE2, 0xF8),
            syn_keyword: Color32::from_rgb(0x6D, 0x4F, 0xB8),
            syn_string: Color32::from_rgb(0x2F, 0x7A, 0x4B),
            syn_number: Color32::from_rgb(0x9A, 0x6B, 0x1F),
            syn_comment: Color32::from_rgb(0x9B, 0x9B, 0xA3),
            syn_type: Color32::from_rgb(0x2A, 0x6E, 0x86),
            syn_function: Color32::from_rgb(0x7A, 0x4C, 0x2A),
        }
    }

    pub fn for_mode(mode: ThemeMode) -> Self {
        let dark = match mode {
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
            ThemeMode::System => crate::platform::system_prefers_dark(),
        };
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn rgba(&self, color: Color32, alpha: u8) -> Color32 {
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
    }
}

/// Font sizes for one scale factor.
#[derive(Clone, Copy, Debug)]
pub struct Sizes {
    pub base: f32,
    pub small: f32,
    pub tiny: f32,
    pub heading: f32,
    pub mono: f32,
}

impl Sizes {
    pub fn new(scale: f32) -> Self {
        let s = scale.clamp(0.85, 1.4);
        Self {
            base: (15.0 * s).round(),
            small: (13.0 * s).round(),
            tiny: (11.5 * s).round(),
            heading: (20.0 * s).round(),
            mono: (13.0 * s).round(),
        }
    }

    pub fn heading_at(&self, level: u8) -> f32 {
        match level {
            1 => (26.0 * self.base / 15.0).round(),
            2 => (22.0 * self.base / 15.0).round(),
            3 => (19.0 * self.base / 15.0).round(),
            4 => (17.0 * self.base / 15.0).round(),
            _ => self.base,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub palette: Palette,
    pub sizes: Sizes,
}

pub const FAMILY_SEMIBOLD: &str = "semibold";
pub const FAMILY_MEDIUM: &str = "medium";

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let sans_regular = FontData::from_static(include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf"));
    let sans_medium = FontData::from_static(include_bytes!("../assets/fonts/IBMPlexSans-Medium.ttf"));
    let sans_semibold =
        FontData::from_static(include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf"));
    let sans_bold = FontData::from_static(include_bytes!("../assets/fonts/IBMPlexSans-Bold.ttf"));
    let sans_italic = FontData::from_static(include_bytes!("../assets/fonts/IBMPlexSans-Italic.ttf"));
    let mono_regular = FontData::from_static(include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf"));
    let mono_medium = FontData::from_static(include_bytes!("../assets/fonts/IBMPlexMono-Medium.ttf"));

    fonts
        .font_data
        .insert("plex-regular".into(), sans_regular.into());
    fonts
        .font_data
        .insert("plex-medium".into(), sans_medium.into());
    fonts
        .font_data
        .insert("plex-semibold".into(), sans_semibold.into());
    fonts.font_data.insert("plex-bold".into(), sans_bold.into());
    fonts
        .font_data
        .insert("plex-italic".into(), sans_italic.into());
    fonts
        .font_data
        .insert("mono-regular".into(), mono_regular.into());
    fonts
        .font_data
        .insert("mono-medium".into(), mono_medium.into());

    let mut proportional = vec!["plex-regular".to_owned()];
    proportional.extend(fonts.families[&FontFamily::Proportional].clone());

    let mut monospace = vec!["mono-regular".to_owned()];
    monospace.extend(fonts.families[&FontFamily::Monospace].clone());

    fonts
        .families
        .insert(FontFamily::Proportional, proportional);
    fonts.families.insert(FontFamily::Monospace, monospace);
    fonts.families.insert(
        FontFamily::Name(FAMILY_MEDIUM.into()),
        precedence(&["plex-medium", "plex-regular"]),
    );
    fonts.families.insert(
        FontFamily::Name(FAMILY_SEMIBOLD.into()),
        precedence(&["plex-semibold", "plex-regular"]),
    );
    fonts.families.insert(
        FontFamily::Name("bold".into()),
        precedence(&["plex-bold", "plex-semibold"]),
    );
    fonts.families.insert(
        FontFamily::Name("italic".into()),
        precedence(&["plex-italic", "plex-regular"]),
    );

    ctx.set_fonts(fonts);
}

fn precedence(names: &[&str]) -> Vec<String> {
    let mut list: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    list.push("plex-regular".to_string());
    list
}

/// Build the egui visuals + text styles for a palette and font scale.
pub fn build(ctx: &egui::Context, palette: &Palette, sizes: &Sizes) {
    let mut style = (*ctx.style()).clone();

    style.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(sizes.heading, FontFamily::Name(FAMILY_SEMIBOLD.into())),
        ),
        (
            TextStyle::Body,
            FontId::new(sizes.base, FontFamily::Proportional),
        ),
        (
            TextStyle::Button,
            FontId::new(sizes.base, FontFamily::Name(FAMILY_MEDIUM.into())),
        ),
        (
            TextStyle::Small,
            FontId::new(sizes.small, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(sizes.mono, FontFamily::Monospace),
        ),
    ]
    .into();

    let mut visuals = if palette.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.override_text_color = Some(palette.text);
    visuals.panel_fill = palette.panel;
    visuals.window_fill = palette.elevated;
    visuals.faint_bg_color = palette.hover;
    visuals.extreme_bg_color = palette.elevated;
    visuals.code_bg_color = palette.inline_code_bg;
    visuals.hyperlink_color = palette.text;
    visuals.error_fg_color = palette.danger;
    visuals.warn_fg_color = palette.warning;
    visuals.selection.bg_fill = palette.selection;
    visuals.selection.stroke = Stroke::new(1.0_f32, palette.text);
    visuals.window_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.window_rounding = Rounding::same(14.0_f32);
    visuals.menu_rounding = Rounding::same(10.0_f32);
    visuals.widgets.noninteractive.bg_fill = palette.panel;
    visuals.widgets.noninteractive.weak_bg_fill = palette.panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.noninteractive.rounding = Rounding::same(8.0_f32);
    visuals.widgets.inactive.bg_fill = palette.elevated;
    visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::TRANSPARENT);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.inactive.rounding = Rounding::same(8.0_f32);
    visuals.widgets.hovered.bg_fill = palette.hover;
    visuals.widgets.hovered.weak_bg_fill = palette.hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.border);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.hovered.rounding = Rounding::same(8.0_f32);
    visuals.widgets.active.bg_fill = palette.active;
    visuals.widgets.active.weak_bg_fill = palette.active;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, palette.strong_border);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, palette.text);
    visuals.widgets.active.rounding = Rounding::same(8.0_f32);
    visuals.widgets.open.bg_fill = palette.elevated;
    visuals.widgets.open.weak_bg_fill = palette.elevated;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, palette.text);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.menu_margin = egui::Margin::same(6.0_f32);
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.floating = true;

    ctx.set_style(style);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_scale_is_clamped_and_ordered() {
        let small = Sizes::new(0.85);
        let large = Sizes::new(1.4);
        assert!(small.base < large.base);
        assert!(small.tiny <= small.small);
        assert!(Sizes::new(9.0).base <= 23.0);
    }

    #[test]
    fn palettes_have_distinct_backgrounds() {
        let dark = Palette::dark();
        let light = Palette::light();
        assert!(dark.dark && !light.dark);
        assert_ne!(dark.bg, light.bg);
        assert_eq!(dark.code_bg.r(), 0x11);
    }
}
