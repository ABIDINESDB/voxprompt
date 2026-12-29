use crate::fonts::FONT_SEMIBOLD;
use crate::theme::{Palette, ThemeId};
use egui::{
    Align, Color32, CornerRadius, FontFamily, FontId, Layout, Painter, Pos2, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};

/// Crisp vector icons drawn directly via egui::Painter — zero broken Unicode glyphs.
#[derive(Debug, Clone, Copy)]
pub enum Icon {
    Play,
    Pause,
    Reset,
    Mic,
    Eye,
    EyeOff,
    Mirror,
    Pin,
    Overlay,
    Sliders,
    Plus,
    Close,
    Trash,
    Grip,
}

pub fn draw_icon(painter: &Painter, center: Pos2, size: f32, icon: Icon, color: Color32) {
    let r = size * 0.5;
    let stroke = Stroke::new((size * 0.115).max(1.2), color);
    match icon {
        Icon::Play => {
            let pts = vec![
                Pos2::new(center.x - r * 0.42, center.y - r * 0.62),
                Pos2::new(center.x + r * 0.65, center.y),
                Pos2::new(center.x - r * 0.42, center.y + r * 0.62),
            ];
            painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Pause => {
            let bw = (r * 0.42).max(2.2);
            let bh = r * 1.18;
            let gap = r * 0.24;
            let left = Rect::from_center_size(Pos2::new(center.x - gap - bw * 0.5, center.y), Vec2::new(bw, bh));
            let right = Rect::from_center_size(Pos2::new(center.x + gap + bw * 0.5, center.y), Vec2::new(bw, bh));
            painter.rect_filled(left, CornerRadius::same(1), color);
            painter.rect_filled(right, CornerRadius::same(1), color);
        }
        Icon::Reset => {
            // 270-degree arc + crisp arrow head
            let arc_r = r * 0.72;
            let steps = 16;
            let start = -0.35 * std::f32::consts::PI;
            let sweep = 1.55 * std::f32::consts::PI;
            let mut pts = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let a = start + sweep * (i as f32 / steps as f32);
                pts.push(Pos2::new(center.x + arc_r * a.cos(), center.y + arc_r * a.sin()));
            }
            painter.add(Shape::line(pts, stroke));
            let tip = Pos2::new(center.x + arc_r * start.cos(), center.y + arc_r * start.sin());
            painter.line_segment([tip, Pos2::new(tip.x - r * 0.42, tip.y - r * 0.14)], stroke);
            painter.line_segment([tip, Pos2::new(tip.x - r * 0.08, tip.y - r * 0.46)], stroke);
        }
        Icon::Mic => {
            let cap = Rect::from_center_size(Pos2::new(center.x, center.y - r * 0.22), Vec2::new(r * 0.66, r * 1.0));
            painter.rect_stroke(cap, CornerRadius::same((r * 0.35) as u8), stroke, StrokeKind::Middle);
            // U cradle
            let mut pts = Vec::new();
            for i in 0..=10 {
                let a = std::f32::consts::PI * (i as f32 / 10.0);
                pts.push(Pos2::new(center.x + r * 0.62 * a.cos(), center.y - r * 0.05 + r * 0.62 * a.sin()));
            }
            painter.add(Shape::line(pts, stroke));
            painter.line_segment(
                [Pos2::new(center.x, center.y + r * 0.56), Pos2::new(center.x, center.y + r * 0.88)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(center.x - r * 0.36, center.y + r * 0.88), Pos2::new(center.x + r * 0.36, center.y + r * 0.88)],
                stroke,
            );
        }
        Icon::Eye | Icon::EyeOff => {
            let mut top = Vec::new();
            let mut bot = Vec::new();
            for i in 0..=12 {
                let t = i as f32 / 12.0;
                let x = center.x + (t - 0.5) * size * 0.94;
                let arch = (t * std::f32::consts::PI).sin() * r * 0.52;
                top.push(Pos2::new(x, center.y - arch));
                bot.push(Pos2::new(x, center.y + arch));
            }
            painter.add(Shape::line(top, stroke));
            painter.add(Shape::line(bot, stroke));
            painter.circle_filled(center, r * 0.22, color);
            if matches!(icon, Icon::EyeOff) {
                painter.line_segment(
                    [Pos2::new(center.x - r * 0.72, center.y + r * 0.72), Pos2::new(center.x + r * 0.72, center.y - r * 0.72)],
                    Stroke::new(stroke.width * 1.15, color),
                );
            }
        }
        Icon::Mirror => {
            // Center vertical axis + left/right opposing triangles
            painter.line_segment(
                [Pos2::new(center.x, center.y - r * 0.85), Pos2::new(center.x, center.y + r * 0.85)],
                stroke,
            );
            let left = vec![
                Pos2::new(center.x - r * 0.26, center.y - r * 0.45),
                Pos2::new(center.x - r * 0.84, center.y + r * 0.45),
                Pos2::new(center.x - r * 0.26, center.y + r * 0.45),
            ];
            let right = vec![
                Pos2::new(center.x + r * 0.26, center.y - r * 0.45),
                Pos2::new(center.x + r * 0.84, center.y + r * 0.45),
                Pos2::new(center.x + r * 0.26, center.y + r * 0.45),
            ];
            painter.add(Shape::convex_polygon(left, color, Stroke::NONE));
            painter.add(Shape::closed_line(right, stroke));
        }
        Icon::Pin => {
            let head = Rect::from_center_size(Pos2::new(center.x, center.y - r * 0.45), Vec2::new(r * 0.78, r * 0.34));
            painter.rect_filled(head, CornerRadius::same(1), color);
            let body = vec![
                Pos2::new(center.x - r * 0.28, center.y - r * 0.28),
                Pos2::new(center.x + r * 0.28, center.y - r * 0.28),
                Pos2::new(center.x + r * 0.44, center.y + r * 0.22),
                Pos2::new(center.x - r * 0.44, center.y + r * 0.22),
            ];
            painter.add(Shape::convex_polygon(body, color, Stroke::NONE));
            painter.line_segment(
                [Pos2::new(center.x, center.y + r * 0.22), Pos2::new(center.x, center.y + r * 0.86)],
                stroke,
            );
        }
        Icon::Overlay => {
            let outer = Rect::from_center_size(center, Vec2::new(r * 1.65, r * 1.25));
            painter.rect_stroke(outer, CornerRadius::same(2), stroke, StrokeKind::Inside);
            let pip = Rect::from_min_size(
                Pos2::new(center.x - r * 0.56, center.y - r * 0.36),
                Vec2::new(r * 1.12, r * 0.42),
            );
            painter.rect_filled(pip, CornerRadius::same(1), color);
        }
        Icon::Sliders => {
            for (idx, knob_x) in [(-0.22, -0.52), (0.30, 0.0), (-0.08, 0.52)] {
                let y = center.y + r * knob_x;
                let line_y = center.y + r * idx;
                let _ = y;
                painter.line_segment(
                    [Pos2::new(center.x - r * 0.78, line_y), Pos2::new(center.x + r * 0.78, line_y)],
                    Stroke::new((size * 0.095).max(1.1), color),
                );
                let kx = center.x + r * match idx {
                    x if x < -0.1 => -0.22,
                    x if x < 0.1 => 0.32,
                    _ => -0.05,
                };
                painter.circle_filled(Pos2::new(kx, line_y), (r * 0.23).max(2.0), color);
            }
        }
        Icon::Plus => {
            painter.line_segment([Pos2::new(center.x - r * 0.65, center.y), Pos2::new(center.x + r * 0.65, center.y)], stroke);
            painter.line_segment([Pos2::new(center.x, center.y - r * 0.65), Pos2::new(center.x, center.y + r * 0.65)], stroke);
        }
        Icon::Close => {
            let d = r * 0.56;
            painter.line_segment([Pos2::new(center.x - d, center.y - d), Pos2::new(center.x + d, center.y + d)], stroke);
            painter.line_segment([Pos2::new(center.x + d, center.y - d), Pos2::new(center.x - d, center.y + d)], stroke);
        }
        Icon::Trash => {
            let lid_y = center.y - r * 0.45;
            painter.line_segment([Pos2::new(center.x - r * 0.65, lid_y), Pos2::new(center.x + r * 0.65, lid_y)], stroke);
            let box_rect = Rect::from_min_max(
                Pos2::new(center.x - r * 0.46, lid_y + r * 0.15),
                Pos2::new(center.x + r * 0.46, center.y + r * 0.72),
            );
            painter.rect_stroke(box_rect, CornerRadius::same(1), stroke, StrokeKind::Middle);
            painter.line_segment([Pos2::new(center.x - r * 0.22, center.y - r * 0.66), Pos2::new(center.x + r * 0.22, center.y - r * 0.66)], stroke);
        }
        Icon::Grip => {
            for dy in [-0.46, 0.0, 0.46] {
                for dx in [-0.28, 0.28] {
                    painter.circle_filled(Pos2::new(center.x + r * dx, center.y + r * dy), (r * 0.14).max(1.2), color);
                }
            }
        }
    }
}

