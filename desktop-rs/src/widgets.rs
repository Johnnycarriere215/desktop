use std::f32::consts::PI;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Margin, Painter, Pos2, Rect, Response, RichText,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::config::GitHubUser;
use crate::git_ops::{ChangeKind, DiffKind, DiffView};
use crate::theme::{self, Palette};

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Repo,
    Branch,
    Chevron,
    Fetch,
    ArrowUp,
    ArrowDown,
    Upload,
    User,
    Lock,
    Clock,
    Close,
    File,
    Warning,
    Plus,
    Minus,
    Check,
    UserPlus,
}

pub fn split_path(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(index) => (&path[index + 1..], &path[..index]),
        None => (path, ""),
    }
}

pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    if max_chars <= 1 {
        return "…".to_string();
    }
    let mut shortened: String = text.chars().take(max_chars - 1).collect();
    shortened.push('…');
    shortened
}

pub fn text_width(ui: &Ui, text: &str, font: &FontId) -> f32 {
    ui.ctx().fonts(|fonts| {
        fonts
            .layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE)
            .size()
            .x
    })
}

pub fn truncate_to_width(ui: &Ui, text: &str, max_width: f32, font: &FontId) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let measure = |value: &str| text_width(ui, value, font);
    if measure(text) <= max_width {
        return text.to_string();
    }
    if measure("…") > max_width {
        return String::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    while low < high {
        let mid = (low + high).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push('…');
        if measure(&candidate) <= max_width {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut result: String = chars[..low].iter().collect();
    result.push('…');
    result
}

pub fn paint_icon(painter: &Painter, center: Pos2, icon: Icon, color: Color32, size: f32) {
    let s = size;
    let stroke = Stroke::new(1.5_f32, color);
    match icon {
        Icon::Repo => {
            let body =
                Rect::from_center_size(center + Vec2::new(0.0, s * 0.08), Vec2::new(s, s * 0.72));
            let tab = Rect::from_min_size(
                Pos2::new(body.left(), body.top() - s * 0.18),
                Vec2::new(s * 0.44, s * 0.2),
            );
            painter.rect_stroke(tab, CornerRadius::same(1), stroke, StrokeKind::Inside);
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Inside);
        }
        Icon::Branch => {
            let r = (s * 0.16).clamp(1.8, 4.0);
            let p1 = center + Vec2::new(-s * 0.26, -s * 0.30);
            let p2 = center + Vec2::new(-s * 0.26, s * 0.32);
            let p3 = center + Vec2::new(s * 0.28, -s * 0.30);
            painter.circle_stroke(p1, r, stroke);
            painter.circle_stroke(p2, r, stroke);
            painter.circle_stroke(p3, r, stroke);
            painter.line_segment([p1 + Vec2::new(0.0, r), p2 - Vec2::new(0.0, r)], stroke);
            painter.add(egui::Shape::line(
                vec![
                    p2 - Vec2::new(0.0, r),
                    center + Vec2::new(-s * 0.26, s * 0.04),
                    center + Vec2::new(s * 0.28, s * 0.04),
                    p3 + Vec2::new(0.0, r),
                ],
                stroke,
            ));
        }
        Icon::Chevron => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    center + Vec2::new(-s * 0.42, -s * 0.22),
                    center + Vec2::new(s * 0.42, -s * 0.22),
                    center + Vec2::new(0.0, s * 0.30),
                ],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Fetch => {
            let radius = s * 0.33;
            for (start_deg, end_deg) in [(-158.0_f32, -18.0_f32), (22.0, 162.0)] {
                let mut points = Vec::new();
                for i in 0..=14 {
                    let fraction = i as f32 / 14.0;
                    let angle = (start_deg + (end_deg - start_deg) * fraction).to_radians();
                    points.push(center + Vec2::new(angle.cos(), angle.sin()) * radius);
                }
                let end = *points.last().unwrap();
                let prev = points[points.len() - 2];
                let dir = (end - prev).normalized();
                let side = Vec2::new(-dir.y, dir.x);
                painter.line_segment([end, end - dir * s * 0.26 + side * s * 0.21], stroke);
                painter.line_segment([end, end - dir * s * 0.26 - side * s * 0.21], stroke);
                painter.add(egui::Shape::line(points, stroke));
            }
        }
        Icon::UserPlus => {
            painter.circle_stroke(center + Vec2::new(-s * 0.12, -s * 0.20), s * 0.19, stroke);
            let mut points = Vec::new();
            for i in 0..=10 {
                let angle = PI + (i as f32 / 10.0) * PI;
                points.push(
                    center
                        + Vec2::new(
                            -s * 0.12 + angle.cos() * s * 0.34,
                            s * 0.42 + angle.sin() * s * 0.34,
                        ),
                );
            }
            painter.add(egui::Shape::line(points, stroke));
            painter.line_segment(
                [
                    center + Vec2::new(s * 0.20, s * 0.08),
                    center + Vec2::new(s * 0.48, s * 0.08),
                ],
                Stroke::new(1.3_f32, color),
            );
            painter.line_segment(
                [
                    center + Vec2::new(s * 0.34, -s * 0.06),
                    center + Vec2::new(s * 0.34, s * 0.22),
                ],
                Stroke::new(1.3_f32, color),
            );
        }
        Icon::ArrowUp => {
            painter.line_segment(
                [
                    center + Vec2::new(0.0, s * 0.34),
                    center + Vec2::new(0.0, -s * 0.34),
                ],
                stroke,
            );
            painter.add(egui::Shape::line(
                vec![
                    center + Vec2::new(-s * 0.24, -s * 0.10),
                    center + Vec2::new(0.0, -s * 0.34),
                    center + Vec2::new(s * 0.24, -s * 0.10),
                ],
                stroke,
            ));
        }
        Icon::ArrowDown => {
            painter.line_segment(
                [
                    center + Vec2::new(0.0, -s * 0.34),
                    center + Vec2::new(0.0, s * 0.34),
                ],
                stroke,
            );
            painter.add(egui::Shape::line(
                vec![
                    center + Vec2::new(-s * 0.24, s * 0.10),
                    center + Vec2::new(0.0, s * 0.34),
                    center + Vec2::new(s * 0.24, s * 0.10),
                ],
                stroke,
            ));
        }
        Icon::Upload => {
            painter.line_segment(
                [
                    center + Vec2::new(0.0, s * 0.16),
                    center + Vec2::new(0.0, -s * 0.32),
                ],
                stroke,
            );
            painter.add(egui::Shape::line(
                vec![
                    center + Vec2::new(-s * 0.22, -s * 0.10),
                    center + Vec2::new(0.0, -s * 0.32),
                    center + Vec2::new(s * 0.22, -s * 0.10),
                ],
                stroke,
            ));
            painter.add(egui::Shape::line(
                vec![
                    center + Vec2::new(-s * 0.34, s * 0.12),
                    center + Vec2::new(-s * 0.34, s * 0.34),
                    center + Vec2::new(s * 0.34, s * 0.34),
                    center + Vec2::new(s * 0.34, s * 0.12),
                ],
                stroke,
            ));
        }
        Icon::User => {
            painter.circle_stroke(center + Vec2::new(0.0, -s * 0.20), s * 0.20, stroke);
            let mut points = Vec::new();
            for i in 0..=10 {
                let angle = PI + (i as f32 / 10.0) * PI;
                points.push(
                    center + Vec2::new(angle.cos() * s * 0.38, s * 0.40 + angle.sin() * s * 0.36),
                );
            }
            painter.add(egui::Shape::line(points, stroke));
        }
        Icon::Lock => {
            let body = Rect::from_center_size(
                center + Vec2::new(0.0, s * 0.14),
                Vec2::new(s * 0.68, s * 0.54),
            );
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Inside);
            let mut points = Vec::new();
            for i in 0..=10 {
                let angle = PI + (i as f32 / 10.0) * PI;
                points.push(
                    center + Vec2::new(angle.cos() * s * 0.24, -s * 0.08 + angle.sin() * s * 0.26),
                );
            }
            painter.add(egui::Shape::line(points, stroke));
            painter.line_segment(
                [
                    center + Vec2::new(-s * 0.24, -s * 0.08),
                    center + Vec2::new(-s * 0.24, s * 0.02),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    center + Vec2::new(s * 0.24, -s * 0.08),
                    center + Vec2::new(s * 0.24, s * 0.02),
                ],
                stroke,
            );
        }
        Icon::Clock => {
            painter.circle_stroke(center, s * 0.38, stroke);
            painter.line_segment([center, center + Vec2::new(0.0, -s * 0.22)], stroke);
            painter.line_segment([center, center + Vec2::new(s * 0.17, s * 0.08)], stroke);
        }
        Icon::Close => {
            painter.line_segment(
                [
                    center + Vec2::new(-s * 0.28, -s * 0.28),
                    center + Vec2::new(s * 0.28, s * 0.28),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    center + Vec2::new(s * 0.28, -s * 0.28),
                    center + Vec2::new(-s * 0.28, s * 0.28),
                ],
                stroke,
            );
        }
        Icon::File => {
            let rect = Rect::from_center_size(center, Vec2::new(s * 0.62, s * 0.82));
            painter.rect_stroke(rect, CornerRadius::same(2), stroke, StrokeKind::Inside);
            let fold = s * 0.20;
            painter.line_segment(
                [
                    Rect::from_min_size(rect.min, Vec2::new(rect.width(), fold)).right_top(),
                    Rect::from_min_size(rect.min, Vec2::new(rect.width(), fold)).right_bottom(),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.right() - fold, rect.top()),
                    Pos2::new(rect.right() - fold, rect.top() + fold),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.right() - fold, rect.top() + fold),
                    Pos2::new(rect.right(), rect.top() + fold),
                ],
                stroke,
            );
        }
        Icon::Warning => {
            painter.add(egui::Shape::line(
                vec![
                    center + Vec2::new(0.0, -s * 0.38),
                    center + Vec2::new(s * 0.40, s * 0.32),
                    center + Vec2::new(-s * 0.40, s * 0.32),
                    center + Vec2::new(0.0, -s * 0.38),
                ],
                stroke,
            ));
            painter.line_segment(
                [
                    center + Vec2::new(0.0, -s * 0.12),
                    center + Vec2::new(0.0, s * 0.10),
                ],
                stroke,
            );
            painter.circle_filled(center + Vec2::new(0.0, s * 0.22), s * 0.055, color);
        }
        Icon::Plus => {
            painter.line_segment(
                [
                    center + Vec2::new(-s * 0.32, 0.0),
                    center + Vec2::new(s * 0.32, 0.0),
                ],
                Stroke::new(2.0_f32, color),
            );
            painter.line_segment(
                [
                    center + Vec2::new(0.0, -s * 0.32),
                    center + Vec2::new(0.0, s * 0.32),
                ],
                Stroke::new(2.0_f32, color),
            );
        }
        Icon::Minus => {
            painter.line_segment(
                [
                    center + Vec2::new(-s * 0.32, 0.0),
                    center + Vec2::new(s * 0.32, 0.0),
                ],
                Stroke::new(2.0_f32, color),
            );
        }
        Icon::Check => {
            painter.add(egui::Shape::line(
                vec![
                    center + Vec2::new(-s * 0.30, s * 0.02),
                    center + Vec2::new(-s * 0.08, s * 0.24),
                    center + Vec2::new(s * 0.34, -s * 0.24),
                ],
                Stroke::new(2.0_f32, color),
            ));
        }
    }
}

