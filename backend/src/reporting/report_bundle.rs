use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportProfile {
    #[default]
    Lite,
    Pro,
}
impl ReportProfile {
    pub fn title(self) -> &'static str {
        if self == Self::Pro {
            "Elektrarna Pro"
        } else {
            "Elektrarna Lite"
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SectionOverview {
    pub title: String,
    pub charts: usize,
    pub tables: usize,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportEdition {
    pub profile: ReportProfile,
    pub bundle_id: String,
    pub analysis_from: String,
    pub analysis_to: String,
    pub detail_date: String,
    pub sections: Vec<SectionOverview>,
    pub settings: Vec<String>,
}
#[derive(Serialize)]
pub struct Bundle {
    pub created_at: String,
    pub profile: ReportProfile,
    pub settings: Vec<String>,
    pub sections: Vec<Section>,
}
#[derive(Serialize)]
pub struct Section {
    pub title: String,
    pub notes: Vec<String>,
    pub charts: Vec<Plot>,
    pub tables: Vec<Table>,
}
#[derive(Serialize)]
pub struct Plot {
    pub title: String,
    pub unit: String,
    pub kind: String,
    pub labels: Vec<String>,
    pub series: Vec<PlotSeries>,
    pub heat: Vec<HeatCell>,
}
#[derive(Serialize)]
pub struct PlotSeries {
    pub name: String,
    pub color: String,
    pub values: Vec<Option<String>>,
}
#[derive(Serialize)]
pub struct HeatCell {
    pub date: String,
    pub hour: u32,
    pub end_utc: String,
    pub value: Option<String>,
    pub complete: bool,
}
#[derive(Serialize)]
pub struct Table {
    pub title: String,
    pub columns: Vec<String>,
    pub numeric: Vec<usize>,
    pub rows: Vec<Vec<Option<String>>>,
}
impl Section {
    pub fn new(title: &str) -> Self {
        Self {
            title: title.into(),
            notes: vec![],
            charts: vec![],
            tables: vec![],
        }
    }
    pub fn table(
        &mut self,
        title: &str,
        columns: &[&str],
        numeric: &[usize],
        rows: Vec<Vec<Option<String>>>,
    ) {
        self.tables.push(Table {
            title: title.into(),
            columns: columns.iter().map(|s| s.to_string()).collect(),
            numeric: numeric.to_vec(),
            rows,
        });
    }
    pub fn plot(
        &mut self,
        title: &str,
        unit: &str,
        kind: &str,
        labels: Vec<String>,
        series: Vec<PlotSeries>,
    ) {
        self.charts.push(Plot {
            title: title.into(),
            unit: unit.into(),
            kind: kind.into(),
            labels,
            series,
            heat: vec![],
        });
    }
}
pub fn array<'a>(v: &'a Value, path: &str) -> &'a [Value] {
    v.pointer(path)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}
pub fn text(v: &Value, path: &str) -> Option<String> {
    let v = v.pointer(path)?;
    if v.is_null() {
        None
    } else if let Some(s) = v.as_str() {
        Some(s.into())
    } else if let Some(b) = v.as_bool() {
        Some(if b { "Da" } else { "Ne" }.into())
    } else {
        Some(v.to_string())
    }
}
pub fn label(v: &Value, path: &str) -> String {
    text(v, path).unwrap_or_else(|| "Ni podatka".into())
}
pub fn series(name: &str, color: &str, rows: &[Value], path: &str) -> PlotSeries {
    PlotSeries {
        name: name.into(),
        color: color.into(),
        values: rows.iter().map(|v| text(v, path)).collect(),
    }
}
pub const IMPORT: &str = "#2563EB";
pub const EXPORT: &str = "#C55A11";
pub const REFERENCE: &str = "#64748B";

pub fn quality(v: &Value, pro: bool) -> Section {
    let mut s = Section::new("Pokritost in kakovost");
    s.notes.push("Izmerjena ničla je veljaven odčitek. Pri seštevanju izpustimo manjkajoče, podvojene in neveljavne intervale. Uporabne meritve z oznako kakovosti upoštevamo, čeprav pomen teh oznak še ni potrjen.".into());
    for row in array(v, "/series")
        .iter()
        .filter(|r| pro || r["quantity"] == "energy")
    {
        let title = label(row, "/label");
        let fields = [
            ("Pričakovani intervali", "expectedIntervals"),
            ("Prejeti intervali", "receivedIntervals"),
            ("Uporabni intervali", "usableIntervals"),
            ("Manjkajoči intervali", "missingIntervals"),
            ("Podvojeni intervali", "duplicateIntervals"),
            ("Neveljavni zapisi", "invalidReadings"),
            ("Uporabni z oznako", "annotatedIntervals"),
        ];
        let mut rows: Vec<_> = fields
            .iter()
            .map(|(name, key)| {
                vec![
                    Some((*name).into()),
                    text(row, &format!("/analysis/coverage/{key}")),
                ]
            })
            .collect();
        rows.push(vec![
            Some("Izmerjene ničle".into()),
            text(row, "/zeroIntervals"),
        ]);
        rows.push(vec![
            Some("Zadnji uporaben konec intervala UTC".into()),
            text(row, "/lastUsableIntervalEndUtc"),
        ]);
        s.table(&title, &["Kazalnik", "Vrednost"], &[1], rows);
        for (key, name) in [
            ("missing", "Manjkajoči intervali"),
            ("duplicate", "Podvojeni intervali"),
            ("invalid", "Neveljavni intervali"),
            ("annotated", "Uporabni z oznako"),
        ] {
            let ranges = array(row, &format!("/{key}/items"));
            if !ranges.is_empty() {
                s.table(
                    &format!("{title}: {name}"),
                    &["Od UTC", "Do UTC", "Intervali"],
                    &[2],
                    ranges
                        .iter()
                        .map(|r| {
                            vec![
                                text(r, "/startUtc"),
                                text(r, "/endUtc"),
                                text(r, "/intervals"),
                            ]
                        })
                        .collect(),
                );
            }
            if row[key]["truncated"] == true {
                s.notes.push(format!(
                    "{title}, {name}. Na seznamu je prvih 100 zaporedij. Skupno število zaporedij: {}.",
                    label(row, &format!("/{key}/totalRanges"))
                ));
            }
        }
    }
    s
}
pub fn night(v: &Value) -> Section {
    let mut s = Section::new("Nočni odjem in osnovna obremenitev");
    let start = v["startHour"].as_u64().unwrap_or(0);
    let end = v["endHour"].as_u64().unwrap_or(0);
    let baseline = text(v, "/summary/baseline/estimateKw")
        .map(|v| format!("{v} kW"))
        .unwrap_or_else(|| "še ni na voljo".into());
    let eligible = label(v, "/summary/baseline/eligibleNights");
    s.notes.push(format!("Izbrane nočne ure so {start:02}:00–{end:02}:00 po lokalnem času (Europe/Ljubljana). Prvo in zadnjo noč prikažemo le v mejah izbranega obdobja. Ocena osnovnega odjema: {baseline}. Število celih noči, primernih za oceno, je {eligible}. Iz odjema ne moremo razbrati celotne porabe hiše ali ugotoviti, katere naprave so bile vključene."));
    let rows = array(v, "/nights");
    let labels = rows.iter().map(|r| label(r, "/date")).collect::<Vec<_>>();
    s.plot(
        "Energija v nočnih oknih",
        "kWh",
        "bars",
        labels.clone(),
        vec![
            series("Iz omrežja", IMPORT, rows, "/import/energyKwh"),
            series("V omrežje", EXPORT, rows, "/export/energyKwh"),
        ],
    );
    s.plot(
        "Povprečna moč v nočnih oknih",
        "kW",
        "bars",
        labels,
        vec![
            series("Iz omrežja", IMPORT, rows, "/import/averagePowerKw"),
            series("V omrežje", EXPORT, rows, "/export/averagePowerKw"),
        ],
    );
    s.table(
        "Nočna okna in pokritost",
        &[
            "Začetni dan",
            "Prevzem kWh",
            "Oddaja kWh",
            "Odjem: uporabni",
            "Pričakovani",
            "Odrezano okno",
        ],
        &[1, 2, 3, 4],
        rows.iter()
            .map(|r| {
                vec![
                    text(r, "/date"),
                    text(r, "/import/energyKwh"),
                    text(r, "/export/energyKwh"),
                    text(r, "/import/usableIntervals"),
                    text(r, "/import/expectedIntervals"),
                    text(r, "/calendarPartial"),
                ]
            })
            .collect(),
    );
    s
}
fn pattern_status(value: &Value, path: &str) -> Option<String> {
    text(value, path).map(|s| {
        match s.as_str() {
            "compared" => "Primerjava je na voljo",
            "above" => "Nad primerjalnim razponom",
            "below" => "Pod primerjalnim razponom",
            "withinRange" => "V primerjalnem razponu",
            "incompleteCurrent" => "Nepopolne meritve",
            "insufficientHistory" => "Premalo zgodovine",
            "nonexistentHour" => "Ura ne obstaja",
            _ => &s,
        }
        .to_string()
    })
}
pub fn patterns(v: &Value, scope: &str, detail_day: &str) -> Section {
    let mut s = Section::new(&format!("Primerjava s preteklimi meritvami: {scope}"));
    s.notes.push(format!("Za primerjavo uporabimo meritve od {} do {}. Za isto uro na isti dan v tednu potrebujemo vsaj štiri popolne vzorce. Odstopanje pokaže razliko glede na pretekle meritve. Samo iz te razlike ne moremo pojasniti vzroka ali napovedati prihodnjih vrednosti.",label(v,"/referenceFrom"),label(v,"/referenceTo")));
    let days = array(v, "/days");
    let labels = days.iter().map(|d| label(d, "/date")).collect::<Vec<_>>();
    for (direction, name, color) in [("import", "Prevzem", IMPORT), ("export", "Oddaja", EXPORT)] {
        let actual = PlotSeries {
            name: "Izmerjena energija".into(),
            color: color.into(),
            values: days
                .iter()
                .map(|d| {
                    if d[direction]["status"] == "incompleteCurrent" {
                        None
                    } else {
                        text(d, &format!("/{direction}/energyKwh"))
                    }
                })
                .collect(),
        };
        s.plot(
            &format!("{name}: dnevi in zgodovinska osnova"),
            "kWh",
            "line",
            labels.clone(),
            vec![
                actual,
                series(
                    "Zgodovinska osnova",
                    REFERENCE,
                    days,
                    &format!("/{direction}/referenceEnergyKwh"),
                ),
            ],
        );
        s.table(
            &format!("{name}: dnevna primerjava"),
            &[
                "Dan",
                "Izmerjeno kWh",
                "Osnova kWh",
                "Razlika kWh",
                "Stanje",
            ],
            &[1, 2, 3],
            days.iter()
                .map(|d| {
                    vec![
                        text(d, "/date"),
                        text(d, &format!("/{direction}/energyKwh")),
                        text(d, &format!("/{direction}/referenceEnergyKwh")),
                        text(d, &format!("/{direction}/differenceKwh")),
                        pattern_status(d, &format!("/{direction}/status")),
                    ]
                })
                .collect(),
        );
        if let Some(day) = days.iter().find(|d| d["date"] == detail_day) {
            let hours = array(day, "/hours");
            let weekday = day["weekday"].as_u64().unwrap_or(1) as usize;
            let reference = &v["referenceProfiles"][weekday - 1]["hours"];
            let mut bands = vec![PlotSeries {
                name: "Izmerjena moč".into(),
                color: color.into(),
                values: hours
                    .iter()
                    .map(|h| {
                        if h[direction]["status"] == "incompleteCurrent"
                            || h[direction]["status"] == "nonexistentHour"
                        {
                            None
                        } else {
                            text(h, &format!("/{direction}/averagePowerKw"))
                        }
                    })
                    .collect(),
            }];
            for (key, title, color) in [
                ("medianPowerKw", "Zgodovinska mediana", REFERENCE),
                ("lowerFenceKw", "Spodnja meja metode", "#94A3B8"),
                ("upperFenceKw", "Zgornja meja metode", "#94A3B8"),
            ] {
                bands.push(PlotSeries {
                    name: title.into(),
                    color: color.into(),
                    values: hours
                        .iter()
                        .enumerate()
                        .map(|(i, h)| {
                            if h[direction]["status"] == "nonexistentHour" {
                                None
                            } else {
                                text(&reference[i], &format!("/{direction}/{key}"))
                            }
                        })
                        .collect(),
                });
            }
            s.plot(
                &format!("{name}: urni pogled za {detail_day}"),
                "kW",
                "step",
                hours
                    .iter()
                    .map(|h| format!("{:02}:00", h["hour"].as_u64().unwrap_or(0)))
                    .collect(),
                bands,
            );
            s.notes.push(format!("Na grafu so urne meritve za izbrani dan ({detail_day}). Ob jesenskem premiku ure obe ponovitvi prikažemo skupaj in upoštevamo njuno trajanje. Ob spomladanskem premiku polje za preskočeno uro ostane prazno."));
        }
    }
    s
}
pub fn duration(v: &Value, pro: bool) -> Section {
    let mut s = Section::new("Konice in trajanje obremenitve");
    s.notes.push("Moč je povprečje v 15 minutah. Za analizo uporabimo prag, ki ste ga izbrali neodvisno od dogovorjene obračunske moči. Seznama največjih obremenitev in zaporedij sta lahko skrajšana. Skupni rezultat vseeno zajema vse uporabne intervale.".into());
    for row in array(v, "/series") {
        let name = if row["direction"] == "import" {
            "Prevzem"
        } else {
            "Oddaja"
        };
        let color = if name == "Prevzem" { IMPORT } else { EXPORT };
        let peaks = array(row, "/peaks/items");
        s.plot(
            &format!("{name}: največji intervali (konec UTC)"),
            "kW",
            "bars",
            peaks.iter().map(|r| label(r, "/endUtc")).collect(),
            vec![series(name, color, peaks, "/powerKw")],
        );
        s.table(
            &format!("{name}: največji 15-minutni intervali"),
            &[
                "Začetek UTC",
                "Konec UTC",
                "Moč kW",
                "Energija kWh",
                "Oznaka",
            ],
            &[2, 3],
            peaks
                .iter()
                .map(|r| {
                    vec![
                        text(r, "/startUtc"),
                        text(r, "/endUtc"),
                        text(r, "/powerKw"),
                        text(r, "/energyKwh"),
                        text(r, "/annotated"),
                    ]
                })
                .collect(),
        );
        s.notes.push(format!("{name}: največ 20 največjih intervalov (seznam skrajšan: {}), največ 50 zaporedij nad pragom (seznam skrajšan: {}).",label(row,"/peaks/truncated"),label(row,"/threshold/runs/truncated")));
        s.table(
            &format!("{name}: povzetek praga"),
            &["Kazalnik", "Vrednost"],
            &[1],
            [
                ("Prag kW", "/threshold/powerKw"),
                ("Intervali nad pragom", "/threshold/aboveIntervals"),
                ("Čas nad pragom h", "/threshold/aboveHours"),
                ("Delež pokritega časa %", "/threshold/abovePercent"),
                ("Energija intervalov nad pragom kWh", "/threshold/energyKwh"),
                ("Število zaporedij", "/threshold/runs/total"),
                ("Najdaljše zaporedje h", "/threshold/runs/longest/hours"),
            ]
            .iter()
            .map(|(a, b)| vec![Some((*a).into()), text(row, b)])
            .collect(),
        );
        s.table(
            &format!("{name}: zaporedja nad pragom"),
            &[
                "Od UTC",
                "Do UTC",
                "Trajanje h",
                "Energija kWh",
                "Največ kW",
            ],
            &[2, 3, 4],
            array(row, "/threshold/runs/items")
                .iter()
                .map(|r| {
                    vec![
                        text(r, "/startUtc"),
                        text(r, "/endUtc"),
                        text(r, "/hours"),
                        text(r, "/energyKwh"),
                        text(r, "/maximumPowerKw"),
                    ]
                })
                .collect(),
        );
        if pro {
            let points = array(row, "/points");
            s.plot(
                &format!("{name}: krivulja trajanja moči"),
                "kW",
                "duration",
                points.iter().map(|r| label(r, "/hours")).collect(),
                vec![series(name, color, points, "/powerKw")],
            );
            if row["sampled"] == true {
                s.notes.push(format!("{name}: krivuljo rišemo z največ 257 točkami. Med njimi je prikaz približen. Čas nad izbranim pragom izračunamo iz vseh uporabnih intervalov."));
            }
        }
    }
    s
}
pub fn insights(v: &Value, scope: &str, descriptions: &Value) -> Section {
    let mut s = Section::new(&format!("Ugotovitve in naslednji koraki: {scope}"));
    for f in array(v, "/findings") {
        let kind = label(f, "/kind");
        let d = &descriptions["definitions"][&kind];
        let direction = if f["direction"] == "import" {
            "Iz omrežja"
        } else {
            "V omrežje"
        };
        s.notes.push(format!(
            "{direction}: {}. {} Naslednji korak: {}",
            label(d, "/title"),
            label(d, "/explanation"),
            label(d, "/action")
        ));
        let mut rows: Vec<_> = array(f, "/evidence")
            .iter()
            .map(|e| {
                vec![
                    text(e, "/key").map(|key| {
                        descriptions["facts"][&key][0]
                            .as_str()
                            .unwrap_or(&key)
                            .to_string()
                    }),
                    text(e, "/value").map(|v| {
                        format!(
                            "{} {}",
                            v,
                            descriptions["facts"][&label(e, "/key")][1]
                                .as_str()
                                .unwrap_or("")
                        )
                    }),
                ]
            })
            .collect();
        if !f["focus"].is_null() {
            rows.push(vec![
                Some("Začetek poudarjenega obdobja UTC".into()),
                text(f, "/focus/startUtc"),
            ]);
            rows.push(vec![
                Some("Konec poudarjenega obdobja UTC".into()),
                text(f, "/focus/endUtc"),
            ]);
        }
        s.table(
            &format!("{direction}: {}", label(d, "/title")),
            &["Podlaga", "Vrednost"],
            &[1],
            rows,
        );
    }
    s
}
pub fn profile(v: &Value) -> Section {
    let mut s = Section::new("Dnevni profil");
    s.notes.push("Pri izračunu povprečne moči upoštevamo čas, za katerega imamo uporabne meritve. Dneve razvrstimo glede na dan v tednu. Praznik uvrstimo v skupino glede na to, na kateri dan v tednu pade.".into());
    for group in array(v, "/groups") {
        let title = if group["kind"] == "weekday" {
            "Ponedeljek-petek"
        } else {
            "Sobota-nedelja"
        };
        let hours = array(group, "/hours");
        s.plot(
            &format!("{title}: povprečna moč"),
            "kW",
            "step",
            hours
                .iter()
                .map(|h| format!("{:02}:00", h["hour"].as_u64().unwrap_or(0)))
                .collect(),
            vec![
                series("Iz omrežja", IMPORT, hours, "/import/averagePowerKw"),
                series("V omrežje", EXPORT, hours, "/export/averagePowerKw"),
            ],
        );
        s.table(
            title,
            &[
                "Ura",
                "Prevzem kWh",
                "Oddaja kWh",
                "Prevzem kW",
                "Oddaja kW",
                "Pokritost prevzema %",
            ],
            &[1, 2, 3, 4, 5],
            hours
                .iter()
                .map(|h| {
                    vec![
                        text(h, "/hour"),
                        text(h, "/import/energyKwh"),
                        text(h, "/export/energyKwh"),
                        text(h, "/import/averagePowerKw"),
                        text(h, "/export/averagePowerKw"),
                        text(h, "/import/coveragePercent"),
                    ]
                })
                .collect(),
        );
    }
    s
}
pub fn seasons(v: &Value) -> Section {
    let mut s = Section::new("Letni časi in primerjava sezon");
    let rows = array(v, "/seasons");
    let labels = rows.iter().map(|r| label(r, "/label")).collect::<Vec<_>>();
    s.notes.push("Zima se začne decembra in konča februarja naslednje leto. V tabeli so označeni letni časi z delnimi podatki. Različno dolge sezone lažje primerjate po dnevnem povprečju v kWh. Pri tem razlik v vremenu ne upoštevamo.".into());
    s.plot(
        "Prevzem in oddaja po letnih časih",
        "kWh",
        "bars",
        labels.clone(),
        vec![
            series(
                "Iz omrežja",
                IMPORT,
                rows,
                "/summary/series/0/analysis/available/energyKwh",
            ),
            series(
                "V omrežje",
                EXPORT,
                rows,
                "/summary/series/1/analysis/available/energyKwh",
            ),
        ],
    );
    s.plot(
        "Povprečna dnevna energija po letnih časih",
        "kWh/dan",
        "bars",
        labels.clone(),
        vec![
            series("Iz omrežja", IMPORT, rows, "/dailyAverage/importKwh"),
            series("V omrežje", EXPORT, rows, "/dailyAverage/exportKwh"),
        ],
    );
    s.plot(
        "Razlika prevzem-oddaja po letnih časih",
        "kWh",
        "bars",
        labels,
        vec![series(
            "Razlika na skupnih intervalih",
            IMPORT,
            rows,
            "/summary/energyBalance/available/netImportKwh",
        )],
    );
    s.table(
        "Sezonski pregled",
        &[
            "Letni čas",
            "Od",
            "Do",
            "Del sezone",
            "Popolni podatki",
            "Prevzem kWh/dan",
            "Oddaja kWh/dan",
        ],
        &[5, 6],
        rows.iter()
            .map(|r| {
                vec![
                    text(r, "/label"),
                    text(r, "/from"),
                    text(r, "/to"),
                    text(r, "/calendarPartial"),
                    text(r, "/complete"),
                    text(r, "/dailyAverage/importKwh"),
                    text(r, "/dailyAverage/exportKwh"),
                ]
            })
            .collect(),
    );
    s
}
pub fn comparison(v: &Value) -> Section {
    let mut s = Section::new("Primerjava obdobij");
    let rows = array(v, "/metrics");
    s.notes.push(format!("Obdobje od {} do {} primerjamo z obdobjem od {} do {}. Enako trajanje obeh obdobij: {}. Pri izračunu razlik upoštevamo dejansko trajanje vsakega obdobja.",label(v,"/from"),label(v,"/to"),label(v,"/previousFrom"),label(v,"/previousTo"),label(v,"/sameDuration")));
    for (unit, subset) in [
        ("kWh", &rows[..rows.len().min(3)]),
        ("kW", &rows[rows.len().min(3)..]),
    ] {
        let names = if unit == "kWh" {
            vec!["Prevzem", "Oddaja", "Razlika"]
        } else {
            vec!["Povprečna moč", "Največja moč"]
        };
        s.plot(
            &format!("Primerjava: {unit}"),
            unit,
            "bars",
            names.into_iter().map(str::to_string).collect(),
            vec![
                series("Izbrano", IMPORT, subset, "/current"),
                series("Primerjalno", REFERENCE, subset, "/previous"),
            ],
        );
    }
    s.table(
        "Primerjalni kazalniki",
        &[
            "Kazalnik",
            "Enota",
            "Izbrano",
            "Primerjalno",
            "Razlika",
            "Izbor popoln",
            "Primerjava popolna",
        ],
        &[2, 3, 4],
        rows.iter()
            .map(|r| {
                vec![
                    Some(
                        match r["key"].as_str().unwrap_or("") {
                            "importEnergy" => "Prevzem",
                            "exportEnergy" => "Oddaja",
                            "netImport" => "Razlika prevzem-oddaja",
                            "averagePower" => "Povprečna moč",
                            _ => "Največja 15-minutna moč",
                        }
                        .into(),
                    ),
                    text(r, "/unit"),
                    text(r, "/current"),
                    text(r, "/previous"),
                    text(r, "/change/difference"),
                    text(r, "/currentComplete"),
                    text(r, "/previousComplete"),
                ]
            })
            .collect(),
    );
    s
}
pub fn season_comparison(
    current: &Value,
    previous: &Value,
    current_year: i32,
    previous_year: i32,
    kind: &str,
) -> Section {
    let mut section = Section::new("Primerjava istega letnega časa med leti");
    let find = |v: &Value| {
        array(v, "/seasons")
            .iter()
            .find(|r| r["kind"] == kind)
            .cloned()
            .unwrap_or(Value::Null)
    };
    let rows = vec![find(current), find(previous)];
    section.notes.push(format!("Izbrani letni čas je {}. Primerjamo leti {current_year} in {previous_year}. Zimo štejemo k letu, v katerem se konča. Pokritost je navedena posebej za vsako leto. Seštevki zajemajo samo uporabne meritve.",match kind{"winter"=>"zima","spring"=>"pomlad","summer"=>"poletje",_=>"jesen"}));
    section.plot(
        "Isti letni čas med leti",
        "kWh/dan",
        "bars",
        vec![current_year.to_string(), previous_year.to_string()],
        vec![
            series("Iz omrežja", IMPORT, &rows, "/dailyAverage/importKwh"),
            series("V omrežje", EXPORT, &rows, "/dailyAverage/exportKwh"),
        ],
    );
    section.table(
        "Obdobji in dnevna povprečja",
        &[
            "Od",
            "Do",
            "Popolni podatki",
            "Prevzem kWh/dan",
            "Oddaja kWh/dan",
        ],
        &[3, 4],
        rows.iter()
            .map(|r| {
                vec![
                    text(r, "/seasonFrom"),
                    text(r, "/seasonTo"),
                    text(r, "/complete"),
                    text(r, "/dailyAverage/importKwh"),
                    text(r, "/dailyAverage/exportKwh"),
                ]
            })
            .collect(),
    );
    section
}
pub fn finance(v: Option<&Value>) -> Section {
    let mut s = Section::new("Finančni pregled energije");
    let Some(v) = v else {
        s.notes.push("Za finančni izračun v razdelku Finance potrdite cenik in način obračuna za isto obdobje, nato znova pripravite poročilo. Dokler cena ni znana, je ne moremo upoštevati kot nič.".into());
        return s;
    };
    let report = &v["report"];
    let cost = text(report, "/valuation/importCostEur")
        .and_then(|v| v.parse::<bigdecimal::BigDecimal>().ok())
        .map(|v| (-v).normalized().to_plain_string());
    s.plot(
        "Vrednotenje energije v celotnem obdobju",
        "EUR",
        "bars",
        vec![
            "Strošek prevzema".into(),
            "Vrednost oddaje".into(),
            "Saldo energije".into(),
        ],
        vec![PlotSeries {
            name: "EUR".into(),
            color: "#15803D".into(),
            values: vec![
                cost,
                text(report, "/valuation/exportValueEur"),
                text(report, "/valuation/balanceEur"),
            ],
        }],
    );
    let netting = report["model"] == "periodNetting";
    s.notes.push(format!("Model: {}. Upoštevamo samo energijo po potrjenem ceniku, brez DDV, omrežnine in drugih postavk računa. Saldo dobimo tako, da od vrednosti oddaje odštejemo strošek prevzema. Iz njega ne moremo ugotoviti dobička elektrarne ali potrditi prihranka.",if netting{"netiranje celotnega potrjenega obdobja"}else{"ločeno vrednotenje prevzema in oddaje"}));
    s.table(
        "Potrjena cenovna obdobja",
        &["Od", "Do", "Prevzem EUR/kWh", "Oddaja EUR/kWh"],
        &[2, 3],
        array(report, "/pricePeriods")
            .iter()
            .map(|r| {
                vec![
                    text(r, "/from"),
                    text(r, "/to"),
                    text(r, "/importPriceEurKwh"),
                    text(r, "/exportPriceEurKwh"),
                ]
            })
            .collect(),
    );
    s.table(
        "Finančni povzetek",
        &["Kazalnik", "EUR"],
        &[1],
        [
            ("Strošek prevzema", "/valuation/importCostEur"),
            ("Vrednost oddaje", "/valuation/exportValueEur"),
            ("Saldo", "/valuation/balanceEur"),
        ]
        .iter()
        .map(|(a, b)| vec![Some((*a).into()), text(report, b)])
        .collect(),
    );
    for (key, title) in [("months", "Po mesecih"), ("seasons", "Po letnih časih")] {
        let rows = array(report, &format!("/{key}"));
        if !netting {
            let labels = rows.iter().map(|r| label(r, "/label")).collect::<Vec<_>>();
            s.plot(
                &format!("{title}: strošek in vrednost oddaje"),
                "EUR",
                "bars",
                labels.clone(),
                vec![
                    series(
                        "Strošek prevzema",
                        "#DC2626",
                        rows,
                        "/valuation/importCostEur",
                    ),
                    series(
                        "Vrednost oddaje",
                        "#15803D",
                        rows,
                        "/valuation/exportValueEur",
                    ),
                ],
            );
            s.plot(
                &format!("{title}: saldo energije"),
                "EUR",
                "bars",
                labels,
                vec![series("Saldo", "#15803D", rows, "/valuation/balanceEur")],
            );
        }
        s.table(
            title,
            &[
                "Obdobje",
                "Prevzem kWh",
                "Oddaja kWh",
                "Strošek EUR",
                "Vrednost oddaje EUR",
                "Saldo EUR",
            ],
            &[1, 2, 3, 4, 5],
            rows.iter()
                .map(|r| {
                    vec![
                        text(r, "/label"),
                        text(r, "/energy/importKwh"),
                        text(r, "/energy/exportKwh"),
                        text(r, "/valuation/importCostEur"),
                        text(r, "/valuation/exportValueEur"),
                        text(r, "/valuation/balanceEur"),
                    ]
                })
                .collect(),
        );
    }
    if netting {
        s.notes.push("Pri netiranju denarni rezultat izračunamo za celotno potrjeno obračunsko obdobje. V tabelah po mesecih in letnih časih so zato prikazane količine energije v kWh.".into());
    }
    s
}
pub fn overview(v: &Value, pro: bool) -> Section {
    let mut s = Section::new("Izmenjava z omrežjem skozi obdobje");
    let rows = array(v, "/buckets");
    let labels = rows.iter().map(|r| label(r, "/label")).collect::<Vec<_>>();
    s.notes.push(format!("Meritve so združene {}. Delne seštevke prepoznate po oznakah v tabelah in v pregledu kakovosti. Števec meri izmenjavo z omrežjem. Za celotno porabo hiše ali proizvodnjo elektrarne bi potrebovali dodatne meritve.",match v["resolution"].as_str(){Some("hour")=>"po urah",Some("month")=>"po mesecih",_=>"po dnevih"}));
    s.plot(
        "Prevzem in oddaja",
        "kWh",
        "bars",
        labels.clone(),
        vec![
            series(
                "Iz omrežja",
                IMPORT,
                rows,
                "/series/0/analysis/available/energyKwh",
            ),
            series(
                "V omrežje",
                EXPORT,
                rows,
                "/series/1/analysis/available/energyKwh",
            ),
        ],
    );
    s.plot(
        "Razlika na skupnih uporabnih intervalih",
        "kWh",
        "bars",
        labels.clone(),
        vec![series(
            "Prevzem minus oddaja",
            IMPORT,
            rows,
            "/energyBalance/available/netImportKwh",
        )],
    );
    if pro {
        s.plot(
            "Povprečna in največja 15-minutna moč prevzema",
            "kW",
            "line",
            labels,
            vec![
                series(
                    "Povprečna moč",
                    IMPORT,
                    rows,
                    "/series/0/analysis/available/averagePowerKw",
                ),
                series(
                    "Največja 15-minutna moč",
                    EXPORT,
                    rows,
                    "/series/0/analysis/available/maximumPowerKw",
                ),
            ],
        );
    }
    s.table(
        "Časovne skupine",
        &[
            "Obdobje",
            "Prevzem kWh",
            "Oddaja kWh",
            "Razlika kWh",
            "Prevzem popoln",
            "Oddaja popolna",
        ],
        &[1, 2, 3],
        rows.iter()
            .map(|r| {
                vec![
                    text(r, "/label"),
                    text(r, "/series/0/analysis/available/energyKwh"),
                    text(r, "/series/1/analysis/available/energyKwh"),
                    text(r, "/energyBalance/available/netImportKwh"),
                    Some(
                        if r["series"][0]["analysis"]["coverage"]["status"] == "complete" {
                            "Da"
                        } else {
                            "Ne"
                        }
                        .into(),
                    ),
                    Some(
                        if r["series"][1]["analysis"]["coverage"]["status"] == "complete" {
                            "Da"
                        } else {
                            "Ne"
                        }
                        .into(),
                    ),
                ]
            })
            .collect(),
    );
    s
}
pub fn daily(v: &Value, pro: bool) -> Section {
    use crate::calculations::energy::{CalculationWindow, SeriesCalculator, SeriesKind};
    use chrono::DateTime;
    let mut s = Section::new("Izmenjava z omrežjem skozi dan");
    s.notes.push("Vsak stolpec predstavlja 15 minut po lokalnem času (Europe/Ljubljana). Moč je povprečje v tem intervalu. Kjer ni uporabne meritve, je graf prazen.".into());
    let start = DateTime::parse_from_rfc3339(&label(v, "/startUtc"))
        .unwrap()
        .timestamp();
    let end = DateTime::parse_from_rfc3339(&label(v, "/endUtc"))
        .unwrap()
        .timestamp();
    let w = CalculationWindow::new(start, end, 900).unwrap();
    let mut labels = vec![];
    for t in (start..end).step_by(900) {
        labels.push(
            DateTime::from_timestamp(t, 0)
                .unwrap()
                .with_timezone(&chrono_tz::Europe::Ljubljana)
                .format("%H:%M %:z")
                .to_string(),
        );
    }
    let values = |quantity: &str, direction: &str| {
        let source = array(v, "/series")
            .iter()
            .find(|r| r["quantity"] == quantity && r["direction"] == direction);
        let mut calc = SeriesCalculator::new(
            w,
            if quantity == "power" {
                SeriesKind::AveragePower
            } else {
                SeriesKind::Energy
            },
        );
        if let Some(source) = source {
            for row in array(source, "/measurements") {
                if let (Ok(t), Ok(n)) = (
                    DateTime::parse_from_rfc3339(&label(row, "/timestamp")),
                    label(row, "/value").parse(),
                ) {
                    calc.observe(t.timestamp(), &n, row["hasQualityFlags"] == true);
                }
            }
        }
        let usable: std::collections::BTreeMap<_, _> = calc
            .usable()
            .map(|(end, n, _)| (end, n.normalized().to_plain_string()))
            .collect();
        (start + 900..=end)
            .step_by(900)
            .map(|t| usable.get(&t).cloned())
            .collect::<Vec<_>>()
    };
    let imported = values("energy", "import");
    let exported = values("energy", "export");
    let make = |name: &str, color: &str, values| PlotSeries {
        name: name.into(),
        color: color.into(),
        values,
    };
    s.plot(
        "15-minutni prevzem in oddaja",
        "kWh na 15 minut",
        "bars",
        labels.clone(),
        vec![
            make("Iz omrežja", IMPORT, imported.clone()),
            make("V omrežje", EXPORT, exported.clone()),
        ],
    );
    let net = imported
        .iter()
        .zip(&exported)
        .map(|(i, e)| match (i, e) {
            (Some(i), Some(e)) => Some(
                (i.parse::<bigdecimal::BigDecimal>().unwrap()
                    - e.parse::<bigdecimal::BigDecimal>().unwrap())
                .normalized()
                .to_plain_string(),
            ),
            _ => None,
        })
        .collect();
    s.plot(
        "15-minutna razlika na skupnih uporabnih intervalih",
        "kWh na 15 minut",
        "bars",
        labels.clone(),
        vec![make("Prevzem minus oddaja", IMPORT, net)],
    );
    if pro {
        s.plot(
            "15-minutna povprečna moč iz energije",
            "kW",
            "step",
            labels.clone(),
            vec![
                make(
                    "Iz omrežja",
                    IMPORT,
                    imported
                        .iter()
                        .map(|v| {
                            v.as_ref().map(|v| {
                                (v.parse::<bigdecimal::BigDecimal>().unwrap() * 4i32)
                                    .normalized()
                                    .to_plain_string()
                            })
                        })
                        .collect(),
                ),
                make(
                    "V omrežje",
                    EXPORT,
                    exported
                        .iter()
                        .map(|v| {
                            v.as_ref().map(|v| {
                                (v.parse::<bigdecimal::BigDecimal>().unwrap() * 4i32)
                                    .normalized()
                                    .to_plain_string()
                            })
                        })
                        .collect(),
                ),
            ],
        );
        s.plot(
            "Izvorna serija povprečne moči prevzema",
            "kW",
            "step",
            labels,
            vec![make("Izvorna moč", IMPORT, values("power", "import"))],
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn daily_editions_preserve_dst_gaps_zeros_and_directional_validity() {
        for (start, end, count) in [
            ("2026-03-28T23:00:00Z", "2026-03-29T22:00:00Z", 92),
            ("2026-10-24T22:00:00Z", "2026-10-25T23:00:00Z", 100),
        ] {
            let first = chrono::DateTime::parse_from_rfc3339(start).unwrap();
            let timestamp = |n: i64| (first + chrono::Duration::minutes(n * 15)).to_rfc3339();
            let value = json!({"startUtc":start,"endUtc":end,"series":[{"quantity":"energy","direction":"import","measurements":[{"timestamp":timestamp(1),"value":"0","hasQualityFlags":true},{"timestamp":timestamp(3),"value":"-1","hasQualityFlags":false},{"timestamp":timestamp(4),"value":"2","hasQualityFlags":false},{"timestamp":timestamp(4),"value":"2","hasQualityFlags":false}]}]});
            let lite = daily(&value, false);
            let pro = daily(&value, true);
            assert_eq!(lite.charts.len(), 2);
            assert_eq!(pro.charts.len(), 4);
            assert_eq!(lite.charts[0].labels.len(), count);
            assert_eq!(lite.charts[0].series[0].values[0].as_deref(), Some("0"));
            assert!(
                lite.charts[0].series[0].values[1..4]
                    .iter()
                    .all(Option::is_none)
            );
            assert!(lite.charts[1].series[0].values.iter().all(Option::is_none));
            if count == 100 {
                let repeated: Vec<_> = lite.charts[0]
                    .labels
                    .iter()
                    .filter(|v| v.starts_with("02:00"))
                    .collect();
                assert_eq!(repeated.len(), 2);
                assert_ne!(repeated[0], repeated[1]);
            }
        }
    }
    #[test]
    fn finance_requires_confirmed_inputs_and_never_fabricates_money_for_netting_slices() {
        assert!(finance(None).charts.is_empty());
        let v = json!({"report":{"model":"periodNetting","valuation":{"importCostEur":"12.30","exportValueEur":"0.00","balanceEur":"-12.30"},"months":[{"label":"2026-11","energy":{"importKwh":"100","exportKwh":"20"},"valuation":null}],"seasons":[],"pricePeriods":[]}});
        let section = finance(Some(&v));
        assert_eq!(section.charts.len(), 1);
        assert_eq!(
            section.charts[0].series[0].values[0].as_deref(),
            Some("-12.3")
        );
        assert_eq!(section.tables.last().unwrap().rows.len(), 0);
    }

    #[test]
    fn hourly_history_plot_omits_skipped_hours_and_incomplete_measured_power() {
        let hours = json!([
            {"hour": 1, "import": {"status": "incompleteCurrent", "averagePowerKw": "1.5"}},
            {"hour": 2, "import": {"status": "nonexistentHour", "averagePowerKw": null}},
            {"hour": 3, "import": {"status": "withinRange", "averagePowerKw": "4"}}
        ]);
        let reference = json!([
            {"import": {"medianPowerKw": "1"}},
            {"import": {"medianPowerKw": "2"}},
            {"import": {"medianPowerKw": "3"}}
        ]);
        let v = json!({
            "days": [{"date": "2026-03-29", "weekday": 1, "hours": hours}],
            "referenceProfiles": [{"hours": reference}]
        });
        let section = patterns(&v, "pomlad", "2026-03-29");
        let plot = &section.charts[1];
        assert_eq!(plot.labels, ["01:00", "02:00", "03:00"]);
        assert_eq!(plot.series[0].values, [None, None, Some("4".into())]);
        assert_eq!(
            plot.series[1].values,
            [Some("1".into()), None, Some("3".into())]
        );
    }
}