/// Custom 36×20 px tactile toggle switch (replaces raw checkboxes).
pub fn toggle_switch(ui: &mut Ui, on: &mut bool, p: Palette) -> Response {
    let desired = Vec2::new(36.0, 20.0);
    let (rect, mut response) = ui.allocate_exact_size(desired, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }

    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let track_color = lerp_color(p.switch_track_off, p.switch_track_on, t);
    let knob_color = lerp_color(p.switch_knob_off, p.switch_knob_on, t);
    let border_color = if response.hovered() {
        p.border_strong
    } else if *on {
        Color32::TRANSPARENT
    } else {
        p.border_hairline
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        track_color,
        Stroke::new(1.0, border_color),
        StrokeKind::Inside,
    );

    let knob_r = 7.0;
    let knob_x = egui::lerp((rect.left() + 10.0)..=(rect.right() - 10.0), t);
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), knob_r, knob_color);

    response
}

/// Nested-radius segmented control (10 px track, 3 px padding, 7 px active pill).
pub fn segmented_control<T: Copy + PartialEq>(
    ui: &mut Ui,
    id_salt: &str,
    items: &[(T, &str)],
    selected: &mut T,
    p: Palette,
    height: f32,
) -> bool {
    let mut changed = false;
    let pad = 3.0;
    let font = FontId::new(12.0, FontFamily::Name(FONT_SEMIBOLD.into()));

    let widths: Vec<f32> = items
        .iter()
        .map(|(_, label)| {
            let g = ui.painter().layout_no_wrap((*label).to_string(), font.clone(), p.text_primary);
            (g.size().x + 22.0).max(52.0)
        })
        .collect();
    let total_w = widths.iter().sum::<f32>() + pad * 2.0;
    let (track_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::hover());

    ui.painter().rect(
        track_rect,
        CornerRadius::same(9),
        p.bg_base,
        Stroke::new(1.0, p.border_hairline),
        StrokeKind::Inside,
    );

    let mut x = track_rect.left() + pad;
    for (idx, ((value, label), w)) in items.iter().zip(widths.iter()).enumerate() {
        let seg_rect = Rect::from_min_size(
            Pos2::new(x, track_rect.top() + pad),
            Vec2::new(*w, height - pad * 2.0),
        );
        let resp = ui.interact(seg_rect, ui.scope_id().with((id_salt, idx)), Sense::click());
        let active = *selected == *value;
        if resp.clicked() && !active {
            *selected = *value;
            changed = true;
        }

        if active {
            ui.painter().rect(
                seg_rect,
                CornerRadius::same(6),
                p.bg_control,
                Stroke::new(1.0, p.border_strong),
                StrokeKind::Inside,
            );
        } else if resp.hovered() {
            ui.painter()
                .rect_filled(seg_rect, CornerRadius::same(6), p.bg_hover.gamma_multiply(0.5));
        }

        let fg = if active {
            p.text_primary
        } else if resp.hovered() {
            p.text_primary
        } else {
            p.text_secondary
        };
        ui.painter().text(
            seg_rect.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            font.clone(),
            fg,
        );
        x += *w;
    }

    changed
}

