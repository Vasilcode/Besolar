use super::reports::{Grouping, ReportData, ReportSeries, ReportSummary};
use bigdecimal::{BigDecimal, RoundingMode};
use chrono::{DateTime, NaiveDate};
use chrono_tz::Europe::Ljubljana;
use rust_xlsxwriter::{Color, ExcelDateTime, Format, FormatAlign, Workbook, Worksheet, XlsxError};
use std::str::FromStr;

const COVER_STYLE: &str = r#"<style>
    .report-cover { break-after:page; page-break-after:always; color:#243C2F; }
    .report-cover .cover-brand { border-top:5pt solid #536F2F; padding-top:17pt; margin:0; font-size:17pt; font-weight:bold; }
    .report-cover .cover-title { font-size:36pt; line-height:1.04; margin:62pt 0 11pt; }
    .report-cover .cover-edition { font-size:13pt; margin:0; color:#536F2F; font-weight:bold; }
    .report-cover .cover-meta { margin:33pt 0 27pt; }
    .report-cover .cover-meta th, .report-cover .cover-meta td { text-align:left; padding:9pt 0; border-bottom:0.6pt solid #CAD5BF; }
    .report-cover .cover-meta th { width:27%; color:#5E6B60; font-weight:normal; }
    .report-cover .cover-meta td { font-weight:bold; }
    .report-cover .cover-summary-title { font-size:14pt; margin:0 0 10pt; }
    .report-cover .cover-summary { background:#DDE7CE; }
    .report-cover .cover-summary td { text-align:left; padding:13pt 10pt; border:0; }
    .report-cover .cover-summary td + td { border-left:0.6pt solid #CAD5BF; }
    .report-cover .cover-value { display:block; font-size:17pt; font-weight:bold; margin-top:5pt; overflow-wrap:anywhere; }
    .report-cover .cover-quality { color:#5E6B60; margin:10pt 0 0; font-size:10pt; }
</style>"#;

pub fn escape_html(v: &str) -> String {
    v.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub(crate) fn number(v: Option<&str>) -> String {
    v.and_then(|s| BigDecimal::from_str(s).ok())
        .map(|n| {
            n.with_scale_round(3, RoundingMode::HalfEven)
                .normalized()
                .to_plain_string()
                .replace('.', ",")
        })
        .unwrap_or_else(|| "Ni podatka".into())
}
fn quantity(value: Option<&str>, unit: &str) -> String {
    value
        .map(|v| format!("{} {unit}", number(Some(v))))
        .unwrap_or_else(|| "Ni podatka".into())
}
fn cover_date(date: &str) -> String {
    NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map(|date| date.format("%-d. %-m. %Y").to_string())
        .unwrap_or_else(|_| escape_html(date))
}

fn cover_html(report: &ReportData) -> String {
    let edition = report.edition.as_ref().map_or_else(String::new, |edition| {
        format!("<p class='cover-edition'>{}</p>", edition.profile.title())
    });
    let period = if report.from == report.to {
        cover_date(&report.from)
    } else {
        format!("{} do {}", cover_date(&report.from), cover_date(&report.to))
    };
    let generated = DateTime::parse_from_rfc3339(&report.generated_at_utc)
        .map(|date| {
            date.with_timezone(&Ljubljana)
                .format("%-d. %-m. %Y ob %H:%M")
                .to_string()
        })
        .unwrap_or_else(|_| escape_html(&report.generated_at_utc));
    let summary = &report.summary;
    let quality = if summary.import.energy_kwh.is_none() && summary.export.energy_kwh.is_none() {
        "V izbranem obdobju ni uporabnih meritev."
    } else if summary.net_import_kwh.is_some() {
        "Meritve prevzema in oddaje pokrivajo celotno obdobje."
    } else {
        "Seštevki zajemajo uporabne meritve. Za del obdobja podatki manjkajo ali niso uporabni."
    };
    format!(
        r#"<section class="report-cover">
            <p class="cover-brand">elektrarna.si</p>
            <h1 class="cover-title">Poročilo o<br>električni energiji</h1>
            {edition}
            <table class="cover-meta"><tbody>
                <tr><th>Merilno mesto</th><td>{}</td></tr>
                <tr><th>Obdobje</th><td>{period}</td></tr>
                <tr><th>Pripravljeno</th><td>{generated}</td></tr>
            </tbody></table>
            <h2 class="cover-summary-title">Izmenjava z omrežjem</h2>
            <table class="cover-summary"><tbody><tr>
                <td>Prevzem iz omrežja<span class="cover-value">{}</span></td>
                <td>Oddaja v omrežje<span class="cover-value">{}</span></td>
                <td>Razlika prevzem - oddaja<span class="cover-value">{}</span></td>
            </tr></tbody></table>
            <p class="cover-quality">{quality}</p>
        </section>"#,
        escape_html(&report.meter.name),
        quantity(summary.import.energy_kwh.as_deref(), "kWh"),
        quantity(summary.export.energy_kwh.as_deref(), "kWh"),
        quantity(summary.net_import_kwh.as_deref(), "kWh")
    )
}

fn series_rows(s: &ReportSummary) -> String {
    let mut out = String::new();
    for (name, v) in [
        ("Prevzem iz omrežja", &s.import),
        ("Oddaja v omrežje", &s.export),
    ] {
        out += &format!(
            "<tr><th>{name}</th><td class='big'>{}</td><td>Uporabni intervali: {} od {}<br>Pokritost: {} %</td></tr>",
            quantity(v.energy_kwh.as_deref(), "kWh"),
            v.usable_intervals,
            v.expected_intervals,
            number(Some(&v.coverage_percent))
        );
    }
    out
}
fn period_table(rows: &[super::reports::ReportRow]) -> String {
    let mut out = String::from(
        "<table class='periods'><thead><tr><th>Obdobje</th><th>Prevzem<br>kWh</th><th>Oddaja<br>kWh</th><th>Razlika<br>kWh</th><th>Pokritost<br>prevzem / oddaja</th></tr></thead><tbody>",
    );
    for r in rows {
        let s = &r.summary;
        out += &format!(
            "<tr><th>{}{}<br><small>{} do {}</small></th><td>{}</td><td>{}</td><td>{}</td><td>{}/{}<br>{}/{}</td></tr>",
            escape_html(&r.label),
            if r.calendar_partial { " (del)" } else { "" },
            r.from,
            r.to,
            number(s.import.energy_kwh.as_deref()),
            number(s.export.energy_kwh.as_deref()),
            number(s.net_import_kwh.as_deref()),
            s.import.usable_intervals,
            s.import.expected_intervals,
            s.export.usable_intervals,
            s.export.expected_intervals
        );
    }
    out + "</tbody></table>"
}
fn chart(r: &ReportData) -> String {
    let values: Vec<_> = r
        .rows
        .iter()
        .map(|row| {
            [
                row.summary
                    .import
                    .energy_kwh
                    .as_ref()
                    .and_then(|v| v.parse::<f64>().ok()),
                row.summary
                    .export
                    .energy_kwh
                    .as_ref()
                    .and_then(|v| v.parse::<f64>().ok()),
            ]
        })
        .collect();
    let maximum = values
        .iter()
        .flatten()
        .flatten()
        .copied()
        .fold(0.0, f64::max)
        .max(1.0);
    let width = 470.0;
    let step = width / r.rows.len().max(1) as f64;
    let mut svg = String::from(
        "<h2>Energija po obdobjih</h2><p class='legend'><span style='color:#2563EB'>Prevzem iz omrežja</span> &nbsp; <span style='color:#C55A11'>Oddaja v omrežje</span></p><svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 530 205' width='530' height='205'>",
    );
    for fraction in [0.0, 0.5, 1.0] {
        let y = 165.0 - fraction * 130.0;
        svg += &format!(
            "<line x1='48' y1='{y}' x2='518' y2='{y}' stroke='#CAD5BF'/><text x='43' y='{}' text-anchor='end' font-size='10' fill='#5E6B60'>{:.0}</text>",
            y + 3.0,
            maximum * fraction
        );
    }
    svg += "<text x='48' y='17' font-size='11' fill='#5E6B60'>kWh</text>";
    for (i, pair) in values.iter().enumerate() {
        for (j, v) in pair.iter().enumerate() {
            if let Some(v) = v {
                let h = *v / maximum * 130.0;
                let x = 48.0 + i as f64 * step + step * (0.1 + j as f64 * 0.4);
                let y = 165.0 - h;
                let w = step * 0.32;
                let color = if j == 0 { "#2563EB" } else { "#C55A11" };
                let complete = if j == 0 {
                    r.rows[i].summary.import.complete
                } else {
                    r.rows[i].summary.export.complete
                };
                svg += &format!(
                    "<rect x='{x}' y='{y}' width='{w}' height='{}' fill='{color}' fill-opacity='{}'/>",
                    h.max(0.8),
                    if complete { "1" } else { "0.35" }
                );
            }
        }
        if i % r.rows.len().div_ceil(6).max(1) == 0 {
            svg += &format!(
                "<text x='{}' y='188' text-anchor='middle' font-size='9' fill='#5E6B60'>{}</text>",
                48.0 + (i as f64 + 0.5) * step,
                escape_html(&r.rows[i].label)
            );
        }
    }
    svg + "</svg><p class='small'>Svetlejši stolpec pomeni nepopolne meritve. Prazen stolpec pomeni, da ni uporabnih podatkov.</p>"
}
pub fn report_html(r: &ReportData) -> String {
    let name = escape_html(&r.meter.name);
    let s = &r.summary;
    let mut out = String::from(
        "<!doctype html><html lang='sl'><head><meta charset='utf-8'><style>body{font-family:sans-serif;font-size:10.5pt;line-height:1.5;color:#243C2F}h1{font-size:24pt;margin:18px 0 10px}h2{font-size:14pt;margin:25px 0 10px}.brand{font-size:18pt;font-weight:bold}.muted,.small,small{color:#5E6B60}.small,small{font-size:9pt}.meta{margin:8px 0 20px}.summary{margin:20px 0;width:100%}.summary th{font-weight:normal}.big{font-size:20pt;font-weight:bold}table{width:100%;border-collapse:collapse;table-layout:fixed}td,th{padding:10px 8px;text-align:right;border-bottom:1px solid #CAD5BF;vertical-align:middle;overflow-wrap:anywhere}th:first-child{text-align:left}tr{page-break-inside:avoid}thead th{background:#243C2F;color:#FFFFFF;font-size:9.5pt}.periods th:first-child{width:32%}.periods td{font-size:10pt}.periods small{font-weight:normal;font-size:8pt}.note{background:#DDE7CE;padding:12px 14px;margin:18px 0}.legend{font-size:10pt;margin:5px 0}.page{page-break-before:always}.rowname{width:55%}svg{display:block;width:100%;height:auto}.break-avoid{page-break-inside:avoid}p{margin:9px 0}</style>",
    );
    out += COVER_STYLE;
    out += "</head><body>";
    out += &cover_html(r);
    out += &format!(
        "<div class='brand'>elektrarna.si</div><h1>Pregled električne energije</h1><p class='meta'><strong>{name}</strong> (merilno mesto {})<br>Izbrano obdobje: {} do {}<br><span class='small'>Pripravljeno (UTC): {} | Koledar Europe/Ljubljana | Testni podatki</span></p><table class='summary'><tbody>{}</tbody></table>",
        r.meter.id,
        r.from,
        r.to,
        escape_html(&r.generated_at_utc),
        series_rows(s)
    );
    out += &format!(
        "<p><strong>Razlika prevzem - oddaja: {}</strong></p><p class='small'>Razliko za celotno obdobje prikažemo, ko so meritve prevzema in oddaje popolne. Prevzem in oddaja opisujeta izmenjavo z omrežjem. Za izračun celotne porabe hiše ali proizvodnje elektrarne bi potrebovali dodatne meritve.</p>",
        quantity(s.net_import_kwh.as_deref(), "kWh")
    );
    if !s.import.complete || !s.export.complete {
        out += "<p class='note'>Nekatere meritve manjkajo ali niso uporabne. Prikazana energija je vsota uporabnih odčitkov. Vrednosti za manjkajoče intervale ne poznamo.</p>";
    }
    out += &format!(
        "<p>Največja 15-minutna moč prevzema: <strong>{}</strong><br><span class='small'>Konec intervala UTC: {}</span></p><p class='small'>Uporabni intervali z oznako kakovosti: prevzem {}, oddaja {}. Pomen oznak še ni potrjen. Tudi označena meritev je lahko veljavna.</p>",
        quantity(s.import.maximum_power_kw.as_deref(), "kW"),
        s.import
            .peak_interval_end_utc
            .as_deref()
            .unwrap_or("Ni podatka"),
        s.import.annotated_intervals,
        s.export.annotated_intervals
    );
    if r.rows.len() > 1 {
        out += &chart(r);
    }
    if r.rows.len() == 1 {
        out += "<h2>Podatki po obdobjih</h2>";
        out += &period_table(&r.rows);
    } else {
        out += "<p class='small'>Pregled posameznih obdobij je na naslednjih straneh.</p>";
        for chunk in r.rows.chunks(10) {
            out += &format!(
                "<div class='page'></div><h2>Podatki po obdobjih</h2><p>{name} | {} do {}</p>{}<p class='small'>Oznaka »del« pomeni, da vrstica zajema le del koledarskega meseca ali leta. V stolpcu Pokritost je navedeno, koliko pričakovanih intervalov ima uporabne meritve.</p>",
                r.from,
                r.to,
                period_table(chunk)
            );
        }
    }
    out += "<p class='small'>V tem prikazu so vrednosti zaokrožene na največ tri decimalna mesta. V datotekah CSV in Excel najdete natančne vrednosti. Čas ob odčitku označuje konec 15-minutnega intervala. Izračuni potekajo v UTC. Poročilo ne vključuje denarnega obračuna ali napovedi.</p></body></html>";
    out
}
pub(crate) fn exact_excel(v: &str) -> Option<f64> {
    let n = BigDecimal::from_str(v).ok()?;
    let normalized = n.normalized().to_plain_string();
    let significant = normalized
        .trim_start_matches('-')
        .replace('.', "")
        .trim_start_matches('0')
        .len();
    let f = v.parse::<f64>().ok()?;
    (significant <= 15 && f.is_finite() && BigDecimal::from_str(&f.to_string()).ok()? == n)
        .then_some(f)
}
pub(crate) fn write_value(
    sheet: &mut Worksheet,
    row: u32,
    col: u16,
    value: Option<&str>,
    fmt: &Format,
) -> Result<(), XlsxError> {
    if let Some(value) = value {
        if let Some(n) = exact_excel(value) {
            sheet.write_number_with_format(row, col, n, fmt)?;
        } else {
            sheet.write_string_with_format(row, col, value, fmt)?;
        }
    } else {
        sheet.write_string_with_format(row, col, "Ni podatka", fmt)?;
    }
    Ok(())
}
pub(crate) fn write_date(
    sheet: &mut Worksheet,
    row: u32,
    col: u16,
    v: &str,
    fmt: &Format,
) -> Result<(), XlsxError> {
    use chrono::Datelike;
    let parsed = chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d")
        .map_err(|_| XlsxError::ParameterError("Neveljaven datum poročila.".into()))?;
    if parsed.year() < 1900 {
        sheet.write_string_with_format(row, col, v, fmt)?;
        return Ok(());
    }
    let d = ExcelDateTime::from_ymd(
        parsed.year() as u16,
        parsed.month() as u8,
        parsed.day() as u8,
    )?;
    sheet.write_datetime_with_format(row, col, &d, fmt)?;
    Ok(())
}
pub fn report_xlsx(r: &ReportData) -> Result<Vec<u8>, XlsxError> {
    report_workbook(r)?.save_to_buffer()
}
pub(crate) fn report_workbook(r: &ReportData) -> Result<Workbook, XlsxError> {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Poročilo")?;
    sheet.set_screen_gridlines(false);
    sheet.set_tab_color(Color::RGB(0x243C2F));
    let base = Format::new()
        .set_font_name("Arial")
        .set_font_size(11)
        .set_font_color(Color::RGB(0x243C2F))
        .set_align(FormatAlign::VerticalCenter);
    let title = base.clone().set_font_size(16).set_bold();
    let num = base
        .clone()
        .set_num_format("#,##0.000")
        .set_align(FormatAlign::Right)
        .set_text_wrap();
    let count_format = base
        .clone()
        .set_num_format("#,##0")
        .set_align(FormatAlign::Right);
    let pct = base.clone().set_num_format("0.00\" %\"");
    let head = base
        .clone()
        .set_bold()
        .set_background_color(Color::RGB(0x243C2F))
        .set_font_color(Color::White)
        .set_align(FormatAlign::Center)
        .set_text_wrap();
    let text = base.clone().set_text_wrap();
    let date = base
        .clone()
        .set_num_format("yyyy-mm-dd")
        .set_align(FormatAlign::Left);
    sheet.set_column_width(0, 42)?;
    sheet.set_column_range_width(1, 8, 22)?;
    sheet.set_row_height(1, 26)?;
    sheet.write_string_with_format(1, 0, "elektrarna.si", &title)?;
    sheet.write_string_with_format(3, 0, "Pregled električne energije", &title)?;
    sheet.set_row_height(
        4,
        (r.meter.name.chars().count().div_ceil(40).max(1) * 16) as f64,
    )?;
    sheet.write_string_with_format(4, 0, &r.meter.name, &text)?;
    sheet.write_string_with_format(5, 0, "Merilno mesto ID", &base)?;
    sheet.write_string_with_format(5, 1, r.meter.id.to_string(), &base)?;
    sheet.write_string_with_format(6, 0, "Od", &base)?;
    write_date(sheet, 6, 1, &r.from, &date)?;
    sheet.write_string_with_format(6, 2, "Do vključno", &base)?;
    write_date(sheet, 6, 3, &r.to, &date)?;
    sheet.write_string_with_format(7, 0, "Pripravljeno UTC", &base)?;
    sheet.write_string_with_format(7, 1, &r.generated_at_utc, &base)?;
    sheet.write_string_with_format(8, 0, "Testni podatki. Koledar Europe/Ljubljana.", &base)?;
    for (row, label, value) in [
        (
            9,
            "Prevzem iz omrežja (kWh)",
            r.summary.import.energy_kwh.as_deref(),
        ),
        (
            10,
            "Oddaja v omrežje (kWh)",
            r.summary.export.energy_kwh.as_deref(),
        ),
        (
            11,
            "Razlika pri popolnih podatkih (kWh)",
            r.summary.net_import_kwh.as_deref(),
        ),
    ] {
        sheet.set_row_height(row, 32)?;
        sheet.write_string_with_format(row, 0, label, &text)?;
        write_value(sheet, row, 1, value, &num)?;
    }
    sheet.write_string_with_format(13, 0, "Obdobje", &head)?;
    for (col, label) in [
        (1, "Od"),
        (2, "Do vključno"),
        (3, "Prevzem (kWh)"),
        (4, "Oddaja (kWh)"),
        (5, "Razlika (kWh)"),
        (6, "Pokritost prevzema (%)"),
        (7, "Pokritost oddaje (%)"),
        (8, "Del koledarskega\nobdobja"),
    ] {
        sheet.write_string_with_format(13, col, label, &head)?;
    }
    sheet.set_row_height(13, 36)?;
    for (i, row) in r.rows.iter().enumerate() {
        let n = i as u32 + 14;
        sheet.set_row_height(n, 42)?;
        sheet.write_string_with_format(n, 0, &row.label, &base)?;
        write_date(sheet, n, 1, &row.from, &date)?;
        write_date(sheet, n, 2, &row.to, &date)?;
        for (col, v) in [
            (3, row.summary.import.energy_kwh.as_deref()),
            (4, row.summary.export.energy_kwh.as_deref()),
            (5, row.summary.net_import_kwh.as_deref()),
        ] {
            write_value(sheet, n, col, v, &num)?;
        }
        write_value(
            sheet,
            n,
            6,
            Some(&row.summary.import.coverage_percent),
            &pct,
        )?;
        write_value(
            sheet,
            n,
            7,
            Some(&row.summary.export.coverage_percent),
            &pct,
        )?;
        sheet.write_string_with_format(
            n,
            8,
            if row.calendar_partial { "Da" } else { "Ne" },
            &base,
        )?;
    }
    sheet.set_freeze_panes(14, 1)?;
    sheet.autofilter(13, 0, 13 + r.rows.len() as u32, 8)?;
    sheet.set_landscape();
    sheet.set_paper_size(9);
    sheet.set_print_scale(70);
    sheet.set_repeat_rows(13, 13)?;
    let details = book.add_worksheet();
    details.set_name("Pokritost")?;
    details.set_screen_gridlines(false);
    details.set_column_range_width(0, 13, 22)?;
    details.set_column_width(0, 30)?;
    details.set_column_width(1, 22)?;
    let labels = [
        "Obdobje",
        "Smer",
        "Pričakovani intervali",
        "Prejeti intervali",
        "Uporabni intervali",
        "Manjkajoči intervali",
        "Podvojeni intervali",
        "Neveljavni zapisi",
        "Uporabni z oznako",
        "Povprečna moč (kW)",
        "Največja moč (kW)",
        "Konec največjega intervala UTC",
        "Začetek obdobja UTC",
        "Konec obdobja UTC",
    ];
    for (c, l) in labels.iter().enumerate() {
        details.write_string_with_format(0, c as u16, *l, &head)?;
    }
    details.set_row_height(0, 44)?;
    let mut write = |n: u32,
                     label: &str,
                     v: &ReportSeries,
                     direction: &str,
                     start: &str,
                     end: &str|
     -> Result<(), XlsxError> {
        details.set_row_height(n, 38)?;
        details.write_string_with_format(n, 0, label, &base)?;
        details.write_string_with_format(n, 1, direction, &base)?;
        for (c, count) in [
            v.expected_intervals,
            v.received_intervals,
            v.usable_intervals,
            v.missing_intervals,
            v.duplicate_intervals,
            v.invalid_readings,
            v.annotated_intervals,
        ]
        .iter()
        .enumerate()
        {
            details.write_number_with_format(n, c as u16 + 2, *count as f64, &count_format)?;
        }
        write_value(details, n, 9, v.average_power_kw.as_deref(), &num)?;
        write_value(details, n, 10, v.maximum_power_kw.as_deref(), &num)?;
        details.write_string_with_format(
            n,
            11,
            v.peak_interval_end_utc.as_deref().unwrap_or("Ni podatka"),
            &base,
        )?;
        details.write_string_with_format(n, 12, start, &base)?;
        details.write_string_with_format(n, 13, end, &base)?;
        Ok(())
    };
    write(
        1,
        "Celotni izbor",
        &r.summary.import,
        "Prevzem",
        &r.start_utc,
        &r.end_utc,
    )?;
    write(
        2,
        "Celotni izbor",
        &r.summary.export,
        "Oddaja",
        &r.start_utc,
        &r.end_utc,
    )?;
    for (i, row) in r.rows.iter().enumerate() {
        write(
            i as u32 * 2 + 3,
            &row.label,
            &row.summary.import,
            "Prevzem",
            &row.start_utc,
            &row.end_utc,
        )?;
        write(
            i as u32 * 2 + 4,
            &row.label,
            &row.summary.export,
            "Oddaja",
            &row.start_utc,
            &row.end_utc,
        )?;
    }
    details.set_freeze_panes(1, 2)?;
    details.autofilter(0, 0, 2 + r.rows.len() as u32 * 2, 13)?;
    let notes = book.add_worksheet();
    notes.set_name("O podatkih")?;
    notes.set_screen_gridlines(false);
    notes.set_column_width(0, 115)?;
    for(i,text)in["Vir: obstoječe testne meritve merilnega mesta v elektrarna.si.","Poročilo, pregled na zaslonu in drugi izvozi temeljijo na istih podatkih, prebranih ob pripravi poročila.","Prevzem iz omrežja ni celotna poraba objekta. Oddaja ni celotna proizvodnja elektrarne.","Razliko prikažemo, ko so meritve prevzema in oddaje popolne in uporabne. Oznaka »Ni podatka« pomeni, da je vrednost neznana.","Vrednosti z več kot 15 pomembnimi števkami so v Excelu zapisane kot besedilo, da ohranijo svojo natančnost.","Časovna značka pomeni konec 15-minutnega intervala. Časovne značke so zapisane v UTC, koledarski dnevi pa sledijo lokalnemu času (Europe/Ljubljana).","Pokritost vključuje uporabne označene meritve. Pomen oznak kakovosti še ni potrjen.","Vrednosti izračuna strežnik v Rustu. Excelov izvoz vsebuje že izračunane vrednosti."].iter().enumerate(){notes.write_string_with_format(i as u32,0,*text,&base)?;}
    let grouping = if r.grouping == Grouping::Month {
        "Združevanje: po mesecih."
    } else {
        "Združevanje: po letih."
    };
    notes.write_string_with_format(9, 0, grouping, &base)?;
    Ok(book)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spreadsheet_precision_guard_never_silently_truncates_significant_digits() {
        assert_eq!(exact_excel("0"), Some(0.0));
        assert_eq!(exact_excel("1.23456789012345"), Some(1.23456789012345));
        assert!(exact_excel("9007199254740993").is_none());
        assert!(exact_excel("0.00000000000000000001").is_some());
        assert!(exact_excel("1.00000000000000000001").is_none());
        assert_eq!(exact_excel("-1.25"), Some(-1.25));
    }
    #[test]
    fn meter_names_are_escaped_before_html_rendering() {
        assert_eq!(
            escape_html("<script>\"&'"),
            "&lt;script&gt;&quot;&amp;&#39;"
        );
    }
}