pub fn paint_spinner(painter: &Painter, center: Pos2, radius: f32, color: Color32, time: f64) {
    let start = time as f32 * 4.5;
    let mut points = Vec::new();
    for i in 0..=14 {
        let angle = start + (i as f32 / 14.0) * PI * 1.45;
        points.push(center + Vec2::new(angle.cos(), angle.sin()) * radius);
    }
    painter.add(egui::Shape::line(points, Stroke::new(2.0_f32, color)));
    let end_angle = start + PI * 1.45;
    let end = center + Vec2::new(end_angle.cos(), end_angle.sin()) * radius;
    painter.circle_filled(end, 1.4, color);
}

pub fn paint_avatar(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    user: Option<&GitHubUser>,
    on_dark: bool,
    p: &Palette,
    hovered: bool,
) {
    if let Some(user) = user {
        let color = theme::avatar_color(&user.login);
        painter.circle_filled(center, radius, color);
        let initial = user
            .display_name()
            .chars()
            .next()
            .unwrap_or('G')
            .to_uppercase()
            .next()
            .unwrap_or('G')
            .to_string();
        painter.text(
            center,
            Align2::CENTER_CENTER,
            initial,
            FontId::proportional(radius * 0.95),
            theme::on_color(color),
        );
    } else {
        let fill = if on_dark {
            if hovered {
                p.top_button_hover
            } else {
                p.top_button_bg
            }
        } else if hovered {
            p.button_hover
        } else {
            p.panel_alt
        };
        painter.circle_filled(center, radius, fill);
        painter.circle_stroke(center, radius, Stroke::new(1.0_f32, p.border_strong));
        let icon_color = if on_dark {
            p.top_bar_text
        } else {
            p.text_muted
        };
        paint_icon(painter, center, Icon::User, icon_color, radius * 1.35);
    }
}