/// Crisp hairline slider row with tabular monospace value aligned right.
pub fn slider_row(
    ui: &mut Ui,
    label: &str,
    value_text: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    p: Palette,
) -> bool {
    let mut changed = false;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).size(12.5).color(p.text_primary));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(value_text)
                        .font(FontId::monospace(11.5))
                        .color(p.text_secondary),
                );
            });
        });

        let avail = ui.available_width().max(120.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(avail, 20.0), Sense::click_and_drag());
        let min_v = *range.start();
        let max_v = *range.end();
        let span = (max_v - min_v).max(f32::EPSILON);

        if (resp.dragged() || resp.clicked()) && let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - (rect.left() + 6.0)) / (rect.width() - 12.0).max(1.0)).clamp(0.0, 1.0);
            let new_val = min_v + t * span;
            if (new_val - *value).abs() > 0.0001 {
                *value = new_val;
                changed = true;
            }
        }

        let t = ((*value - min_v) / span).clamp(0.0, 1.0);
        let track_y = rect.center().y;
        let track_left = rect.left() + 6.0;
        let track_right = rect.right() - 6.0;
        let knob_x = egui::lerp(track_left..=track_right, t);

        let track_rect = Rect::from_min_max(
            Pos2::new(track_left, track_y - 2.0),
            Pos2::new(track_right, track_y + 2.0),
        );
        ui.painter()
            .rect_filled(track_rect, CornerRadius::same(2), p.bg_hover);

        let fill_rect = Rect::from_min_max(
            Pos2::new(track_left, track_y - 2.0),
            Pos2::new(knob_x, track_y + 2.0),
        );
        ui.painter()
            .rect_filled(fill_rect, CornerRadius::same(2), p.text_primary);

        let knob_r = if resp.hovered() || resp.dragged() { 7.0 } else { 6.0 };
        ui.painter()
            .circle_filled(Pos2::new(knob_x, track_y), knob_r, p.text_primary);
        ui.painter().circle_stroke(
            Pos2::new(knob_x, track_y),
            knob_r,
            Stroke::new(1.5, p.bg_surface),
        );
    });
    changed
}

