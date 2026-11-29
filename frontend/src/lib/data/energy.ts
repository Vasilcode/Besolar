import source from './demo.json';
import type { EnergyDataset } from '#lib/types/energy.js';

export const demoDataset: EnergyDataset = source;
export const readingTypes = [...new Set(source.measurements.map((row) => row.readingType))].sort();

export function readingLabel(code: string): string {
	return `Vrsta ${readingTypes.indexOf(code) + 1}`;
}
