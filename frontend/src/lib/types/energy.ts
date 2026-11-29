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

export interface MeasurementSeries {
	readingType: string;
	label: string;
	unit: string | null;
	quantity: 'energy' | 'power' | 'unknown';
	direction: 'import' | 'export' | 'unknown';
	measurements: DailyMeasurement[];
}

export interface DailyMeasurements {
	meter: Meter;
	date: string;
	timezone: 'Europe/Ljubljana';
	intervalMinutes: number;
	startUtc: string;
	endUtc: string;
	series: MeasurementSeries[];
}
