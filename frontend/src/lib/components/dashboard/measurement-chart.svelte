<script lang="ts">
	import type { DailyMeasurement } from '#lib/types/energy.js';
	import { dailyPlot, localTime } from '#lib/charts/daily.js';

	let { measurements, startUtc, endUtc, intervalMinutes, label, unit }: {
		measurements: DailyMeasurement[];
		startUtc: string;
		endUtc: string;
		intervalMinutes: number;
		label: string;
		unit: string | null;
	} = $props();
	const width = 960;
	const height = 300;
	const left = 70;
	const right = 32;
	const top = 20;
	const bottom = 55;
	const plotHeight = height - top - bottom;
	const plotWidth = width - left - right;
	let plot = $derived(dailyPlot(measurements, startUtc, endUtc, intervalMinutes));
	const format = (value: number) => new Intl.NumberFormat('sl-SI', { maximumFractionDigits: 4 }).format(value);
</script>

<div class="chart" role="img" aria-label={`${label}${unit ? ` (${unit})` : ''}. Lokalni čas Europe/Ljubljana. Prekinitve pomenijo manjkajoče odčitke. Natančne vrednosti so v spodnji tabeli.`}>
	<svg viewBox={`0 0 ${width} ${height}`} aria-hidden="true">
		{#each [0, 1, 2, 3, 4] as tick}
			{@const y = top + (tick / 4) * plotHeight}
			<line x1={left} x2={width - right} y1={y} y2={y} stroke="var(--brand-border)" stroke-width="0.6" />
			<text x={left - 12} {y} dy="4" text-anchor="end">{format(plot.maximum - (plot.maximum - plot.minimum) * tick / 4)}</text>
		{/each}
		{#each plot.ticks as timestamp}
			{@const x = left + (timestamp - plot.start) / (plot.end - plot.start) * plotWidth}
			<text {x} y={height - 28} text-anchor="middle">{timestamp === plot.end ? '24:00' : localTime(timestamp)}</text>
			<text class="offset" {x} y={height - 9} text-anchor="middle">{new Intl.DateTimeFormat('en', { timeZone: 'Europe/Ljubljana', timeZoneName: 'shortOffset' }).formatToParts(new Date(timestamp)).find((part) => part.type === 'timeZoneName')?.value}</text>
		{/each}
		{#each plot.segments as segment}
			<polyline points={segment.map((point) => `${left + point.x * plotWidth},${top + (1 - point.y) * plotHeight}`).join(' ')} fill="none" stroke="var(--brand-olive)" stroke-width="2.5" stroke-linejoin="round" stroke-linecap="round" />
			{#each segment as point}
				<circle cx={left + point.x * plotWidth} cy={top + (1 - point.y) * plotHeight} r={segment.length === 1 || point.row.hasQualityFlags ? 3.5 : 2} fill={point.row.hasQualityFlags ? 'var(--brand-lime)' : 'var(--brand-olive)'} stroke="var(--brand-olive)" stroke-width="0.7">
					<title>{localTime(point.row.timestamp, true)} · {point.row.value.replace('.', ',')} {unit ?? ''}{point.row.hasQualityFlags ? ' · Prisotna oznaka kakovosti' : ''}</title>
				</circle>
			{/each}
		{/each}
	</svg>
</div>

<style>
	.chart { width: 100%; overflow-x: auto; }
	svg { display: block; width: 100%; min-width: 640px; }
	text { font: 13px 'Geist Variable', sans-serif; fill: var(--brand-sage); }
	.offset { font-size: 10px; }
</style>