pub fn paint_logo(painter: &Painter, center: Pos2, radius: f32, logo: egui::TextureId) {
    let rect = Rect::from_center_size(center, Vec2::splat(radius * 2.0));
    painter.image(
        logo,
        rect,
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

pub fn draw_checkbox(
    painter: &Painter,
    rect: Rect,
    checked: bool,
    partial: bool,
    p: &Palette,
    hovered: bool,
) {
    let radius = CornerRadius::same(3);
    if checked || partial {
        painter.rect_filled(rect, radius, p.accent);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, p.accent),
            StrokeKind::Inside,
        );
        if partial {
            painter.line_segment(
                [
                    Pos2::new(rect.left() + 4.0, rect.center().y),
                    Pos2::new(rect.right() - 4.0, rect.center().y),
                ],
                Stroke::new(1.8_f32, Color32::WHITE),
            );
        } else {
            paint_icon(painter, rect.center(), Icon::Check, Color32::WHITE, 11.0);
        }
    } else {
        let fill = if hovered { p.panel_alt } else { p.input_bg };
        painter.rect_filled(rect, radius, fill);
        painter.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0_f32, if hovered { p.accent } else { p.input_border }),
            StrokeKind::Inside,
        );
    }
}

pub fn draw_file_status(painter: &Painter, center: Pos2, kind: &ChangeKind, p: &Palette) {
    paint_icon(painter, center, Icon::File, p.text_muted, 19.0);
    let badge_color = match kind {
        ChangeKind::Added | ChangeKind::Untracked => p.success,
        ChangeKind::Deleted => p.danger,
        ChangeKind::Modified => p.modified,
        ChangeKind::Renamed => p.accent,
        ChangeKind::Conflicted => p.danger,
    };
    let badge = center + Vec2::new(6.0, 6.0);
    let glyph = theme::on_color(badge_color);
    painter.circle_filled(badge, 5.2, p.bg);
    painter.circle_filled(badge, 4.5, badge_color);
    match kind {
        ChangeKind::Added | ChangeKind::Untracked => {
            paint_icon(painter, badge, Icon::Plus, glyph, 6.0);
        }
        ChangeKind::Deleted => {
            paint_icon(painter, badge, Icon::Minus, glyph, 6.0);
        }
        ChangeKind::Modified => {
            painter.circle_filled(badge, 1.7, glyph);
        }
        ChangeKind::Renamed => {
            painter.line_segment(
                [badge + Vec2::new(-2.2, 0.0), badge + Vec2::new(2.2, 0.0)],
                Stroke::new(1.4_f32, glyph),
            );
        }
        ChangeKind::Conflicted => {
            painter.line_segment(
                [badge + Vec2::new(0.0, -2.3), badge + Vec2::new(0.0, 0.8)],
                Stroke::new(1.6_f32, glyph),
            );
            painter.circle_filled(badge + Vec2::new(0.0, 2.4), 0.9, glyph);
        }
    }
}

pub fn checkbox(ui: &mut Ui, checked: &mut bool, label: &str, p: &Palette) -> Response {
    let width = ui.available_width().max(20.0);
    let font = FontId::proportional(13.0);
    let label = truncate_to_width(ui, label, (width - 26.0).max(12.0), &font);
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
    let cb_rect = Rect::from_min_size(
        Pos2::new(rect.left(), rect.center().y - 8.0),
        Vec2::splat(16.0),
    );
    draw_checkbox(
        ui.painter(),
        cb_rect,
        *checked,
        false,
        p,
        response.hovered(),
    );
    let clip = Rect::from_min_max(
        Pos2::new(rect.left() + 24.0, rect.top()),
        Pos2::new(rect.right(), rect.bottom()),
    );
    ui.painter().with_clip_rect(clip).text(
        Pos2::new(rect.left() + 24.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        p.text,
    );
    if response.clicked() {
        *checked = !*checked;
        response.mark_changed();
    }
    response
}

pub fn radio_button(ui: &mut Ui, selected: bool, label: &str, p: &Palette) -> Response {
    let font = theme::medium_font(13.0);
    let full_width = text_width(ui, label, &font);
    let width = (24.0 + full_width + 2.0).min(ui.available_width().max(24.0));
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::click());
    let center = Pos2::new(rect.left() + 8.0, rect.center().y);
    let hovered = response.hovered();
    if selected {
        ui.painter()
            .circle_filled(center, 7.0, if hovered { p.accent_hover } else { p.accent });
        ui.painter().circle_filled(center, 2.7, Color32::WHITE);
    } else {
        ui.painter().circle_filled(center, 7.0, p.input_bg);
        ui.painter().circle_stroke(
            center,
            7.0,
            Stroke::new(1.0_f32, if hovered { p.accent } else { p.input_border }),
        );
    }
    let label = truncate_to_width(ui, label, (width - 22.0).max(0.0), &font);
    ui.painter().text(
        Pos2::new(rect.left() + 22.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        p.text,
    );
    response
}

pub fn input_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.input_bg)
        .stroke(Stroke::new(1.0_f32, p.input_border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 5))
}