/// Tactile monospace keyboard shortcut badge (keycap).
pub fn keycap(ui: &mut Ui, key: &str, p: Palette) {
    let font = FontId::monospace(10.5);
    let galley = ui.painter().layout_no_wrap(key.to_string(), font, p.text_secondary);
    let w = (galley.size().x + 10.0).max(20.0);
    let h = 18.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(4),
        p.bg_control,
        Stroke::new(1.0, p.border_strong),
        StrokeKind::Inside,
    );
    ui.painter().galley(
        Pos2::new(rect.center().x - galley.size().x * 0.5, rect.center().y - galley.size().y * 0.5),
        galley,
        p.text_secondary,
    );
}

/// Hairline-separated setting row: Label + 1-line subtitle left, control right.
pub fn setting_row(
    ui: &mut Ui,
    label: &str,
    subtitle: &str,
    p: Palette,
    control: impl FnOnce(&mut Ui),
) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(label).size(12.5).color(p.text_primary));
            if !subtitle.is_empty() {
                ui.label(RichText::new(subtitle).size(11.0).color(p.text_muted));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), control);
    });
}

/// Crisp 1 px hairline divider respecting the 4/8 px rhythm.
pub fn hairline(ui: &mut Ui, p: Palette, vertical_pad: f32) {
    ui.add_space(vertical_pad);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().max(10.0), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, p.border_hairline);
    ui.add_space(vertical_pad);
}

