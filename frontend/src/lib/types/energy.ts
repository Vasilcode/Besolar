export interface Meter {
	source?: 'demo' | 'mojElektro' | 'mojElektroFile';
	id: number;
	name: string;
}

export interface DailyMeasurement {
	id: string;
	timestamp: string;
	value: string;
	hasQualityFlags: boolean;
	readingQualities: unknown;
}

export interface MeasurementSummary {
	count: number;
	qualityFlagCount: number;
	maximum: string | null;
}

export interface MeasurementSeries {
	readingType: string;
	label: string;
	unit: string | null;
	quantity: 'energy' | 'power' | 'unknown';
	direction: 'import' | 'export' | 'unknown';
	measurements: DailyMeasurement[];
	summary: MeasurementSummary;
	analysis: SeriesAnalysis | null;
}

export interface DailyMeasurements {
	meter: Meter;
	date: string;
	timezone: 'Europe/Ljubljana';
	intervalMinutes: number;
	timestampMeaning: 'intervalEnd';
	startUtc: string;
	endUtc: string;
	series: MeasurementSeries[];
	energyBalance: EnergyBalance | null;
}

export interface Coverage {
	expectedIntervals: number; receivedIntervals: number; usableIntervals: number; missingIntervals: number;
	duplicateIntervals: number; invalidReadings: number; annotatedIntervals: number; unannotatedIntervals: number;
	coveredSeconds: number; receivedPercent: string; usablePercent: string; status: 'empty' | 'partial' | 'complete';
}
export interface CalculatedValues {
	intervalCount: number; energyKwh: string | null; averagePowerKw: string | null;
	maximumPowerKw: string | null; peakIntervalEndUtc: string | null;
}
export interface SeriesAnalysis {
	valueBasis: 'availableIntervals'; qualityStatus: 'unannotated' | 'annotationsUnclassified'; divisionDecimalPlaces: number;
	coverage: Coverage; available: CalculatedValues; unannotated: CalculatedValues;
}
export interface BalanceValues {
	intervalCount: number; importEnergyKwh: string | null; exportEnergyKwh: string | null;
	netImportKwh: string | null; direction: 'unavailable' | 'netImport' | 'netExport' | 'balanced';
}
export interface EnergyBalance {
	valueBasis: 'matchedIntervals'; expectedIntervals: number; matchedIntervals: number; complete: boolean;
	annotatedIntervals: number; available: BalanceValues; unannotated: BalanceValues;
}

export interface AvailabilitySeries {
	readingType:string; label:string; firstDate:string; lastDate:string; firstIntervalStartUtc:string; lastIntervalEndUtc:string;
}
export interface MeterAvailability {
	meter:Meter; timezone:'Europe/Ljubljana'; intervalMinutes:15; timestampMeaning:'intervalEnd'; firstDate:string|null; lastDate:string|null; series:AvailabilitySeries[];
}
export type AnalyticsResolution = 'hour' | 'day' | 'month';
export interface AnalyticSeries {
	readingType:string; label:string; unit:string; quantity:'energy'|'power'; direction:'import'|'export'; analysis:SeriesAnalysis;
}
export interface AnalyticsSummary {series:AnalyticSeries[];energyBalance:EnergyBalance;}
export interface AnalyticsBucket extends AnalyticsSummary {label:string;startUtc:string;endUtc:string;calendarPartial:boolean;}
export interface PeriodAnalytics {
	meter:Meter;from:string;to:string;timezone:'Europe/Ljubljana';intervalMinutes:15;timestampMeaning:'intervalEnd';resolution:AnalyticsResolution;
	startUtc:string;endUtc:string;summary:AnalyticsSummary;buckets:AnalyticsBucket[];
}

export interface PeriodComparison {
    meterId:number;from:string;to:string;previousFrom:string;previousTo:string;sameDuration:boolean;
    metrics:{key:'importEnergy'|'exportEnergy'|'netImport'|'averagePower'|'maximumPower';unit:'kWh'|'kW';current:string|null;previous:string|null;
        change:{difference:string;percentChange:string|null;percentUnavailableReason:null|'nonPositiveBaseline'}|null;
        currentComplete:boolean;previousComplete:boolean;hasAnnotations:boolean;}[];
}