pub fn paint_toolbar_selector(
    ui: &Ui,
    rect: Rect,
    label: &str,
    value: &str,
    icon: Icon,
    highlighted: bool,
    hovered: bool,
    p: &Palette,
) {
    let painter = ui.painter();
    if highlighted {
        painter.rect_filled(rect, CornerRadius::same(5), p.selector_bg);
        painter.rect_stroke(
            rect,
            CornerRadius::same(5),
            Stroke::new(1.5_f32, p.selector_border),
            StrokeKind::Inside,
        );
    } else if hovered {
        painter.rect_filled(rect, CornerRadius::same(5), p.top_button_hover);
    }
    paint_icon(
        painter,
        Pos2::new(rect.left() + 18.0, rect.center().y),
        icon,
        if highlighted {
            p.top_bar_text
        } else {
            p.top_bar_muted
        },
        16.0,
    );
    let text_left = rect.left() + 32.0;
    let value_font = theme::medium_font(9.5);
    let value = truncate_to_width(ui, value, (rect.width() - 54.0).max(24.0), &value_font);
    let clip = Rect::from_min_max(
        Pos2::new(text_left, rect.top()),
        Pos2::new(rect.right() - 20.0, rect.bottom()),
    );
    let clipped = painter.with_clip_rect(clip);
    clipped.text(
        Pos2::new(text_left, rect.center().y - 6.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(8.4),
        p.top_bar_muted,
    );
    clipped.text(
        Pos2::new(text_left, rect.center().y + 5.5),
        Align2::LEFT_CENTER,
        value,
        value_font,
        p.top_bar_text,
    );
    paint_icon(
        painter,
        Pos2::new(rect.right() - 13.0, rect.center().y + 0.5),
        Icon::Chevron,
        p.top_bar_muted,
        8.0,
    );
}

pub fn paint_toolbar_action(
    ui: &Ui,
    rect: Rect,
    label: &str,
    subtitle: &str,
    icon: Icon,
    enabled: bool,
    hovered: bool,
    p: &Palette,
) {
    let painter = ui.painter();
    if enabled && hovered {
        painter.rect_filled(rect, CornerRadius::same(5), p.top_button_hover);
    }
    paint_icon(
        painter,
        Pos2::new(rect.left() + 17.0, rect.center().y),
        icon,
        if enabled {
            p.top_bar_text
        } else {
            p.top_bar_muted
        },
        17.0,
    );
    let text_left = rect.left() + 32.0;
    let title_font = theme::medium_font(10.0);
    let title = truncate_to_width(ui, label, (rect.width() - 40.0).max(24.0), &title_font);
    let clip = Rect::from_min_max(
        Pos2::new(text_left, rect.top()),
        Pos2::new(rect.right() - 8.0, rect.bottom()),
    );
    let clipped = painter.with_clip_rect(clip);
    if subtitle.is_empty() {
        clipped.text(
            Pos2::new(text_left, rect.center().y),
            Align2::LEFT_CENTER,
            title,
            title_font,
            if enabled {
                p.top_bar_text
            } else {
                p.top_bar_muted
            },
        );
    } else {
        clipped.text(
            Pos2::new(text_left, rect.center().y - 5.5),
            Align2::LEFT_CENTER,
            title,
            title_font,
            if enabled {
                p.top_bar_text
            } else {
                p.top_bar_muted
            },
        );
        let sub_font = FontId::proportional(9.0);
        let subtitle = truncate_to_width(ui, subtitle, (rect.width() - 40.0).max(24.0), &sub_font);
        clipped.text(
            Pos2::new(text_left, rect.center().y + 5.5),
            Align2::LEFT_CENTER,
            subtitle,
            sub_font,
            p.top_bar_muted,
        );
    }
}

pub fn paint_gradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

pub fn commit_button(
    ui: &mut Ui,
    width: f32,
    height: f32,
    branch: &str,
    enabled: bool,
    p: &Palette,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hovered = enabled && response.hovered();
    let fill = if !enabled {
        p.primary_disabled_bg
    } else if hovered {
        p.accent_hover
    } else {
        p.accent
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(4), fill);
    let prefix = "Commit to ";
    let regular = FontId::proportional(10.0);
    let bold = theme::semibold_font(10.0);
    let prefix_width = text_width(ui, prefix, &regular);
    let branch_width = text_width(ui, branch, &bold);
    let total = prefix_width + branch_width;
    let mut x = rect.center().x - total / 2.0;
    let color = if enabled {
        Color32::WHITE
    } else {
        p.primary_disabled_text
    };
    let clipped = painter.with_clip_rect(rect.shrink2(Vec2::new(6.0, 0.0)));
    clipped.text(
        Pos2::new(x, rect.center().y),
        Align2::LEFT_CENTER,
        prefix,
        regular,
        color,
    );
    x += prefix_width;
    clipped.text(
        Pos2::new(x, rect.center().y),
        Align2::LEFT_CENTER,
        branch,
        bold,
        color,
    );
    response
}

pub fn menu_item(
    ui: &mut Ui,
    width: f32,
    label: &str,
    shortcut: &str,
    enabled: bool,
    p: &Palette,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 27.0), Sense::click());
    let hovered = enabled && response.hovered();
    let painter = ui.painter();
    if hovered {
        painter.rect_filled(rect, CornerRadius::same(4), p.selection);
    }
    let shortcut_width = if shortcut.is_empty() {
        0.0
    } else {
        let font = FontId::proportional(11.0);
        let shortcut = truncate_to_width(ui, shortcut, (width * 0.5).max(20.0), &font);
        let w = text_width(ui, &shortcut, &font);
        painter.text(
            Pos2::new(rect.right() - 10.0, rect.center().y),
            Align2::RIGHT_CENTER,
            shortcut,
            font,
            p.text_faint,
        );
        w + 16.0
    };
    let label_font = FontId::proportional(12.5);
    let label = truncate_to_width(
        ui,
        label,
        (width - shortcut_width - 22.0).max(20.0),
        &label_font,
    );
    painter.text(
        Pos2::new(rect.left() + 10.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        label_font,
        if enabled { p.text } else { p.disabled_text },
    );
    response
}

