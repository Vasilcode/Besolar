export const MAX_CSV_BYTES = 12 * 1024 * 1024;

export interface FilePreview {
	eimm: string;
	from: string;
	to: string;
	series: { kind: 'import' | 'export' | 'power'; readings: number; missingIntervals: number }[];
	duplicates: number;
	ambiguousRows: number;
	readings: number;
	confirmation: string;
}

export interface SavedFile {
	meterId: number;
	readings: number;
}

async function submitFile<T>(path: string, file: File, signal: AbortSignal, confirmation?: string): Promise<T> {
	const headers = new Headers({ 'Content-Type': 'text/csv' });
	if (confirmation !== undefined) headers.set('x-elektrarna-file-preview', confirmation);
	const response = await fetch(`/api/moj-elektro/${path}`, { method: 'POST', headers, body: file, signal });
	const result = await response.json().catch(() => null);
	if (!response.ok || !result) {
		const message = result?.error ?? (response.status === 413
			? 'Datoteka je prevelika. Na portalu izvozite krajše obdobje.'
			: 'Datoteke ni mogoče obdelati. Poskusite znova.');
		throw new Error(result?.line ? `Vrstica ${result.line}. ${message}` : message);
	}
	return result as T;
}

export function previewFile(file: File, signal: AbortSignal): Promise<FilePreview> {
	return submitFile('file-preview', file, signal);
}

export function importFile(file: File, confirmation: string, signal: AbortSignal): Promise<SavedFile> {
	return submitFile('file-import', file, signal, confirmation);
}
