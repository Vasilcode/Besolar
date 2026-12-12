use std::collections::{BTreeMap, btree_map::Entry};

use backend::calculations::periods::date_range;
use bigdecimal::BigDecimal;
use chrono::{DateTime, LocalResult, NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Timelike, Utc};
use chrono_tz::Europe::Ljubljana;
use csv::{ReaderBuilder, StringRecord};
use serde::Serialize;

use super::super::provider::{Reading, decimal, valid_eimm, valid_gsrn};
use crate::measurement_api::measurements::{EXPORT_ENERGY, IMPORT_ENERGY, IMPORT_POWER};

const REGISTERS: [&str; 3] = [IMPORT_ENERGY, EXPORT_ENERGY, IMPORT_POWER];
const MAX_ROWS: usize = 110_000;

#[derive(Debug)]
pub struct FileError {
    pub message: &'static str,
    pub line: Option<u64>,
}

fn invalid(message: &'static str) -> FileError {
    FileError {
        message,
        line: None,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub eimm: String,
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub series: Vec<Series>,
    pub duplicates: u32,
    pub ambiguous_rows: u32,
    pub readings: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Series {
    kind: &'static str,
    readings: u32,
    missing_intervals: u32,
}

pub struct Parsed {
    pub summary: Summary,
    pub gsrn: String,
    pub readings: Vec<Reading>,
}

struct Columns {
    eimm: usize,
    gsrn: usize,
    time: usize,
    values: [Option<usize>; 3],
}

fn columns(record: &StringRecord) -> Option<Columns> {
    let labels: Vec<String> = record
        .iter()
        .map(|field| {
            field
                .trim_start_matches('\u{feff}')
                .to_lowercase()
                .replace('−', "-")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let find = |names: &[&str]| {
        let mut matches = labels
            .iter()
            .enumerate()
            .filter(|(_, key)| names.contains(&key.as_str()));
        let index = matches.next().map(|(index, _)| index);
        if matches.next().is_some() {
            return Err(());
        }
        Ok(index)
    };
    let values = [
        find(&["energija a+", "energija a+ [kwh]", "energija a+ (kwh)"]).ok()?,
        find(&["energija a-", "energija a- [kwh]", "energija a- (kwh)"]).ok()?,
        find(&[
            "p+ prejeta delovna moč",
            "p+ prevzeta delovna moč",
            "p+ prejeta delovna moč [kw]",
            "p+ prejeta delovna moč (kw)",
        ])
        .ok()?,
    ];
    if values.iter().all(Option::is_none) {
        return None;
    }
    Some(Columns {
        eimm: find(&["merilno mesto", "eimm"]).ok()??,
        gsrn: find(&["gsrn mm"]).ok()??,
        time: find(&["časovna značka"]).ok()??,
        values,
    })
}

struct Row {
    times: LocalResult<DateTime<Utc>>,
    original: String,
    values: [Option<BigDecimal>; 3],
    line: u64,
}

pub fn parse(input: &[u8], now: DateTime<Utc>) -> Result<Parsed, FileError> {
    let input = input.strip_prefix(b"\xef\xbb\xbf").unwrap_or(input);
    if input
        .split(|byte| *byte == b'\n')
        .next()
        .is_some_and(|line| line.len() > 4096)
    {
        return Err(invalid("Glava izvoza CSV je predolga."));
    }
    let Some((mut reader, columns)) = [b',', b';'].into_iter().find_map(|delimiter| {
        let mut reader = ReaderBuilder::new()
            .delimiter(delimiter)
            .trim(csv::Trim::All)
            .from_reader(input);
        let columns = columns(reader.headers().ok()?)?;
        Some((reader, columns))
    }) else {
        return Err(invalid(
            "Oblika datoteke ni prepoznana. Uporabite izvoz CSV iz razdelka 15 minutni podatki na portalu Moj Elektro.",
        ));
    };
    let mut record = StringRecord::new();
    let mut rows = Vec::new();
    let mut identity: Option<(String, String)> = None;
    let mut from = NaiveDate::MAX;
    let mut to = NaiveDate::MIN;
    let mut ambiguous = BTreeMap::<NaiveDate, Vec<usize>>::new();
    while reader.read_record(&mut record).map_err(|error| FileError {
        message: "Vrstice ni mogoče prebrati. Na portalu Moj Elektro znova izvozite CSV.",
        line: error.position().map(csv::Position::line),
    })? {
        let line = record.position().map_or(0, csv::Position::line);
        let error = |message| FileError {
            message,
            line: Some(line),
        };
        if rows.len() == MAX_ROWS {
            return Err(invalid(
                "Izvoz vsebuje preveč vrstic. Na portalu izberite krajše obdobje.",
            ));
        }
        let eimm = &record[columns.eimm];
        let gsrn = &record[columns.gsrn];
        if !valid_eimm(eimm) || !valid_gsrn(gsrn) {
            return Err(error("V izvozu manjka veljavna oznaka EIMM ali GSRN."));
        }
        if let Some((expected_eimm, expected_gsrn)) = &identity {
            if (eimm, gsrn) != (expected_eimm, expected_gsrn) {
                return Err(error(
                    "Datoteka vsebuje več merilnih mest. Izvozite ločeno datoteko za vsako mesto.",
                ));
            }
        } else {
            identity = Some((eimm.into(), gsrn.into()));
        }
        let original = &record[columns.time];
        let Some((times, first)) = timestamp(original) else {
            return Err(error("Časovna oznaka ne označuje veljavne četrt ure."));
        };
        if first > now || first < DateTime::from_timestamp(0, 0).unwrap() {
            return Err(error("Časovna oznaka je zunaj dovoljenega obdobja."));
        }
        let day = (first - TimeDelta::seconds(1))
            .with_timezone(&Ljubljana)
            .date_naive();
        from = from.min(day);
        to = to.max(day);
        let mut values = [None, None, None];
        for (index, column) in columns.values.into_iter().enumerate() {
            let Some(column) = column else {
                continue;
            };
            let raw = &record[column];
            if raw.is_empty() || raw == "-" {
                continue;
            }
            let value = decimal(&raw.replace(',', "."))
                .ok_or_else(|| error("Vrednost meritve ni veljavno decimalno število."))?;
            values[index] = Some(value);
        }
        if matches!(times, LocalResult::Ambiguous(..)) {
            ambiguous.entry(day).or_default().push(rows.len());
        }
        rows.push(Row {
            times,
            original: original.into(),
            values,
            line,
        });
    }
    let Some((eimm, gsrn)) = identity else {
        return Err(invalid("Datoteka ne vsebuje vrstic z meritvami."));
    };
    let period = date_range(&from.to_string(), &to.to_string())
        .map_err(|_| invalid("Izberite izvoz za največ 1096 dni."))?;
    let expected = ((period.end - period.start).num_minutes() / 15) as u32;
    let mut ambiguous_rows = 0;
    for indices in ambiguous.values() {
        ambiguous_rows += resolve_repeated_hour(&mut rows, indices);
    }
    let mut readings = BTreeMap::new();
    let mut counts = [0; 3];
    let mut duplicates = 0;
    for row in rows {
        let LocalResult::Single(time) = row.times else {
            continue;
        };
        for (index, value) in row.values.into_iter().enumerate() {
            let Some(value) = value else {
                continue;
            };
            let register = REGISTERS[index];
            let utc = time.naive_utc();
            match readings.entry((utc, register)) {
                Entry::Vacant(slot) => {
                    slot.insert(Reading {
                        utc,
                        original: row.original.clone(),
                        register,
                        value,
                        qualities: vec![],
                    });
                    counts[index] += 1;
                }
                Entry::Occupied(slot) if slot.get().value == value => duplicates += 1,
                Entry::Occupied(_) => {
                    return Err(FileError {
                        message: "Isti interval ima dve različni vrednosti. Na portalu znova izvozite meritve.",
                        line: Some(row.line),
                    });
                }
            }
        }
    }
    if readings.is_empty() {
        return Err(invalid(if ambiguous_rows > 0 {
            "Izvoz vsebuje le meritve iz ponovljene jesenske ure, katerih časa ni mogoče določiti."
        } else {
            "V izvozu ni vrednosti prevzema, oddaje ali povprečne moči prevzema."
        }));
    }
    let series = ["import", "export", "power"]
        .into_iter()
        .enumerate()
        .filter(|(index, _)| columns.values[*index].is_some())
        .map(|(index, kind)| Series {
            kind,
            readings: counts[index],
            missing_intervals: expected - counts[index],
        })
        .collect();
    let summary = Summary {
        eimm,
        from,
        to,
        series,
        duplicates,
        ambiguous_rows,
        readings: readings.len() as u32,
    };
    Ok(Parsed {
        summary,
        gsrn,
        readings: readings.into_values().collect(),
    })
}

fn timestamp(raw: &str) -> Option<(LocalResult<DateTime<Utc>>, DateTime<Utc>)> {
    if raw.len() > 40 {
        return None;
    }
    let times = if let Ok(explicit) = DateTime::parse_from_rfc3339(raw) {
        LocalResult::Single(explicit.to_utc())
    } else {
        let local = [
            "%Y-%m-%dT%H:%M",
            "%Y-%m-%dT%H:%M:%S",
            "%Y-%m-%d %H:%M:%S",
            "%d.%m.%Y %H:%M:%S",
            "%d.%m.%Y %H:%M",
        ]
        .iter()
        .find_map(|format| NaiveDateTime::parse_from_str(raw, format).ok())?;
        Ljubljana
            .from_local_datetime(&local)
            .map(|local| local.to_utc())
    };
    let first = times.earliest()?;
    (first.timestamp().rem_euclid(900) == 0 && first.timestamp_subsec_nanos() == 0)
        .then_some((times, first))
}

fn resolve_repeated_hour(rows: &mut [Row], indices: &[usize]) -> u32 {
    if indices.len() != 8 || !indices.windows(2).all(|pair| pair[1] == pair[0] + 1) {
        return indices.len() as u32;
    }
    for (offset, index) in indices.iter().enumerate() {
        let Some(time) = rows[*index].times.earliest() else {
            return indices.len() as u32;
        };
        if time.minute() != (offset as u32 % 4) * 15 {
            return indices.len() as u32;
        }
    }
    for (offset, index) in indices.iter().enumerate() {
        let times = rows[*index].times;
        rows[*index].times = LocalResult::Single(
            if offset < 4 {
                times.earliest()
            } else {
                times.latest()
            }
            .expect("checked ambiguous row"),
        );
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "Merilno mesto,GSRN MM,Časovna značka,Leto,Mesec,Energija A+,Energija A-,Energija R+,Energija R-,P+ Prejeta delovna moč,P- Oddana delovna moč";
    const ID: &str = "4-123456,123456789012345678";

    fn read(rows: String) -> Result<Parsed, FileError> {
        parse(
            format!("\u{feff}{HEADER}\r\n{rows}").as_bytes(),
            "2026-12-10T12:15:00Z".parse().unwrap(),
        )
    }

    #[test]
    fn sample_layout_preserves_decimal_precision_zero_and_midnight() {
        let data = read(format!("{ID},2024-04-16T00:15,2024,4,\"0.04300000000000000001\",,0.0000,0.0710,0.1720,0.0000\r\n{ID},2024-04-17T00:00,2024,4,0,0,,,0,\r\n")).unwrap();
        assert_eq!(data.summary.from.to_string(), "2024-04-16");
        assert_eq!(data.summary.to, data.summary.from);
        assert_eq!(data.summary.series[0].missing_intervals, 94);
        assert_eq!(data.summary.series[1].missing_intervals, 95);
        assert_eq!(
            data.readings[0].value.to_plain_string(),
            "0.04300000000000000001"
        );
        assert_eq!(data.readings[2].value, 0);
    }

    #[test]
    fn repeated_hour_requires_two_complete_ordered_sequences() {
        let row = |time| format!("{ID},2026-10-25T{time},2026,10,1,0,,,4,\n");
        let complete: String = [
            "02:00", "02:15", "02:30", "02:45", "02:00", "02:15", "02:30", "02:45", "03:00",
        ]
        .into_iter()
        .map(row)
        .collect();
        let result = read(complete).unwrap();
        assert_eq!(result.summary.ambiguous_rows, 0);
        assert_eq!(result.summary.series[0].readings, 9);
        assert_eq!(result.summary.series[0].missing_intervals, 91);
        let partial = read(row("02:15") + &row("03:00")).unwrap();
        assert_eq!(partial.summary.ambiguous_rows, 1);
        assert_eq!(partial.summary.series[0].readings, 1);
        let explicit = read(row("02:15:00+02:00") + &row("02:15:00+01:00")).unwrap();
        assert_eq!(explicit.summary.series[0].readings, 2);
    }

    #[test]
    fn duplicate_and_mixed_meter_rows_do_not_corrupt_a_series() {
        let row = format!("{ID},2026-03-29T03:00,2026,3,1,0,,,4,\n");
        let result = read(row.clone() + &row).unwrap();
        assert_eq!(result.summary.duplicates, 3);
        assert_eq!(result.summary.series[0].missing_intervals, 91);
        assert!(read(row.clone() + &row.replace(",1,0,", ",2,0,")).is_err());
        assert!(read(row.clone() + &row.replace("4-123456", "4-71234")).is_err());
        assert!(read(row.replace("T03:00", "T02:00")).is_err());
    }
}