pub fn paint_no_changes_illustration(painter: &Painter, rect: Rect, p: &Palette) {
    let stroke = Stroke::new(1.0_f32, p.text_muted);
    let thin = Stroke::new(0.8_f32, p.text_muted);
    let s = rect.width() / 62.0;
    let origin = rect.left_top();
    let pt = |x: f32, y: f32| origin + Vec2::new(x * s, y * s);
    // Ground shadow
    painter.add(egui::Shape::ellipse_filled(
        pt(36.0, 58.0),
        Vec2::new(25.0 * s, 4.0 * s),
        p.card_button_bg,
    ));
    // Back right box
    painter.add(egui::Shape::closed_line(
        vec![
            pt(35.0, 34.0),
            pt(52.0, 29.0),
            pt(61.0, 33.0),
            pt(61.0, 55.0),
            pt(52.0, 59.0),
            pt(35.0, 55.0),
        ],
        stroke,
    ));
    painter.line_segment([pt(35.0, 34.0), pt(46.0, 38.0)], thin);
    painter.line_segment([pt(46.0, 38.0), pt(61.0, 33.0)], thin);
    painter.line_segment([pt(46.0, 38.0), pt(46.0, 59.0)], thin);
    painter.line_segment([pt(52.0, 29.0), pt(44.0, 31.0)], thin);
    painter.line_segment([pt(36.0, 42.0), pt(43.0, 45.0)], thin);
    painter.line_segment([pt(36.0, 49.0), pt(43.0, 52.0)], thin);
    // Left box
    painter.add(egui::Shape::closed_line(
        vec![
            pt(11.0, 33.0),
            pt(27.0, 30.0),
            pt(35.0, 35.0),
            pt(35.0, 55.0),
            pt(25.0, 59.0),
            pt(11.0, 54.0),
        ],
        stroke,
    ));
    painter.line_segment([pt(11.0, 33.0), pt(21.0, 37.0)], thin);
    painter.line_segment([pt(21.0, 37.0), pt(35.0, 35.0)], thin);
    painter.line_segment([pt(21.0, 37.0), pt(21.0, 58.0)], thin);
    painter.line_segment([pt(12.0, 41.0), pt(19.0, 44.0)], thin);
    painter.line_segment([pt(12.0, 47.0), pt(19.0, 50.0)], thin);
    painter.line_segment([pt(27.0, 30.0), pt(25.0, 56.0)], thin);
    // Small center box
    painter.add(egui::Shape::closed_line(
        vec![
            pt(25.0, 42.0),
            pt(33.0, 40.0),
            pt(41.0, 44.0),
            pt(41.0, 58.0),
            pt(33.0, 61.0),
            pt(25.0, 57.0),
        ],
        stroke,
    ));
    painter.line_segment([pt(25.0, 42.0), pt(32.0, 45.0)], thin);
    painter.line_segment([pt(32.0, 45.0), pt(41.0, 44.0)], thin);
    painter.line_segment([pt(32.0, 45.0), pt(32.0, 60.0)], thin);
    // Floating papers
    painter.add(egui::Shape::closed_line(
        vec![
            pt(34.0, 10.0),
            pt(40.0, 15.0),
            pt(44.0, 12.0),
            pt(42.0, 6.0),
            pt(38.0, 10.0),
        ],
        thin,
    ));
    painter.line_segment([pt(40.0, 15.0), pt(41.0, 10.0)], thin);
    painter.add(egui::Shape::closed_line(
        vec![
            pt(14.0, 20.0),
            pt(21.0, 18.0),
            pt(23.0, 22.0),
            pt(18.0, 24.0),
            pt(16.0, 22.0),
        ],
        thin,
    ));
    painter.line_segment([pt(18.0, 24.0), pt(19.0, 21.0)], thin);
    painter.add(egui::Shape::closed_line(
        vec![
            pt(51.0, 22.0),
            pt(58.0, 18.0),
            pt(60.0, 22.0),
            pt(54.0, 25.0),
        ],
        thin,
    ));
}

pub fn action_button(
    ui: &mut Ui,
    label: &str,
    width: f32,
    height: f32,
    primary: bool,
    enabled: bool,
    p: &Palette,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hovered = enabled && response.hovered();
    let font = theme::medium_font(13.0);
    let label = truncate_to_width(ui, label, (width - 20.0).max(12.0), &font);
    let fill = if primary {
        if !enabled {
            p.primary_disabled_bg
        } else if hovered {
            p.accent_hover
        } else {
            p.accent
        }
    } else if !enabled {
        p.disabled_bg
    } else if hovered {
        p.button_hover
    } else {
        p.button_bg
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(6), fill);
    if !primary && enabled {
        painter.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0_f32, p.border_strong),
            StrokeKind::Inside,
        );
    }
    let text_color = if primary {
        if !enabled {
            p.primary_disabled_text
        } else {
            Color32::WHITE
        }
    } else if !enabled {
        p.disabled_text
    } else {
        p.text
    };
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        text_color,
    );
    response
}

