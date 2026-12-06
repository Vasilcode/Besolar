export type ViewMode = 'basic' | 'pro';
export const VIEW_MODE_COOKIE = 'elektrarna.view-mode';
export function readViewMode(value: unknown): ViewMode {
 return value === 'pro' ? 'pro' : 'basic';
}
export function submittedViewMode(fields: URLSearchParams): ViewMode | null {
 const entries = [...fields.entries()];
 if (entries.length !== 1 || entries[0][0] !== 'viewMode') return null;
 const value = entries[0][1];
 return value === 'basic' || value === 'pro' ? value : null;
}
