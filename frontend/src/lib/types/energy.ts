export interface Meter {
	id: number;
	name: string;
}

export interface Measurement {
	id: string;
	meterId: number;
	readingType: string;
	timestamp: string;
	value: string;
	hasQualityFlags: boolean;
}

export interface EnergyDataset {
	date: string;
	timezone: string;
	source: string;
	meters: Meter[];
	measurements: Measurement[];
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
export interface DurationCurve {
 meter:Meter;from:string;to:string;timezone:'Europe/Ljubljana';intervalMinutes:15;startUtc:string;endUtc:string;valueBasis:'usableIntervals';
 series:{direction:'import'|'export';analysis:SeriesAnalysis;sourceLevelCount:number;sampled:boolean;points:DurationPoint[];
 threshold:{powerKw:string;aboveIntervals:number;aboveHours:string|null;abovePercent:string|null};}[];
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