pub fn welcome_button(
    ui: &mut Ui,
    width: f32,
    label: &str,
    icon: Icon,
    primary: bool,
    p: &Palette,
) -> Response {
    let height = 40.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hovered = response.hovered();
    let font = theme::medium_font(13.0);
    let label = truncate_to_width(ui, label, (width - 54.0).max(24.0), &font);
    let fill = if primary {
        if hovered {
            p.accent_hover
        } else {
            p.accent
        }
    } else if hovered {
        p.button_hover
    } else {
        p.button_bg
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(6), fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(
            1.0_f32,
            if primary {
                Color32::TRANSPARENT
            } else {
                p.border_strong
            },
        ),
        StrokeKind::Inside,
    );
    let color = if primary { Color32::WHITE } else { p.text };
    paint_icon(
        painter,
        Pos2::new(rect.left() + 20.0, rect.center().y),
        icon,
        if primary {
            Color32::WHITE
        } else {
            p.text_muted
        },
        17.0,
    );
    let clip = Rect::from_min_max(
        Pos2::new(rect.left() + 40.0, rect.top()),
        Pos2::new(rect.right() - 12.0, rect.bottom()),
    );
    painter.with_clip_rect(clip).text(
        Pos2::new(rect.left() + 40.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        color,
    );
    response
}

pub fn menu_row(
    ui: &mut Ui,
    width: f32,
    title: &str,
    subtitle: Option<&str>,
    icon: Option<Icon>,
    selected: bool,
    danger: bool,
    p: &Palette,
) -> Response {
    let height = if subtitle.is_some() { 46.0 } else { 34.0 };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let text_left = rect.left() + if icon.is_some() { 36.0 } else { 10.0 };
    let text_width = (rect.right() - 26.0 - text_left).max(20.0);
    let title_font = theme::medium_font(13.0);
    let subtitle_font = FontId::proportional(11.0);
    let title = truncate_to_width(ui, title, text_width, &title_font);
    let subtitle = subtitle.map(|value| truncate_to_width(ui, value, text_width, &subtitle_font));
    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, CornerRadius::same(4), p.selection);
    } else if response.hovered() {
        painter.rect_filled(rect, CornerRadius::same(4), p.hover);
    }
    if let Some(icon) = icon {
        paint_icon(
            painter,
            Pos2::new(rect.left() + 18.0, rect.center().y),
            icon,
            if danger { p.danger } else { p.text_muted },
            16.0,
        );
    }
    let title_color = if danger { p.danger } else { p.text };
    let clip = Rect::from_min_max(
        Pos2::new(text_left, rect.top()),
        Pos2::new(rect.right() - 26.0, rect.bottom()),
    );
    let clipped = painter.with_clip_rect(clip);
    if let Some(subtitle) = subtitle {
        clipped.text(
            Pos2::new(text_left, rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            title,
            title_font,
            title_color,
        );
        clipped.text(
            Pos2::new(text_left, rect.center().y + 8.0),
            Align2::LEFT_CENTER,
            subtitle,
            subtitle_font,
            p.text_muted,
        );
    } else {
        clipped.text(
            Pos2::new(text_left, rect.center().y),
            Align2::LEFT_CENTER,
            title,
            title_font,
            title_color,
        );
    }
    if selected {
        paint_icon(
            painter,
            Pos2::new(rect.right() - 16.0, rect.center().y),
            Icon::Check,
            p.accent_fg,
            13.0,
        );
    }
    response
}

pub fn section_label(ui: &mut Ui, text: &str, p: &Palette) {
    ui.label(
        RichText::new(text)
            .size(10.5)
            .family(theme::semibold_family())
            .color(p.text_faint),
    );
}

pub fn error_box(ui: &mut Ui, message: &str, p: &Palette) {
    egui::Frame::new()
        .fill(p.del_bg)
        .stroke(Stroke::new(1.0_f32, p.del_gutter))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 2.0).max(100.0));
            ui.add(egui::Label::new(
                RichText::new(message).size(12.5).color(p.del_fg),
            ));
        });
}

pub fn info_box(ui: &mut Ui, message: &str, p: &Palette) {
    egui::Frame::new()
        .fill(p.panel_alt)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 2.0).max(100.0));
            ui.add(egui::Label::new(
                RichText::new(message).size(12.5).color(p.text_muted),
            ));
        });
}

pub fn busy_row(ui: &mut Ui, message: &str, p: &Palette) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::hover());
        let time = ui.input(|input| input.time);
        paint_spinner(ui.painter(), rect.center(), 7.0, p.accent, time);
        ui.label(RichText::new(message).size(12.5).color(p.text_muted));
    });
}