/// Tactile toolbar button with crisp painted vector icon and optional label.
pub fn tool_button(
    ui: &mut Ui,
    icon: Icon,
    label: Option<&str>,
    active: bool,
    active_tint: Color32,
    p: Palette,
    height: f32,
) -> Response {
    let font = FontId::new(12.0, FontFamily::Name(FONT_SEMIBOLD.into()));
    let icon_size = 13.0;
    let text_w = label
        .map(|l| ui.painter().layout_no_wrap(l.to_string(), font.clone(), p.text_primary).size().x)
        .unwrap_or(0.0);
    let inner_gap = if label.is_some() { 6.0 } else { 0.0 };
    let pad_x = if label.is_some() { 10.0 } else { 8.0 };
    let total_w = pad_x * 2.0 + icon_size + inner_gap + text_w;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::click());

    let fill = if active {
        p.bg_control
    } else if resp.hovered() {
        p.bg_hover
    } else {
        Color32::TRANSPARENT
    };
    let border = if active {
        active_tint.gamma_multiply(0.45)
    } else if resp.hovered() {
        p.border_strong
    } else {
        p.border_hairline
    };
    let fg = if active {
        active_tint
    } else if resp.hovered() {
        p.text_primary
    } else {
        p.text_secondary
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(7),
        fill,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    let icon_center = Pos2::new(rect.left() + pad_x + icon_size * 0.5, rect.center().y);
    draw_icon(ui.painter(), icon_center, icon_size, icon, fg);

    if let Some(txt) = label {
        let tx = icon_center.x + icon_size * 0.5 + inner_gap;
        ui.painter().text(
            Pos2::new(tx, rect.center().y),
            egui::Align2::LEFT_CENTER,
            txt,
            font,
            fg,
        );
    }

    resp
}

/// Primary focal action button (e.g. Lire / Pause) with crisp hairline inner highlight.
pub fn primary_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    bg: Color32,
    fg: Color32,
    height: f32,
) -> Response {
    let font = FontId::new(12.5, FontFamily::Name(FONT_SEMIBOLD.into()));
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), fg);
    let icon_size = 12.0;
    let total_w = 12.0 + icon_size + 7.0 + galley.size().x + 14.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, height), Sense::click());

    let fill = if resp.hovered() {
        bg.gamma_multiply(0.90)
    } else {
        bg
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(7),
        fill,
        Stroke::new(1.0, Color32::from_white_alpha(30)),
        StrokeKind::Inside,
    );

    let icon_center = Pos2::new(rect.left() + 12.0 + icon_size * 0.5, rect.center().y);
    draw_icon(ui.painter(), icon_center, icon_size, icon, fg);
    ui.painter().galley(
        Pos2::new(icon_center.x + icon_size * 0.5 + 7.0, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );

    resp
}

/// Mini visual preview card for theme selection (replaces plain text theme buttons).
pub fn theme_preview_card(ui: &mut Ui, theme: ThemeId, active: bool, ui_palette: Palette) -> Response {
    let tp = theme.palette();
    let card_size = Vec2::new(92.0, 56.0);
    let (rect, resp) = ui.allocate_exact_size(card_size, Sense::click());

    let border_col = if active {
        ui_palette.text_primary
    } else if resp.hovered() {
        ui_palette.border_strong
    } else {
        ui_palette.border_hairline
    };
    let border_w = if active { 1.5 } else { 1.0 };

    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        tp.bg_base,
        Stroke::new(border_w, border_col),
        StrokeKind::Inside,
    );

    // Mini focus band preview inside the swatch
    let band = Rect::from_min_max(
        Pos2::new(rect.left() + 6.0, rect.top() + 13.0),
        Pos2::new(rect.right() - 6.0, rect.top() + 27.0),
    );
    ui.painter().rect_filled(band, CornerRadius::same(3), tp.focus_band);
    ui.painter().rect_filled(
        Rect::from_min_size(Pos2::new(band.left() + 5.0, band.top() + 5.0), Vec2::new(42.0, 3.0)),
        CornerRadius::same(1),
        tp.text_primary,
    );
    ui.painter().circle_filled(
        Pos2::new(band.right() - 7.0, band.center().y),
        2.5,
        tp.accent,
    );

    // Label strip
    let font = FontId::new(10.5, FontFamily::Name(FONT_SEMIBOLD.into()));
    ui.painter().text(
        Pos2::new(rect.left() + 8.0, rect.bottom() - 11.0),
        egui::Align2::LEFT_CENTER,
        theme.label(),
        font,
        tp.text_secondary,
    );

    resp
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| ((x as f32) + ((y as f32) - (x as f32)) * t).round() as u8;
    Color32::from_rgba_unmultiplied(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()), mix(a.a(), b.a()))
}
