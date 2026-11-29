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
