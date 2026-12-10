use super::{
    report_bundle::{Bundle, HeatCell, Plot, Table},
    report_files::{escape_html, number, report_html, report_workbook, write_value},
    reports::{ReportData, csv_line},
};
use rust_xlsxwriter::{
    Chart, ChartFormat, ChartLegendPosition, ChartLine, ChartSolidFill, ChartType, Color, Format,
    Workbook, Worksheet, XlsxError,
};
use std::collections::BTreeMap;

fn numeric(value: &Option<String>) -> Option<f64> {
    value
        .as_ref()?
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}
fn ink<'a>(plot: &Plot, value: f64, color: &'a str) -> &'a str {
    if plot.series.len() == 1 && value < 0.0 {
        if plot.unit == "EUR" {
            "#DC2626"
        } else {
            "#C55A11"
        }
    } else {
        color
    }
}
fn axis(value: f64, money: bool) -> String {
    if value == 0.0 {
        return "0".into();
    }
    if value.abs() >= 100000.0 || value.abs() < 0.001 {
        return format!("{value:.1e}");
    }
    if money {
        format!("{value:.2}").replace('.', ",")
    } else {
        number(Some(&value.to_string()))
    }
}
fn heat_color(value: Option<f64>, maximum: f64) -> &'static str {
    match value {
        None => "#E7EBE5",
        Some(0.0) => "#FFFFFF",
        Some(v) => ["#DBEAFE", "#93C5FD", "#FDE68A", "#FB923C", "#DC2626"]
            [((v / maximum.max(f64::MIN_POSITIVE) * 5.0).ceil() as usize).clamp(1, 5) - 1],
    }
}
fn clock_label(value: &str) -> String {
    if let Ok(date) = chrono::DateTime::parse_from_rfc3339(value) {
        date.with_timezone(&chrono_tz::Europe::Ljubljana)
            .format("%d.%m. %H:%M %:z")
            .to_string()
    } else {
        value.to_string()
    }
}
fn heat_svg(plot: &Plot) -> String {
    let mut days: BTreeMap<&str, BTreeMap<u32, Vec<&HeatCell>>> = BTreeMap::new();
    let maximum = plot
        .heat
        .iter()
        .filter_map(|c| numeric(&c.value))
        .fold(0.0, f64::max);
    for cell in &plot.heat {
        days.entry(&cell.date)
            .or_default()
            .entry(cell.hour)
            .or_default()
            .push(cell);
    }
    let height = 55 + days.len() * 16;
    let mut out = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 680 {height}' width='680' height='{height}'>"
    );
    for hour in 0..24 {
        out += &format!(
            "<text x='{}' y='16' font-size='10' text-anchor='middle' fill='#5E6B60'>{hour:02}</text>",
            108 + hour * 23
        );
    }
    for (row, (date, hours)) in days.iter().enumerate() {
        let y = 24 + row * 16;
        out += &format!(
            "<text x='0' y='{}' font-size='10' fill='#243C2F'>{date}</text>",
            y + 11
        );
        for hour in 0..24 {
            let x = 97 + hour * 23;
            if let Some(cells) = hours.get(&hour) {
                for (i, cell) in cells.iter().enumerate() {
                    let width = 22.0 / cells.len() as f64;
                    out += &format!(
                        "<rect x='{}' y='{y}' width='{width}' height='14' fill='{}' stroke='#CAD5BF' stroke-width='0.4'/>",
                        x as f64 + i as f64 * width,
                        heat_color(numeric(&cell.value), maximum)
                    );
                    if !cell.complete {
                        out += &format!(
                            "<circle cx='{}' cy='{}' r='1.5' fill='#243C2F'/>",
                            x as f64 + (i as f64 + 0.5) * width,
                            y + 7
                        );
                    }
                }
            } else {
                out += &format!(
                    "<path d='M{x},{} l20,-12' stroke='#94A3B8' stroke-width='1'/>",
                    y + 13
                );
            }
        }
    }
    out += &format!(
        "<text x='97' y='{}' font-size='10' fill='#5E6B60'>0 do {} {} (lestvica tega grafa)</text>",
        height - 6,
        number(Some(&maximum.to_string())),
        escape_html(&plot.unit)
    );
    out + "</svg>"
}
pub fn plot_svg(plot: &Plot) -> String {
    if plot.kind == "heatmap" {
        return heat_svg(plot);
    }
    let values: Vec<_> = plot
        .series
        .iter()
        .flat_map(|s| s.values.iter().filter_map(numeric))
        .collect();
    if values.is_empty() {
        return "<p class='empty'>Za ta graf ni uporabnih podatkov.</p>".into();
    }
    let low = values.iter().copied().fold(0.0, f64::min);
    let high = values.iter().copied().fold(0.0, f64::max);
    let (low, high) = if low == high {
        (0.0, 1.0)
    } else {
        (
            if low < 0.0 { low * 1.08 } else { 0.0 },
            if high > 0.0 { high * 1.08 } else { 0.0 },
        )
    };
    let y = |v: f64| 26.0 + (high - v) / (high - low) * 185.0;
    let n = plot.labels.len().max(1);
    let width = 582.0;
    let step = width / n as f64;
    let duration = plot.kind == "duration";
    let end = plot
        .labels
        .last()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(1.0)
        .max(f64::MIN_POSITIVE);
    let x = |i: usize| {
        if duration {
            76.0 + plot
                .labels
                .get(i)
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0)
                / end
                * width
        } else if plot.kind == "step" {
            76.0 + i as f64 * step
        } else {
            76.0 + (i as f64 + 0.5) * step
        }
    };
    let mut out = String::from(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 680 270' width='680' height='270'>",
    );
    for fraction in [0.0, 0.5, 1.0] {
        let value = low + (high - low) * fraction;
        let at = y(value);
        out += &format!(
            "<line x1='76' x2='658' y1='{at}' y2='{at}' stroke='#CAD5BF' stroke-width='0.6'/><text x='68' y='{}' text-anchor='end' font-size='11' fill='#5E6B60'>{}</text>",
            at + 4.0,
            axis(value, plot.unit == "EUR")
        );
    }
    out += &format!(
        "<line x1='76' x2='658' y1='{}' y2='{}' stroke='#5E6B60' stroke-width='0.7'/><text x='76' y='15' font-size='11' fill='#5E6B60'>{}</text>",
        y(0.0),
        y(0.0),
        escape_html(&plot.unit)
    );
    for s in &plot.series {
        if plot.kind == "bars" {
            let groups = plot.series.len().max(1);
            let index = plot
                .series
                .iter()
                .position(|v| std::ptr::eq(v, s))
                .unwrap_or(0);
            for (i, v) in s.values.iter().enumerate() {
                if let Some(v) = numeric(v) {
                    let w = step * 0.82 / groups as f64;
                    out += &format!(
                        "<rect x='{}' y='{}' width='{}' height='{}' fill='{}'/>",
                        76.0 + i as f64 * step + 0.09 * step + index as f64 * w,
                        y(v).min(y(0.0)),
                        w.max(0.1),
                        (y(v) - y(0.0)).abs().max(0.7),
                        ink(plot, v, &s.color)
                    );
                }
            }
        } else {
            let mut path = String::new();
            let mut previous = false;
            for (i, value) in s.values.iter().enumerate() {
                if let Some(value) = numeric(value) {
                    if previous {
                        if plot.kind == "step" {
                            path += &format!("H{}V{}", x(i), y(value));
                        } else {
                            path += &format!("L{},{}", x(i), y(value));
                        }
                    } else {
                        path += &format!("M{},{}", x(i), y(value));
                    }
                    if plot.kind == "step" {
                        path += &format!("H{}", 76.0 + (i + 1) as f64 * step);
                    }
                    previous = true;
                } else {
                    previous = false;
                }
            }
            out += &format!(
                "<path d='{path}' fill='none' stroke='{}' stroke-width='1.8'/>",
                s.color
            );
            for (i, v) in s.values.iter().enumerate() {
                if let Some(v) = numeric(v)
                    && (i == 0 || s.values.get(i - 1).is_none_or(Option::is_none))
                    && s.values.get(i + 1).is_none_or(Option::is_none)
                {
                    out += &format!(
                        "<circle cx='{}' cy='{}' r='1.3' fill='{}'/>",
                        x(i),
                        y(v),
                        s.color
                    );
                }
            }
        }
    }
    for (i, label) in plot.labels.iter().enumerate() {
        if i % n.div_ceil(4).max(1) == 0 || i == n - 1 {
            let label = clock_label(label);
            let label = if label.chars().count() > 23 {
                label.chars().take(23).collect()
            } else {
                label
            };
            out += &format!(
                "<text x='{}' y='238' text-anchor='{}' font-size='10' fill='#5E6B60'>{}</text>",
                x(i),
                if i == 0 {
                    "start"
                } else if i == n - 1 {
                    "end"
                } else {
                    "middle"
                },
                escape_html(&label)
            );
        }
    }
    if duration {
        out += "<text x='650' y='260' text-anchor='end' font-size='10' fill='#5E6B60'>Pokrite ure</text>";
    }
    out + "</svg>"
}
fn table_html(table: &Table) -> String {
    let mut out = format!(
        "<h3>{}</h3><table class='detail-table'><thead><tr>",
        escape_html(&table.title)
    );
    for column in &table.columns {
        out += &format!("<th>{}</th>", escape_html(column));
    }
    out += "</tr></thead><tbody>";
    for row in &table.rows {
        out += "<tr>";
        for (col, value) in row.iter().enumerate() {
            let text = if table.numeric.contains(&col)
                && value
                    .as_ref()
                    .is_some_and(|s| s.parse::<bigdecimal::BigDecimal>().is_ok())
            {
                if table.title == "Potrjena cenovna obdobja" {
                    value.as_deref().unwrap_or("").replace('.', ",")
                } else if table.columns.get(col).is_some_and(|s| s.contains("EUR"))
                    || table.title == "Finančni povzetek"
                {
                    value
                        .as_ref()
                        .and_then(|v| v.parse::<bigdecimal::BigDecimal>().ok())
                        .map(|v| format!("{:.2}", v).replace('.', ","))
                        .unwrap_or_else(|| "Ni podatka".into())
                } else {
                    number(value.as_deref())
                }
            } else {
                value.clone().unwrap_or_else(|| "Ni podatka".into())
            };
            out += &format!("<td>{}</td>", escape_html(&text));
        }
        out += "</tr>";
    }
    out + "</tbody></table>"
}
pub fn html(report: &ReportData, bundle: &Bundle) -> String {
    let mut out = report_html(report);
    out = out.replace(
        "<h1>Pregled električne energije</h1>",
        &format!("<h1>Poročilo {}</h1>", bundle.profile.title()),
    );
    out = out.replace("</body></html>", "");
    out=out.replace("Poročilo ne vključuje denarnega obračuna ali napovedi.","Če poročilo vsebuje finančni izračun, ta zajema samo energijo po potrjenem ceniku. Za znesek vseh postavk preverite račun dobavitelja.");
    out += "<style>.report-section{page-break-before:always}.report-section h2{font-size:17pt}.report-section h3{font-size:12pt;margin-top:22px}.figure{page-break-inside:avoid;margin:20px 0}.figure h3{margin:0 0 8px}.detail-table{font-size:8.5pt;table-layout:fixed;margin-bottom:22px}.detail-table td,.detail-table th{padding:7px 5px;overflow-wrap:anywhere;vertical-align:top}.detail-table th{font-size:8.5pt}.detail-table th:first-child{width:auto}.detail-table td:first-child{text-align:left}.contents li{margin:6px 0}.empty{padding:20px;background:#F3F6EF}.figure-legend{font-size:9pt;line-height:1.6}.figure-legend span{display:inline-block;margin-right:16px}thead{display:table-header-group}h3{page-break-after:avoid}</style>";
    out += "<section class='report-section'><h2>Vsebina poročila</h2>";
    for setting in &bundle.settings {
        out += &format!("<p>{}</p>", escape_html(setting));
    }
    out += "<p class='small'>Povzetki zajemajo celotno izbrano obdobje. Pri podrobnih analizah so datumi navedeni posebej. V poročilu vrednosti zaokrožimo na največ tri decimalna mesta, v datotekah Excel in CSV pa ohranimo izvorno natančnost. Za finančni pregled uporabimo le potrjene pogodbene cene.</p><ol class='contents'>";
    for s in &bundle.sections {
        out += &format!(
            "<li>{} (grafi: {}, tabele: {})</li>",
            escape_html(&s.title),
            s.charts.len(),
            s.tables.len()
        );
    }
    out += "</ol></section>";
    for section in &bundle.sections {
        let heading = format!("<h2>{}</h2>", escape_html(&section.title));
        out += &format!("<section class='report-section'>{heading}");
        for note in &section.notes {
            out += &format!("<p>{}</p>", escape_html(note));
        }
        let mut page_cost = 80.0
            + section
                .notes
                .iter()
                .map(|n| n.len() as f64 / 85.0 * 12.0)
                .sum::<f64>();
        let mut count = 0;
        for plot in &section.charts {
            let cost = if plot.kind == "heatmap" {
                let days = plot
                    .heat
                    .iter()
                    .map(|v| &v.date)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len();
                (55 + days * 16) as f64 * 0.76 + 45.0
            } else if plot
                .series
                .iter()
                .all(|s| s.values.iter().all(Option::is_none))
            {
                65.0
            } else {
                250.0
            };
            if count >= 2 || page_cost + cost > 660.0 {
                out += &format!("</section><section class='report-section'>{heading}");
                page_cost = 35.0;
                count = 0;
            }
            out += &format!(
                "<div class='figure'><h3>{}</h3><p class='figure-legend'>",
                escape_html(&plot.title)
            );
            for series in &plot.series {
                out += &format!(
                    "<span style='color:{}'>{}</span>",
                    series.color,
                    escape_html(&series.name)
                );
            }
            out += "</p>";
            out += &plot_svg(plot);
            out += "</div>";
            page_cost += cost;
            count += 1;
        }
        if !section.charts.is_empty() && !section.tables.is_empty() {
            out += &format!(
                "</section><section class='report-section'>{heading}<p class='small'>Podatkovne tabele</p>"
            );
        }
        for table in &section.tables {
            out += &table_html(table);
        }
        out += "</section>";
    }
    out + "</body></html>"
}
pub fn csv(report: &ReportData, bundle: &Bundle) -> Vec<u8> {
    let mut out = String::from("\u{feff}");
    let line = |cells: Vec<String>| {
        csv_line(
            &cells
                .into_iter()
                .enumerate()
                .map(|(i, s)| {
                    let protect = i != 6 || s.parse::<bigdecimal::BigDecimal>().is_err();
                    (s, protect)
                })
                .collect::<Vec<_>>(),
        )
    };
    out += &line(
        [
            "vrsta",
            "odsek",
            "prikaz",
            "serija_ali_polje",
            "oznaka",
            "enota",
            "vrednost",
            "opomba",
        ]
        .into_iter()
        .map(str::to_string)
        .collect(),
    );
    for (key, value) in [
        ("Pogled", bundle.profile.title().to_string()),
        ("Merilno mesto", report.meter.name.clone()),
        ("Od", report.from.clone()),
        ("Do", report.to.clone()),
        (
            "Prevzem kWh",
            report.summary.import.energy_kwh.clone().unwrap_or_default(),
        ),
        (
            "Oddaja kWh",
            report.summary.export.energy_kwh.clone().unwrap_or_default(),
        ),
    ] {
        out += &line(vec![
            "meta".into(),
            "Povzetek".into(),
            key.into(),
            String::new(),
            String::new(),
            String::new(),
            value,
            String::new(),
        ]);
    }
    for setting in &bundle.settings {
        out += &line(vec![
            "nastavitev".into(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            setting.clone(),
        ]);
    }
    for section in &bundle.sections {
        for note in &section.notes {
            out += &line(vec![
                "pojasnilo".into(),
                section.title.clone(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                note.clone(),
            ]);
        }
        for table in &section.tables {
            for (row_no, row) in table.rows.iter().enumerate() {
                for (col, v) in row.iter().enumerate() {
                    out += &line(vec![
                        "tabela".into(),
                        section.title.clone(),
                        table.title.clone(),
                        table.columns[col].clone(),
                        (row_no + 1).to_string(),
                        String::new(),
                        v.clone().unwrap_or_default(),
                        if v.is_none() {
                            "Ni podatka".into()
                        } else {
                            String::new()
                        },
                    ]);
                }
            }
        }
        for plot in &section.charts {
            for series in &plot.series {
                for (i, v) in series.values.iter().enumerate() {
                    out += &line(vec![
                        "graf".into(),
                        section.title.clone(),
                        plot.title.clone(),
                        series.name.clone(),
                        plot.labels.get(i).cloned().unwrap_or_default(),
                        plot.unit.clone(),
                        v.clone().unwrap_or_default(),
                        if v.is_none() {
                            "Ni podatka".into()
                        } else {
                            String::new()
                        },
                    ]);
                }
            }
            for cell in &plot.heat {
                out += &line(vec![
                    "toplotni_zemljevid".into(),
                    section.title.clone(),
                    plot.title.clone(),
                    cell.date.clone(),
                    cell.end_utc.clone(),
                    plot.unit.clone(),
                    cell.value.clone().unwrap_or_default(),
                    if cell.complete {
                        "Popolna ura".into()
                    } else {
                        "Nepopolna ura".into()
                    },
                ]);
            }
        }
    }
    out.into_bytes()
}
fn color(value: &str) -> Color {
    Color::RGB(u32::from_str_radix(value.trim_start_matches('#'), 16).unwrap_or(0x243C2F))
}
fn sheet_setup(sheet: &mut Worksheet) -> Result<(), XlsxError> {
    sheet.set_screen_gridlines(false);
    sheet.set_column_width(0, 37)?;
    sheet.set_column_range_width(1, 8, 24)?;
    Ok(())
}
fn write_text(
    sheet: &mut Worksheet,
    row: u32,
    col: u16,
    value: &str,
    fmt: &Format,
) -> Result<(), XlsxError> {
    sheet.write_string_with_format(row, col, value, fmt)?;
    Ok(())
}
fn chart_excel(
    book: &mut Workbook,
    sheet_name: &str,
    row: &mut u32,
    plot: &Plot,
    chart_data: &mut u32,
    fmt: &Format,
) -> Result<(), XlsxError> {
    let data_name = "Podatki grafov";
    let first = *chart_data + 2;
    let count = plot.labels.len();
    if count == 0
        || !plot
            .series
            .iter()
            .any(|s| s.values.iter().any(|v| v.is_some()))
    {
        let sheet = book.worksheet_from_name(sheet_name)?;
        write_text(sheet, *row, 0, &plot.title, fmt)?;
        write_text(sheet, *row + 1, 0, "Ni uporabnih podatkov za graf.", fmt)?;
        *row += 4;
        return Ok(());
    }
    {
        let sheet = book.worksheet_from_name(data_name)?;
        write_text(sheet, *chart_data, 0, &plot.title, fmt)?;
        write_text(sheet, first - 1, 0, "Oznaka", fmt)?;
        for (i, s) in plot.series.iter().enumerate() {
            write_text(
                sheet,
                first - 1,
                1 + i as u16 * 2,
                &format!("{} - točno", s.name),
                fmt,
            )?;
            write_text(
                sheet,
                first - 1,
                2 + i as u16 * 2,
                &format!("{} - izris", s.name),
                fmt,
            )?;
        }
        for (i, label) in plot.labels.iter().enumerate() {
            sheet.set_row_height(first + i as u32, 32)?;
            write_text(sheet, first + i as u32, 0, label, fmt)?;
            for (j, s) in plot.series.iter().enumerate() {
                if let Some(value) = s.values.get(i).and_then(Option::as_deref) {
                    write_value(sheet, first + i as u32, 1 + j as u16 * 2, Some(value), fmt)?;
                    if let Ok(n) = value.parse::<f64>() {
                        sheet.write_number_with_format(
                            first + i as u32,
                            2 + j as u16 * 2,
                            n,
                            fmt,
                        )?;
                    }
                }
            }
        }
    }
    let scatter = plot.kind == "duration" || plot.kind == "step";
    let geometry = first + count as u32 + 2;
    let geometry_count = if plot.kind == "step" {
        count * 2
    } else {
        count
    };
    if scatter {
        let sheet = book.worksheet_from_name(data_name)?;
        write_text(sheet, geometry - 1, 0, "Geometrija grafa (približki)", fmt)?;
        for (i, label) in plot.labels.iter().enumerate() {
            let x = if plot.kind == "duration" {
                label.parse::<f64>().unwrap_or(0.0)
            } else {
                i as f64
            };
            let start = geometry
                + if plot.kind == "step" {
                    i as u32 * 2
                } else {
                    i as u32
                };
            let times = if plot.kind == "step" {
                vec![x, x + 1.0]
            } else {
                vec![x]
            };
            for (offset, x) in times.into_iter().enumerate() {
                sheet.write_number(start + offset as u32, 0, x)?;
                for (j, series) in plot.series.iter().enumerate() {
                    if let Some(value) = series.values.get(i).and_then(numeric) {
                        sheet.write_number_with_format(
                            start + offset as u32,
                            1 + j as u16,
                            value,
                            fmt,
                        )?;
                    }
                }
            }
        }
    }
    let mut chart = Chart::new(if scatter {
        ChartType::ScatterStraight
    } else if plot.kind == "bars" {
        ChartType::Column
    } else {
        ChartType::Line
    });
    chart
        .set_width(850)
        .set_height(330)
        .set_style(10)
        .show_empty_cells_as(rust_xlsxwriter::ChartEmptyCells::Gaps);
    chart.title().set_name(&plot.title);
    chart.y_axis().set_name(&plot.unit);
    chart.legend().set_position(ChartLegendPosition::Bottom);
    if plot.kind == "duration" {
        chart.x_axis().set_name("Pokrite ure");
    } else if plot.kind == "step" {
        chart
            .x_axis()
            .set_name("Zaporedni interval; oznake in časi v podatkih grafa");
    }
    for (i, series_data) in plot.series.iter().enumerate() {
        let series = chart.add_series();
        series.set_name(&series_data.name);
        if scatter {
            series
                .set_categories((
                    data_name,
                    geometry,
                    0,
                    geometry + geometry_count as u32 - 1,
                    0,
                ))
                .set_values((
                    data_name,
                    geometry,
                    1 + i as u16,
                    geometry + geometry_count as u32 - 1,
                    1 + i as u16,
                ));
        } else {
            series
                .set_categories((data_name, first, 0, first + count as u32 - 1, 0))
                .set_values((
                    data_name,
                    first,
                    2 + i as u16 * 2,
                    first + count as u32 - 1,
                    2 + i as u16 * 2,
                ));
        }
        let mut format = ChartFormat::new();
        format.set_line(ChartLine::new().set_color(color(&series_data.color)));
        format.set_solid_fill(ChartSolidFill::new().set_color(color(&series_data.color)));
        series.set_format(&mut format);
        if plot.series.len() == 1 {
            series.set_invert_if_negative_color(if plot.unit == "EUR" {
                Color::RGB(0xDC2626)
            } else {
                Color::RGB(0xC55A11)
            });
        }
    }
    book.worksheet_from_name(sheet_name)?
        .insert_chart(*row, 0, &chart)?;
    book.worksheet_from_name(sheet_name)?
        .write_blank(*row + 18, 0, fmt)?;
    *row += 19;
    *chart_data = if scatter {
        geometry + geometry_count as u32 + 3
    } else {
        first + count as u32 + 3
    };
    Ok(())
}
pub fn xlsx(report: &ReportData, bundle: &Bundle) -> Result<Vec<u8>, XlsxError> {
    let mut book = report_workbook(report)?;
    let base = Format::new()
        .set_font_name("Arial")
        .set_font_size(11)
        .set_font_color(Color::RGB(0x243C2F))
        .set_text_wrap();
    let title = base.clone().set_font_size(16).set_bold();
    let heading = base
        .clone()
        .set_background_color(Color::RGB(0x243C2F))
        .set_font_color(Color::White)
        .set_bold();
    let num = base.clone().set_num_format("#,##0.000");
    let intro = book.add_worksheet();
    intro.set_name("Vsebina")?;
    sheet_setup(intro)?;
    write_text(intro, 0, 0, bundle.profile.title(), &title)?;
    for (i, setting) in bundle.settings.iter().enumerate() {
        intro.merge_range(2 + i as u32, 0, 2 + i as u32, 7, setting, &base)?;
        intro.set_row_height(2 + i as u32, 32)?;
    }
    let mut intro_row = 3 + bundle.settings.len() as u32;
    intro.merge_range(intro_row,0,intro_row+1,7,"Vsi listi vsebujejo podatke iz istega poročila. Za risanje grafov uporabimo približne vrednosti. Natančne decimalne vrednosti najdete v stolpcih z oznako »točno« in v podatkovnih tabelah. Prazna celica pomeni, da podatek ni na voljo.",&base)?;
    intro_row += 4;
    for (i, s) in bundle.sections.iter().enumerate() {
        write_text(
            intro,
            intro_row,
            0,
            &format!("{:02} {}", i + 1, s.title),
            &base,
        )?;
        intro.set_row_height(intro_row, 40)?;
        intro_row += 1;
    }
    let data = book.add_worksheet();
    data.set_name("Podatki grafov")?;
    sheet_setup(data)?;
    data.set_column_range_width(1, 10, 26)?;
    let mut data_row = 0;
    for (index, section) in bundle.sections.iter().enumerate() {
        let name = format!(
            "{:02} {}",
            index + 1,
            section
                .title
                .replace(['[', ']', ':', '*', '?', '/', '\\'], " ")
                .chars()
                .take(26)
                .collect::<String>()
        );
        let sheet = book.add_worksheet();
        sheet.set_name(&name)?;
        sheet_setup(sheet)?;
        sheet.merge_range(0, 0, 0, 7, &section.title, &title)?;
        sheet.set_row_height(0, 34)?;
        let mut row = 2;
        for note in &section.notes {
            sheet.merge_range(row, 0, row + 1, 7, note, &base)?;
            sheet.set_row_height(row, 25)?;
            sheet.set_row_height(row + 1, 25)?;
            row += 3;
        }
        for plot in &section.charts {
            if plot.kind != "heatmap" {
                chart_excel(&mut book, &name, &mut row, plot, &mut data_row, &num)?;
                continue;
            }
            let mut days: BTreeMap<&str, Vec<&HeatCell>> = BTreeMap::new();
            let maximum = plot
                .heat
                .iter()
                .filter_map(|c| numeric(&c.value))
                .fold(0.0, f64::max);
            for cell in &plot.heat {
                days.entry(&cell.date).or_default().push(cell);
            }
            {
                let sheet = book.worksheet_from_name(&name)?;
                write_text(sheet, row, 0, &plot.title, &title)?;
                row += 2;
                sheet.set_column_range_width(1, 24, 11)?;
                for h in 0..24 {
                    write_text(sheet, row, 1 + h, &format!("{h:02}:00"), &heading)?;
                }
                row += 1;
                for (date, cells) in days {
                    write_text(sheet, row, 0, date, &base)?;
                    let mut seen = std::collections::BTreeSet::new();
                    let mut repeated = vec![];
                    for cell in &cells {
                        if !seen.insert(cell.hour) {
                            repeated.push(*cell);
                            continue;
                        }
                        let fmt = num
                            .clone()
                            .set_background_color(color(heat_color(numeric(&cell.value), maximum)));
                        write_value(
                            sheet,
                            row,
                            1 + cell.hour as u16,
                            cell.value.as_deref(),
                            &fmt,
                        )?;
                    }
                    row += 1;
                    if !repeated.is_empty() {
                        write_text(sheet, row, 0, &format!("{date} - ponovljena ura"), &base)?;
                        for cell in repeated {
                            let fmt = num.clone().set_background_color(color(heat_color(
                                numeric(&cell.value),
                                maximum,
                            )));
                            write_value(
                                sheet,
                                row,
                                1 + cell.hour as u16,
                                cell.value.as_deref(),
                                &fmt,
                            )?;
                        }
                        row += 1;
                    }
                }
                row += 4;
            }
            {
                let data = book.worksheet_from_name("Podatki grafov")?;
                write_text(data, data_row, 0, &plot.title, &title)?;
                data_row += 1;
                for cell in &plot.heat {
                    write_text(data, data_row, 0, &cell.date, &base)?;
                    write_text(data, data_row, 1, &cell.end_utc, &base)?;
                    write_value(data, data_row, 2, cell.value.as_deref(), &num)?;
                    write_text(
                        data,
                        data_row,
                        3,
                        if cell.complete {
                            "Popolna ura"
                        } else {
                            "Nepopolna ura"
                        },
                        &base,
                    )?;
                    data_row += 1;
                }
                data_row += 3;
            }
        }
        let sheet = book.worksheet_from_name(&name)?;
        for table in &section.tables {
            sheet.merge_range(row, 0, row, 7, &table.title, &title)?;
            sheet.set_row_height(row, 35)?;
            row += 2;
            for (col, label) in table.columns.iter().enumerate() {
                write_text(sheet, row, col as u16, label, &heading)?;
            }
            sheet.set_row_height(row, 44)?;
            row += 1;
            for values in &table.rows {
                for (col, value) in values.iter().enumerate() {
                    if table.numeric.contains(&col) {
                        let format = if table.title == "Potrjena cenovna obdobja" {
                            num.clone().set_num_format("0.000000")
                        } else if table.title == "Finančni povzetek"
                            || table.columns[col].contains("EUR")
                        {
                            num.clone().set_num_format("#,##0.00")
                        } else {
                            num.clone()
                        };
                        write_value(sheet, row, col as u16, value.as_deref(), &format)?;
                    } else if let Some(value) = value.as_ref().filter(|v| {
                        v.len() == 10 && chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d").is_ok()
                    }) {
                        crate::reporting::report_files::write_date(
                            sheet,
                            row,
                            col as u16,
                            value,
                            &base.clone().set_num_format("yyyy-mm-dd"),
                        )?;
                    } else {
                        write_text(
                            sheet,
                            row,
                            col as u16,
                            value.as_deref().unwrap_or("Ni podatka"),
                            &base,
                        )?;
                    }
                }
                sheet.set_row_height(row, 44)?;
                row += 1;
            }
            row += 3;
        }
    }
    book.save_to_buffer()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reporting::{
        report_bundle::{PlotSeries, ReportProfile, Section},
        reports::{Grouping, ReportAccumulator, ReportMeter},
    };
    fn report() -> ReportData {
        ReportAccumulator::new("2026-11-27", "2026-11-27", Grouping::Month)
            .unwrap()
            .finish(
                ReportMeter {
                    id: 1,
                    name: "=HYPERLINK(<hiša>)".into(),
                },
                chrono::Utc::now(),
            )
            .unwrap()
    }
    fn bundle() -> Bundle {
        let mut s = Section::new("Meritve <test>: [od/do]?");
        s.notes.push("<script>test</script>".into());
        s.plot(
            "Pravi podatki",
            "kWh",
            "bars",
            vec!["00:00".into(), "00:15".into()],
            vec![PlotSeries {
                name: "Razlika".into(),
                color: "#2563EB".into(),
                values: vec![Some("-0.1234567890123456789".into()), None],
            }],
        );
        Bundle {
            created_at: "2026-12-06T00:00:00Z".into(),
            profile: ReportProfile::Lite,
            settings: vec![],
            sections: vec![s],
        }
    }
    #[test]
    fn rich_exports_preserve_exact_signed_values_and_escape_text() {
        let report = report();
        let bundle = bundle();
        let csv = String::from_utf8(csv(&report, &bundle)).unwrap();
        assert!(csv.contains("\"-0.1234567890123456789\""));
        assert!(!csv.contains("\"'-0.1234567890123456789\""));
        assert!(csv.contains("'=HYPERLINK"));
        assert!(csv.contains("Ni podatka"));
        let html = html(&report, &bundle);
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("Poročilo Elektrarna Lite"));
        assert!(xlsx(&report, &bundle).unwrap().starts_with(b"PK"));
    }
    #[test]
    fn heatmap_keeps_repeated_utc_hours_and_empty_charts_do_not_become_zeroes() {
        let mut p = Plot {
            title: "Energija".into(),
            unit: "kWh/uro".into(),
            kind: "heatmap".into(),
            labels: vec![],
            series: vec![],
            heat: vec![
                HeatCell {
                    date: "2026-10-25".into(),
                    hour: 2,
                    end_utc: "2026-10-25T01:00:00Z".into(),
                    value: Some("1".into()),
                    complete: true,
                },
                HeatCell {
                    date: "2026-10-25".into(),
                    hour: 2,
                    end_utc: "2026-10-25T02:00:00Z".into(),
                    value: None,
                    complete: false,
                },
            ],
        };
        let svg = plot_svg(&p);
        assert_eq!(svg.matches("width='11'").count(), 2);
        assert!(svg.contains("circle"));
        p.kind = "line".into();
        assert!(plot_svg(&p).contains("ni uporabnih podatkov"));
    }
}
