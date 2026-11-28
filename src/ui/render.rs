//! Draw parsed markdown with egui.

use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align, Color32, FontFamily, FontId, Label, Layout, RichText, Rounding, Stroke,
    TextFormat, TextWrapMode,
};

use super::highlight::{tokenize, Token};
use super::markdown::{Block, ListItem, Span};
use crate::theme::{Theme, FAMILY_MEDIUM, FAMILY_SEMIBOLD};

#[derive(Clone, Debug, PartialEq)]
pub enum MarkdownAction {
    CopyCode(String),
    OpenLink(String),
}

/// Draw every block, collecting copy/link actions for the caller.
pub fn render_blocks(ui: &mut egui::Ui, blocks: &[Block], theme: &Theme) -> Vec<MarkdownAction> {
    let mut actions = Vec::new();
    for block in blocks {
        render_block(ui, block, theme, &mut actions);
    }
    actions
}

fn render_block(
    ui: &mut egui::Ui,
    block: &Block,
    theme: &Theme,
    actions: &mut Vec<MarkdownAction>,
) {
    match block {
        Block::Paragraph(spans) => {
            render_spans(ui, spans, theme, theme.sizes.base, theme.palette.text, None);
            let links = collect_links(spans);
            if !links.is_empty() {
                ui.add_space(2.0);
                render_link_row(ui, &links, theme, actions);
            }
        }
        Block::Heading { level, spans } => {
            let size = theme.sizes.heading_at(*level);
            ui.add_space(if *level <= 2 { 6.0 } else { 4.0 });
            render_spans(
                ui,
                spans,
                theme,
                size,
                theme.palette.text,
                Some(FAMILY_SEMIBOLD),
            );
            ui.add_space(2.0);
        }
        Block::Code { lang, code } => render_code(ui, lang, code, theme, actions),
        Block::List { ordered: _, items } => {
            for item in items {
                render_list_item(ui, item, theme);
            }
        }
        Block::Quote(inner) => {
            ui.add_space(2.0);
            ui.horizontal_top(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(2.0, ui.available_height().max(8.0)), egui::Sense::hover());
                ui.painter().rect_filled(rect, Rounding::same(1.0_f32), theme.palette.border);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    for block in inner {
                        render_block(ui, block, theme, actions);
                    }
                });
            });
            ui.add_space(4.0);
        }
        Block::Rule => {
            ui.add_space(6.0);
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, Rounding::ZERO, theme.palette.border);
            ui.add_space(6.0);
        }
        Block::Table { header, rows } => render_table(ui, header, rows, theme),
    }
}

fn render_spans(
    ui: &mut egui::Ui,
    spans: &[Span],
    theme: &Theme,
    size: f32,
    color: Color32,
    family: Option<&str>,
) {
    if spans.is_empty() {
        return;
    }
    let job = inline_job(spans, theme, size, color, family, ui.available_width());
    ui.add(
        Label::new(job)
            .selectable(true)
            .wrap_mode(TextWrapMode::Wrap),
    );
}

fn inline_job(
    spans: &[Span],
    theme: &Theme,
    size: f32,
    color: Color32,
    family: Option<&str>,
    wrap_width: f32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    job.wrap.break_anywhere = false;
    for span in spans {
        let mut format = TextFormat::default();
        format.font_id = FontId::new(size, font_family(span, family));
        format.color = if span.style.link.is_some() {
            theme.palette.text
        } else {
            color
        };
        format.italics = span.style.italic;
        if span.style.code {
            format.font_id = FontId::new(size * 0.94, FontFamily::Monospace);
            format.background = theme.palette.inline_code_bg;
            format.color = theme.palette.text;
        }
        if span.style.strike {
            format.strikethrough = Stroke::new(1.0_f32, theme.palette.muted);
        }
        if span.style.link.is_some() {
            format.underline = Stroke::new(1.0_f32, theme.palette.muted);
        }
        job.append(&span.text, 0.0, format);
    }
    job
}

fn font_family(span: &Span, override_family: Option<&str>) -> FontFamily {
    if span.style.code {
        return FontFamily::Monospace;
    }
    if let Some(name) = override_family {
        return FontFamily::Name(name.into());
    }
    if span.style.bold {
        FontFamily::Name("bold".into())
    } else if span.style.italic {
        FontFamily::Name("italic".into())
    } else {
        FontFamily::Proportional
    }
}

fn collect_links(spans: &[Span]) -> Vec<(String, String)> {
    let mut links = Vec::new();
    for span in spans {
        if let Some(url) = &span.style.link {
            let label = if span.text.trim().is_empty() {
                url.clone()
            } else {
                span.text.clone()
            };
            if !links.iter().any(|(_, u)| u == url) {
                links.push((label, url.clone()));
            }
        }
    }
    links
}

fn render_link_row(
    ui: &mut egui::Ui,
    links: &[(String, String)],
    theme: &Theme,
    actions: &mut Vec<MarkdownAction>,
) {
    ui.horizontal_wrapped(|ui| {
        for (label, url) in links {
            let text = RichText::new(format!("↗ {label}"))
                .size(theme.sizes.small)
                .color(theme.palette.muted);
            let response = ui.add(egui::Button::new(text).frame(false));
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.on_hover_text(url).clicked() {
                actions.push(MarkdownAction::OpenLink(url.clone()));
            }
        }
    });
}