export interface ProfileValue {
 usableIntervals:number;annotatedIntervals:number;contributingDays:number;
 energyKwh:string|null;averagePowerKw:string|null;coveragePercent:string|null;
}
export interface ProfileHour {hour:number;expectedIntervals:number;import:ProfileValue;export:ProfileValue;}
export interface ProfileGroup {kind:'weekday'|'weekend';dayCount:number;hours:ProfileHour[];}
export interface TypicalProfile {
 meter:Meter;from:string;to:string;timezone:'Europe/Ljubljana';intervalMinutes:15;
 valueBasis:'coveredIntervals';divisionDecimalPlaces:12;groups:ProfileGroup[];
}

export interface DurationPoint {powerKw:string;atOrAboveIntervals:number;hours:string;percent:string;}
export interface PeakInterval {startUtc:string;endUtc:string;energyKwh:string;powerKw:string;annotated:boolean;}
export interface ThresholdRun {startUtc:string;endUtc:string;intervals:number;hours:string;energyKwh:string;maximumPowerKw:string;peakIntervalEndUtc:string;annotatedIntervals:number;}
export interface DurationCurve {
 meter:Meter;from:string;to:string;timezone:'Europe/Ljubljana';intervalMinutes:15;timestampMeaning:'intervalEnd';startUtc:string;endUtc:string;valueBasis:'usableIntervals';
 series:{direction:'import'|'export';analysis:SeriesAnalysis;sourceLevelCount:number;sampled:boolean;points:DurationPoint[];
 threshold:{powerKw:string;aboveIntervals:number;aboveHours:string|null;abovePercent:string|null;energyKwh:string|null;runs:{limit:50;total:number;truncated:boolean;longest:ThresholdRun|null;items:ThresholdRun[]}};
 peaks:{limit:20;truncated:boolean;maximumOccurrences:number;items:PeakInterval[]};}[];
}

export interface SeasonalResult {
 kind:'spring'|'summer'|'autumn'|'winter';label:string;seasonFrom:string;seasonTo:string;from:string;to:string;
 calendarPartial:boolean;selectedDays:number;seasonDays:number;expectedSeasonIntervals:number;
 startUtc:string;endUtc:string;complete:boolean;summary:AnalyticsSummary;
 dailyAverage:{importKwh:string|null;exportKwh:string|null;netImportKwh:string|null};
}
export interface SeasonalAnalytics {meter:Meter;from:string;to:string;timezone:'Europe/Ljubljana';intervalMinutes:15;seasons:SeasonalResult[];}

export interface EnergyFinance {
 meter:Meter;from:string;to:string;startUtc:string;endUtc:string;timezone:'Europe/Ljubljana';intervalMinutes:15;
 model:'separateEnergy';priceBasis:'excludingVat';importPriceEurKwh:string;exportPriceEurKwh:string;summary:AnalyticsSummary;
 valuation:{status:'ready'|'incomplete';currency:'EUR';rounding:'lineItemsHalfEven2';importCostEur:string|null;exportValueEur:string|null;balanceEur:string|null;direction:'positive'|'negative'|'balanced'|'unavailable'};
}

export interface PricePeriod {from:string;to:string;importPriceEurKwh:string;exportPriceEurKwh:string;}
export interface FinanceReportInput {from:string;to:string;model:'separateEnergy'|'periodNetting';priceBasis:'excludingVat';pricePeriods:PricePeriod[];pricesConfirmed:boolean;billingPeriodConfirmed:boolean;}
export interface ReportCoverage {expectedIntervals:number;importIntervals:number;exportIntervals:number;matchedIntervals:number;importAnnotations:number;exportAnnotations:number;invalidReadings:number;}
export interface ReportEnergy {importKwh:string|null;exportKwh:string|null;netImportKwh:string|null;}
export interface FinancialRow {label:string;from:string;to:string;calendarPartial:boolean;coverage:ReportCoverage;energy:ReportEnergy;valuation:EnergyFinance['valuation']|null;}
export interface FinanceReport {meter:Meter;from:string;to:string;timezone:'Europe/Ljubljana';intervalMinutes:15;report:{model:FinanceReportInput['model'];priceBasis:'excludingVat';pricePeriods:PricePeriod[];rounding:'monthlyLineItemsHalfEven2'|'billingPeriodLineItemsHalfEven2';coverage:ReportCoverage;energy:ReportEnergy;valuation:EnergyFinance['valuation'];wholePeriodReference:EnergyFinance['valuation'];roundingDifferenceEur:string|null;months:FinancialRow[];seasons:FinancialRow[];};}