pub fn empty_state(ui: &mut Ui, icon: Icon, title: &str, subtitle: &str, p: &Palette) {
    let size = ui.available_size();
    let width = size.x.max(120.0);
    let height = size.y.max(120.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter();
    let center = rect.center() + Vec2::new(0.0, -20.0);
    painter.circle_filled(center + Vec2::new(0.0, -22.0), 34.0, p.panel_alt);
    paint_icon(
        painter,
        center + Vec2::new(0.0, -22.0),
        icon,
        p.text_faint,
        36.0,
    );
    painter.text(
        center + Vec2::new(0.0, 30.0),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(16.0),
        p.text,
    );
    painter.text(
        center + Vec2::new(0.0, 52.0),
        Align2::CENTER_CENTER,
        subtitle,
        FontId::proportional(12.5),
        p.text_muted,
    );
}

pub fn diff_header_ui(
    ui: &mut Ui,
    path: &str,
    kind_label: Option<&str>,
    diff: &DiffView,
    p: &Palette,
) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(0), p.bg);
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0_f32, p.border),
    );
    paint_icon(
        painter,
        Pos2::new(rect.left() + 22.0, rect.center().y),
        Icon::File,
        p.text_muted,
        19.0,
    );
    let (file_name, folder) = split_path(path);
    let text_left = rect.left() + 42.0;
    let stat_font = FontId::proportional(12.5);
    let kind_font = FontId::proportional(12.0);
    let show_stats = !diff.binary && !diff.too_large && diff.error.is_none();
    let mut right = rect.right() - 14.0;
    let mut right_bound = right;
    if show_stats {
        if diff.deletions > 0 {
            let text = format!("-{}", diff.deletions);
            painter.text(
                Pos2::new(right, rect.center().y),
                Align2::RIGHT_CENTER,
                &text,
                stat_font.clone(),
                p.danger,
            );
            let label_width = text_width(ui, &text, &stat_font);
            right_bound = right - label_width;
            right -= label_width + 10.0;
        }
        if diff.additions > 0 {
            let text = format!("+{}", diff.additions);
            painter.text(
                Pos2::new(right, rect.center().y),
                Align2::RIGHT_CENTER,
                &text,
                stat_font.clone(),
                p.success,
            );
            let label_width = text_width(ui, &text, &stat_font);
            right_bound = right - label_width;
            right -= label_width + 12.0;
        }
    }
    if let Some(label) = kind_label {
        let color = match label {
            "Added" => p.success,
            "Deleted" => p.danger,
            "Modified" => p.modified,
            "Renamed" => p.accent_fg,
            "Conflicted" => p.danger,
            _ => p.text_muted,
        };
        let label_width = text_width(ui, label, &kind_font);
        painter.circle_filled(
            Pos2::new(right - label_width - 9.0, rect.center().y),
            3.2,
            color,
        );
        painter.text(
            Pos2::new(right, rect.center().y),
            Align2::RIGHT_CENTER,
            label,
            kind_font,
            p.text_muted,
        );
        right_bound = right - label_width - 12.4;
    }

    let has_right =
        kind_label.is_some() || (show_stats && (diff.additions > 0 || diff.deletions > 0));
    let path_right = if has_right {
        (right_bound - 12.0).max(text_left + 12.0)
    } else {
        rect.right() - 14.0
    };
    let path_width = (path_right - text_left).max(0.0);
    let path_font = FontId::proportional(13.5);
    let full_path = if folder.is_empty() {
        file_name.to_string()
    } else {
        format!("{folder}/{file_name}")
    };
    let fitted_path = truncate_to_width(ui, &full_path, path_width, &path_font);
    let clip = Rect::from_min_max(
        Pos2::new(text_left, rect.top()),
        Pos2::new(path_right.max(text_left), rect.bottom()),
    );
    let clipped = painter.with_clip_rect(clip);
    if folder.is_empty() || fitted_path != full_path {
        clipped.text(
            Pos2::new(text_left, rect.center().y),
            Align2::LEFT_CENTER,
            fitted_path,
            path_font,
            p.text,
        );
    } else {
        let folder_text = format!("{folder}/");
        let folder_width = text_width(ui, &folder_text, &path_font);
        clipped.text(
            Pos2::new(text_left, rect.center().y),
            Align2::LEFT_CENTER,
            folder_text,
            path_font.clone(),
            p.text_muted,
        );
        clipped.text(
            Pos2::new(text_left + folder_width, rect.center().y),
            Align2::LEFT_CENTER,
            file_name,
            path_font,
            p.text,
        );
    }
}

pub fn diff_body_ui(ui: &mut Ui, diff: &DiffView, p: &Palette) {
    if let Some(error) = &diff.error {
        empty_state(ui, Icon::Warning, "Could not load diff", error, p);
        return;
    }
    if diff.too_large {
        empty_state(
            ui,
            Icon::File,
            "This file is too large to preview",
            "Open the file in your editor to review it.",
            p,
        );
        return;
    }
    if diff.binary {
        empty_state(
            ui,
            Icon::File,
            "Binary file",
            "This file cannot be shown as text.",
            p,
        );
        return;
    }
    if diff.lines.is_empty() {
        if diff.empty_file {
            empty_state(
                ui,
                Icon::File,
                "This file is empty",
                "There are no lines to show.",
                p,
            );
        } else {
            empty_state(
                ui,
                Icon::File,
                "No text changes",
                "Select another file to review its diff.",
                p,
            );
        }
        return;
    }

    if diff.truncated {
        egui::Frame::new()
            .fill(p.hunk_bg)
            .inner_margin(Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("This diff is long. Only the first 5,000 lines are shown.")
                        .size(11.5)
                        .color(p.hunk_fg),
                );
            });
    }

    let row_height = 19.0;
    let old_gutter = 42.0;
    let new_gutter = 42.0;
    let sign_width = 16.0;
    let text_left = old_gutter + new_gutter + sign_width + 6.0;
    let monospace = FontId::monospace(12.0);
    let mono_small = FontId::monospace(10.5);
    let content_width =
        ((diff.max_chars.max(40) as f32) * text_width(ui, "0", &monospace) + text_left + 24.0)
            .max(ui.available_width().max(200.0));

    egui::ScrollArea::both()
        .id_salt("main_diff_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, row_height, diff.lines.len(), |ui, range| {
            for index in range {
                let line = &diff.lines[index];
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(content_width, row_height), Sense::hover());
                let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
                if line.kind == DiffKind::Hunk {
                    painter.rect_filled(rect, CornerRadius::same(0), p.hunk_bg);
                    painter.text(
                        Pos2::new(rect.left() + 10.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        &line.text,
                        FontId::monospace(11.0),
                        p.hunk_fg,
                    );
                    continue;
                }

                let (bg, gutter_bg, sign_color, sign) = match line.kind {
                    DiffKind::Add => (p.add_bg, p.add_gutter, p.add_fg, "+"),
                    DiffKind::Delete => (p.del_bg, p.del_gutter, p.del_fg, "-"),
                    _ => (p.bg, p.bg, p.text_muted, " "),
                };
                if line.kind != DiffKind::Context {
                    painter.rect_filled(rect, CornerRadius::same(0), bg);
                }
                let old_rect = Rect::from_min_max(
                    rect.min,
                    Pos2::new(rect.left() + old_gutter, rect.bottom()),
                );
                let new_rect = Rect::from_min_max(
                    Pos2::new(rect.left() + old_gutter, rect.top()),
                    Pos2::new(rect.left() + old_gutter + new_gutter, rect.bottom()),
                );
                if line.kind != DiffKind::Context {
                    painter.rect_filled(old_rect, CornerRadius::same(0), gutter_bg);
                    painter.rect_filled(new_rect, CornerRadius::same(0), gutter_bg);
                }
                if let Some(number) = line.old {
                    painter.text(
                        Pos2::new(old_rect.right() - 8.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        number.to_string(),
                        mono_small.clone(),
                        p.diff_gutter_text,
                    );
                }
                if let Some(number) = line.new {
                    painter.text(
                        Pos2::new(new_rect.right() - 8.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        number.to_string(),
                        mono_small.clone(),
                        p.diff_gutter_text,
                    );
                }
                if line.kind != DiffKind::Context {
                    painter.text(
                        Pos2::new(rect.left() + old_gutter + new_gutter + 5.0, rect.center().y),
                        Align2::CENTER_CENTER,
                        sign,
                        FontId::monospace(12.5),
                        sign_color,
                    );
                }
                let text = line.text.replace('\t', "    ");
                painter.text(
                    Pos2::new(rect.left() + text_left, rect.center().y),
                    Align2::LEFT_CENTER,
                    text,
                    monospace.clone(),
                    p.text,
                );
            }
        });
}