fn render_list_item(ui: &mut egui::Ui, item: &ListItem, theme: &Theme) {
    ui.horizontal_top(|ui| {
        ui.add_space(4.0 + item.depth as f32 * 16.0);
        let marker_width = 20.0;
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(marker_width, theme.sizes.base * 1.5),
            egui::Sense::hover(),
        );
        ui.painter().text(
            rect.right_top() - egui::vec2(4.0, 0.0),
            egui::Align2::RIGHT_TOP,
            &item.marker,
            FontId::new(theme.sizes.base, FontFamily::Name(FAMILY_MEDIUM.into())),
            theme.palette.muted,
        );
        let job = inline_job(
            &item.spans,
            theme,
            theme.sizes.base,
            theme.palette.text,
            None,
            (ui.available_width() - 8.0).max(80.0),
        );
        ui.add(Label::new(job).selectable(true).wrap_mode(TextWrapMode::Wrap));
    });
    ui.add_space(2.0);
}

fn render_code(
    ui: &mut egui::Ui,
    lang: &str,
    code: &str,
    theme: &Theme,
    actions: &mut Vec<MarkdownAction>,
) {
    ui.add_space(4.0);
    let palette = theme.palette;
    egui::Frame::none()
        .fill(palette.code_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .rounding(Rounding::same(10.0_f32))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Header: language + copy.
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                let language = if lang.is_empty() { "code" } else { lang };
                ui.label(
                    RichText::new(language)
                        .size(theme.sizes.tiny)
                        .color(palette.faint)
                        .family(FontFamily::Name(FAMILY_MEDIUM.into())),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(8.0);
                    let copy = RichText::new("Copy")
                        .size(theme.sizes.tiny)
                        .color(palette.muted);
                    let response = ui.add(egui::Button::new(copy).frame(false));
                    if response.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if response.clicked() {
                        actions.push(MarkdownAction::CopyCode(code.to_string()));
                    }
                });
            });
            let (line, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), 1.0),
                egui::Sense::hover(),
            );
            ui.painter().rect_filled(line, Rounding::ZERO, palette.border);
            ui.add_space(8.0);

            egui::ScrollArea::horizontal()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add_space(12.0);
                    let mut job = LayoutJob::default();
                    job.wrap.max_width = f32::INFINITY;
                    let truncated = code.chars().count() > 60_000;
                    if truncated {
                        job.append(
                            &code.chars().take(60_000).collect::<String>(),
                            0.0,
                            TextFormat {
                                font_id: FontId::new(theme.sizes.mono, FontFamily::Monospace),
                                color: palette.text,
                                ..Default::default()
                            },
                        );
                    } else {
                        for (kind, text) in tokenize(lang, code) {
                            job.append(
                                &text,
                                0.0,
                                TextFormat {
                                    font_id: FontId::new(theme.sizes.mono, FontFamily::Monospace),
                                    color: token_color(kind, theme),
                                    ..Default::default()
                                },
                            );
                        }
                    }
                    ui.add(
                        Label::new(job)
                            .selectable(true)
                            .wrap_mode(TextWrapMode::Extend),
                    );
                    ui.add_space(2.0);
                });
            ui.add_space(8.0);
        });
    ui.add_space(6.0);
}

fn token_color(token: Token, theme: &Theme) -> Color32 {
    let p = theme.palette;
    match token {
        Token::Plain => p.text,
        Token::Keyword => p.syn_keyword,
        Token::Str => p.syn_string,
        Token::Num => p.syn_number,
        Token::Comment => p.syn_comment,
        Token::Type => p.syn_type,
        Token::Function => p.syn_function,
    }
}

fn render_table(ui: &mut egui::Ui, header: &[String], rows: &[Vec<String>], theme: &Theme) {
    let columns = header.len().max(1);
    ui.add_space(4.0);
    egui::Frame::none()
        .stroke(Stroke::new(1.0_f32, theme.palette.border))
        .rounding(Rounding::same(8.0_f32))
        .show(ui, |ui| {
            egui::Grid::new(egui::Id::new(("md-table", header.len(), rows.len())))
                .num_columns(columns)
                .spacing([18.0, 6.0])
                .show(ui, |ui| {
                    for (index, cell) in header.iter().enumerate() {
                        ui.label(
                            RichText::new(cell)
                                .size(theme.sizes.small)
                                .color(theme.palette.text)
                                .family(FontFamily::Name(FAMILY_SEMIBOLD.into())),
                        );
                        if index + 1 == columns {
                            ui.end_row();
                        }
                    }
                    for row in rows {
                        for (index, cell) in row.iter().enumerate() {
                            ui.label(
                                RichText::new(cell)
                                    .size(theme.sizes.small)
                                    .color(theme.palette.muted),
                            );
                            if index + 1 == columns {
                                ui.end_row();
                            }
                        }
                    }
                });
        });
    ui.add_space(6.0);
}