export interface QualityRange { startUtc:string; endUtc:string; intervals:number; }
export interface QualityRangeGroup { intervalCount:number; totalRanges:number; truncated:boolean; items:QualityRange[]; }
export interface QualitySeries extends AnalyticSeries {
 zeroIntervals:number;lastReceivedIntervalEndUtc:string|null;lastUsableIntervalEndUtc:string|null;
 missing:QualityRangeGroup;duplicate:QualityRangeGroup;invalid:QualityRangeGroup;annotated:QualityRangeGroup;
}
export interface QualityReport {
 meter:Meter;from:string;to:string;timezone:'Europe/Ljubljana';intervalMinutes:15;timestampMeaning:'intervalEnd';startUtc:string;endUtc:string;rangeLimit:100;series:QualitySeries[];
}

export interface NightValue {
 expectedIntervals:number;receivedIntervals:number;usableIntervals:number;missingIntervals:number;
 duplicateIntervals:number;invalidReadings:number;annotatedIntervals:number;coveredSeconds:number;
 coveragePercent:string|null;energyKwh:string|null;averagePowerKw:string|null;
}
export interface NightResult {
 date:string;fullStartUtc:string;fullEndUtc:string;startUtc:string;endUtc:string;calendarPartial:boolean;
 expectedFullIntervals:number;import:NightValue;export:NightValue;lowerDecileImportPowerKw:string|null;
}
export interface NightBaseline {
 method:'medianNightP10NearestRank';minimumNights:3;minimumIntervalsPerNight:12;
 eligibleNights:number;annotatedIntervals:number;estimateKw:string|null;unavailableReason:null|'insufficientCompleteNights';
}
export interface NightReport {
 meter:Meter;from:string;to:string;timezone:'Europe/Ljubljana';intervalMinutes:15;timestampMeaning:'intervalEnd';
 valueBasis:'availableNightIntervals';divisionDecimalPlaces:12;startUtc:string;endUtc:string;startHour:number;endHour:number;
 summary:{import:NightValue;export:NightValue;wholeNights:number;partialNights:number;nonexistentWindows:number;baseline:NightBaseline;};
 nights:NightResult[];
}