pub fn paint_welcome_illustration(painter: &Painter, rect: Rect, p: &Palette) {
    let card_size = Vec2::new(rect.width() * 0.88, rect.height() * 0.84);
    let card = Rect::from_center_size(rect.center(), card_size);
    let card_radius = CornerRadius::same(12);
    painter.rect_filled(
        card.translate(Vec2::new(0.0, 7.0)),
        card_radius,
        Color32::from_rgba_unmultiplied(0, 0, 0, if p.dark { 80 } else { 28 }),
    );
    painter.rect_filled(card, card_radius, p.panel);

    let top_height = 32.0;
    let top_rect = Rect::from_min_size(card.min, Vec2::new(card.width(), top_height));
    painter.rect_filled(
        top_rect,
        CornerRadius {
            nw: 12,
            ne: 12,
            sw: 0,
            se: 0,
        },
        p.top_bar,
    );
    let title_pill = Rect::from_center_size(top_rect.center(), Vec2::new(58.0, 6.0));
    painter.rect_filled(title_pill, CornerRadius::same(3), p.border_strong);
    for index in 0..3 {
        painter.circle_filled(
            Pos2::new(
                top_rect.left() + 16.0 + index as f32 * 13.0,
                top_rect.center().y,
            ),
            3.0,
            p.text_faint,
        );
    }

    let body = Rect::from_min_max(
        Pos2::new(card.left(), top_rect.bottom()),
        card.right_bottom(),
    );
    let side_width = (card.width() * 0.34).clamp(78.0, 116.0);
    let side = Rect::from_min_size(body.min, Vec2::new(side_width, body.height()));
    painter.rect_filled(
        side,
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: 12,
            se: 0,
        },
        p.panel_alt,
    );
    painter.line_segment(
        [side.right_top(), side.right_bottom()],
        Stroke::new(1.0_f32, p.border_strong),
    );

    let row_colors = [
        p.success, p.modified, p.danger, p.accent, p.success, p.modified,
    ];
    let commit_button = Rect::from_min_size(
        Pos2::new(side.left() + 12.0, side.bottom() - 34.0),
        Vec2::new(side.width() - 24.0, 22.0),
    );
    let list_bottom = commit_button.top() - 12.0;
    let mut row_y = side.top() + 20.0;
    let mut row_index = 0usize;
    while row_y <= list_bottom {
        painter.circle_filled(
            Pos2::new(side.left() + 16.0, row_y),
            3.2,
            row_colors[row_index % row_colors.len()],
        );
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(side.left() + 27.0, row_y - 3.0),
                Vec2::new(
                    (side.width() - 42.0) * (0.56 + (row_index % 3) as f32 * 0.11),
                    6.0,
                ),
            ),
            CornerRadius::same(3),
            p.border_strong,
        );
        row_y += 24.0;
        row_index += 1;
    }
    painter.rect_filled(commit_button, CornerRadius::same(5), p.accent);
    let button_label = Rect::from_center_size(
        commit_button.center(),
        Vec2::new(commit_button.width() * 0.52, 3.0),
    );
    painter.rect_filled(button_label, CornerRadius::same(2), Color32::WHITE);

    let diff_area = Rect::from_min_max(Pos2::new(side.right(), body.top()), card.right_bottom());
    let line_specs = [
        (DiffKind::Context, 0.42, false),
        (DiffKind::Delete, 0.68, true),
        (DiffKind::Context, 0.38, false),
        (DiffKind::Add, 0.62, true),
        (DiffKind::Add, 0.48, true),
        (DiffKind::Context, 0.55, false),
        (DiffKind::Delete, 0.36, true),
        (DiffKind::Context, 0.60, false),
        (DiffKind::Add, 0.45, true),
        (DiffKind::Context, 0.50, false),
    ];
    let row_height = 15.0;
    let mut diff_y = diff_area.top() + 20.0;
    let mut line_index = 0usize;
    while diff_y + row_height / 2.0 <= diff_area.bottom() - 10.0 {
        let (kind, ratio, indented) = line_specs[line_index % line_specs.len()];
        let row = Rect::from_min_size(
            Pos2::new(diff_area.left() + 10.0, diff_y - row_height / 2.0),
            Vec2::new((diff_area.width() - 20.0).max(20.0), row_height),
        );
        let row_bg = match kind {
            DiffKind::Add => Some(p.add_bg),
            DiffKind::Delete => Some(p.del_bg),
            _ => None,
        };
        if let Some(bg) = row_bg {
            painter.rect_filled(row, CornerRadius::same(3), bg);
        }
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(row.left() + 8.0, diff_y - 2.0),
                Vec2::new(9.0, 4.0),
            ),
            CornerRadius::same(2),
            p.border_strong,
        );
        let bar_color = match kind {
            DiffKind::Add => p.success,
            DiffKind::Delete => p.danger,
            _ => p.border_strong,
        };
        let bar_start = row.left() + 26.0 + if indented { 10.0 } else { 0.0 };
        let bar_width = (row.right() - bar_start - 8.0).max(12.0) * ratio;
        painter.rect_filled(
            Rect::from_min_size(
                Pos2::new(bar_start, diff_y - 3.0),
                Vec2::new(bar_width, 6.0),
            ),
            CornerRadius::same(3),
            bar_color,
        );
        diff_y += 20.0;
        line_index += 1;
    }

    painter.line_segment(
        [top_rect.left_bottom(), top_rect.right_bottom()],
        Stroke::new(1.0_f32, p.border_strong),
    );
    painter.rect_stroke(
        card,
        card_radius,
        Stroke::new(1.0_f32, p.border_strong),
        StrokeKind::Inside,
    );
}
