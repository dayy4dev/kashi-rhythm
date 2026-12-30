use crate::theme::text_muted;

pub(super) fn bold_font_id(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("bold".into()))
}

fn is_table_separator(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.contains('|') {
        return false;
    }
    trimmed
        .chars()
        .all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
}

fn split_table_cells(line: &str) -> Vec<&str> {
    let trimmed = line.trim().trim_matches('|');
    trimmed.split('|').map(str::trim).collect()
}

pub(super) fn render_markdown_notes(ui: &mut egui::Ui, notes: &str) {
    let lines: Vec<&str> = notes.lines().collect();
    let mut i = 0usize;
    let body_color = crate::theme::text_secondary();
    let head_color = crate::theme::text_primary();
    let muted = text_muted();

    let mut skip_section = false;
    while i < lines.len() {
        let raw = lines[i];
        let trimmed = raw.trim();

        if let Some(rest) = trimmed.strip_prefix("## ") {
            if rest.trim().eq_ignore_ascii_case("What to Download") {
                skip_section = true;
                i += 1;
                continue;
            }
            skip_section = false;
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(strip_inline_md(rest))
                    .size(14.5)
                    .color(head_color),
            );
            ui.add_space(4.0);
            i += 1;
            continue;
        }
        if trimmed.starts_with("# ") {
            skip_section = false;
        }
        if skip_section {
            i += 1;
            continue;
        }

        if trimmed.is_empty() {
            ui.add_space(6.0);
            i += 1;
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("### ") {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(strip_inline_md(rest))
                    .size(13.0)
                    .color(head_color),
            );
            ui.add_space(2.0);
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("# ") {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(strip_inline_md(rest))
                    .size(15.0)
                    .color(head_color),
            );
            ui.add_space(4.0);
            i += 1;
            continue;
        }

        if trimmed.starts_with('|') && trimmed.ends_with('|') {
            let mut table_rows: Vec<Vec<&str>> = Vec::new();
            while i < lines.len() {
                let t = lines[i].trim();
                if !(t.starts_with('|') && t.ends_with('|')) {
                    break;
                }
                if !is_table_separator(t) {
                    table_rows.push(split_table_cells(t));
                }
                i += 1;
            }
            if !table_rows.is_empty() {
                egui::Grid::new(ui.scope_id().with(("cl_tbl", i)))
                    .num_columns(table_rows[0].len())
                    .max_col_width((ui.available_width() * 0.65).max(160.0))
                    .spacing([14.0, 6.0])
                    .striped(true)
                    .show(ui, |ui| {
                        for (r_idx, row) in table_rows.iter().enumerate() {
                            for cell in row {
                                let job = if r_idx == 0 {
                                    inline_markdown_job(cell, 12.0, head_color, true)
                                } else {
                                    inline_markdown_job(cell, 12.0, body_color, false)
                                };
                                ui.add(egui::Label::new(job).wrap());
                            }
                            ui.end_row();
                        }
                    });
                ui.add_space(6.0);
            }
            continue;
        }

        if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            ui.horizontal_top(|ui| {
                ui.add_space(4.0);
                let (dot_rect, _) =
                    ui.allocate_exact_size(egui::vec2(8.0, 16.0), egui::Sense::hover());
                ui.painter().circle_filled(
                    egui::pos2(dot_rect.center().x, dot_rect.min.y + 8.5),
                    2.2,
                    muted,
                );
                let job = inline_markdown_job(rest, 12.5, body_color, false);
                ui.add(egui::Label::new(job).wrap());
            });
            ui.add_space(2.0);
            i += 1;
            continue;
        }

        let job = inline_markdown_job(trimmed, 12.5, body_color, false);
        ui.add(egui::Label::new(job).wrap());
        ui.add_space(2.0);
        i += 1;
    }
}

fn strip_inline_md(s: &str) -> String {
    s.replace("**", "").replace('`', "")
}

fn inline_markdown_job(
    text: &str,
    size: f32,
    base_color: egui::Color32,
    force_bold: bool,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let head_color = crate::theme::text_primary();
    let code_bg = crate::theme::surface_elevated();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    let mut bold = force_bold;
    let mut code = false;
    let mut buf = String::new();

    let flush = |job: &mut egui::text::LayoutJob, buf: &mut String, bold: bool, code: bool| {
        if buf.is_empty() {
            return;
        }
        let fmt = if code {
            egui::TextFormat {
                font_id: egui::FontId::monospace((size - 0.5).max(10.0)),
                color: head_color,
                background: code_bg,
                ..Default::default()
            }
        } else if bold {
            egui::TextFormat {
                font_id: bold_font_id(size),
                color: head_color,
                ..Default::default()
            }
        } else {
            egui::TextFormat {
                font_id: egui::FontId::proportional(size),
                color: base_color,
                ..Default::default()
            }
        };
        job.append(buf, 0.0, fmt);
        buf.clear();
    };

    while i < chars.len() {
        if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            flush(&mut job, &mut buf, bold, code);
            bold = !bold;
            i += 2;
            continue;
        }
        if chars[i] == '`' {
            flush(&mut job, &mut buf, bold, code);
            code = !code;
            i += 1;
            continue;
        }
        buf.push(chars[i]);
        i += 1;
    }
    flush(&mut job, &mut buf, bold, code);
    job
}