export interface PatternReference {
 sampleDays:number;dates:string[];annotatedIntervals:number;medianPowerKw:string|null;
 lowerQuartileKw:string|null;upperQuartileKw:string|null;lowerFenceKw:string|null;upperFenceKw:string|null;minimumDeviationKw:string|null;
}
export type PatternStatus='above'|'below'|'withinRange'|'compared'|'incompleteCurrent'|'insufficientHistory'|'nonexistentHour';
export interface PatternValue {
 expectedIntervals:number;usableIntervals:number;annotatedIntervals:number;invalidReadings:number;energyKwh:string|null;averagePowerKw:string|null;
 referenceSampleDays:number;referenceEnergyKwh:string|null;referencePowerKw:string|null;differenceKwh:string|null;differencePowerKw:string|null;
 percentChange:string|null;percentUnavailableReason:null|'zeroBaseline';status:PatternStatus;
}
export interface PatternHour {hour:number;import:PatternValue;export:PatternValue;}
export interface PatternDay {date:string;weekday:number;import:PatternValue;export:PatternValue;hours:PatternHour[];}
export interface PatternCounts {comparableHours:number;aboveHours:number;belowHours:number;incompleteHours:number;insufficientHistoryHours:number;nonexistentHours:number;}
export interface PatternRun {from:string;to:string;days:number;direction:'above'|'below';affectedHours:number;}
export interface PatternGroupValue {completeDays:number;comparableDays:number;averageMeasuredKwhPerDay:string|null;averageReferenceKwhPerDay:string|null;}
export interface PatternReport {
 meter:Meter;from:string;to:string;timezone:'Europe/Ljubljana';intervalMinutes:15;timestampMeaning:'intervalEnd';startUtc:string;endUtc:string;
 referenceFrom:string;referenceTo:string;referenceStartUtc:string;referenceEndUtc:string;method:'sameWeekdayHourMedianIqrV1';valueBasis:'completeLocalHours';divisionDecimalPlaces:12;
 lookbackDays:56;minimumReferenceDays:4;fenceMultiplier:'1.5';minimumAbsoluteDeviationKw:'0.25';minimumRelativeDeviationPercent:'25';persistentMinimumDays:3;persistentMinimumHoursPerDay:3;
 referenceProfiles:{weekday:number;hours:{hour:number;import:PatternReference;export:PatternReference;}[];}[];
 days:PatternDay[];summary:{import:PatternCounts;export:PatternCounts;importRuns:PatternRun[];exportRuns:PatternRun[];};
 groups:{kind:'weekday'|'weekend';selectedDays:number;import:PatternGroupValue;export:PatternGroupValue;}[];
}

export interface InsightFinding {
 id:string;kind:import('#lib/insights.js').InsightKind;priority:'data'|'review'|'information';direction:'import'|'export';source:'quality'|'night'|'patterns'|'load';
 evidence:{key:import('#lib/insights.js').InsightFact;value:string}[];focus:{startUtc:string;endUtc:string}|null;
}
export interface InsightsReport {
 meter:Meter;from:string;to:string;timezone:'Europe/Ljubljana';intervalMinutes:15;timestampMeaning:'intervalEnd';startUtc:string;endUtc:string;referenceFrom:string;referenceTo:string;method:'evidenceRulesV1';startHour:number;endHour:number;thresholdKw:string;
 series:{direction:'import'|'export';analysis:SeriesAnalysis}[];findings:InsightFinding[];
}

export interface ReportSeries {
 energyKwh:string|null;averagePowerKw:string|null;maximumPowerKw:string|null;peakIntervalEndUtc:string|null;
 expectedIntervals:number;receivedIntervals:number;usableIntervals:number;missingIntervals:number;duplicateIntervals:number;invalidReadings:number;annotatedIntervals:number;coveragePercent:string;complete:boolean;
}
export interface ReportSummary {import:ReportSeries;export:ReportSeries;matchedIntervals:number;netImportKwh:string|null;}
export interface ReportRow {label:string;from:string;to:string;startUtc:string;endUtc:string;calendarPartial:boolean;summary:ReportSummary;}
export interface ReportEdition {profile:'lite'|'pro';bundleId:string;analysisFrom:string;analysisTo:string;detailDate:string;settings:string[];sections:{title:string;charts:number;tables:number}[];}
export interface ReportPreparation {from:string;to:string;grouping:'month'|'year';profile:'lite'|'pro';analysisFrom:string;analysisTo:string;detailDate:string;thresholdKw:string;startHour:number;endHour:number;comparisonFrom?:string|null;comparisonTo?:string|null;finance?:FinanceReportInput|null;seasonComparison?:{kind:'spring'|'summer'|'autumn'|'winter';currentYear:number;previousYear:number}|null;}

export interface EnergyReport {
 edition?:ReportEdition;
 meter:Meter;from:string;to:string;grouping:'month'|'year';timezone:'Europe/Ljubljana';intervalMinutes:15;timestampMeaning:'intervalEnd';startUtc:string;endUtc:string;generatedAtUtc:string;expiresAtUtc:string;method:'energyReportV1';summary:ReportSummary;rows:ReportRow[];
}
export interface SignedReport {report:EnergyReport;signature:string;}
