<script lang="ts">
	import type { Measurement } from '#lib/types/energy.js';
	let { measurements }: { measurements: Measurement[] } = $props();
	const width = 960;
	const height = 280;
	const left = 55;
	const right = 20;
	const top = 20;
	const bottom = 42;
	const plotHeight = height - top - bottom;
	const plotWidth = width - left - right;
	let maximum = $derived(Math.max(0.001, ...measurements.map((row) => Number(row.value))));
	let ceiling = $derived(maximum * 1.15);
	let start = $derived(Date.parse(`${measurements[0]?.timestamp.slice(0, 10) ?? '2026-11-27'}T00:00:00+01:00`));
	let points = $derived(measurements.map((row) => ({
		x: left + ((Date.parse(row.timestamp) - start) / 86_400_000) * plotWidth,
		y: top + plotHeight - (Number(row.value) / ceiling) * plotHeight
	})));
	let line = $derived(points.map((point) => `${point.x},${point.y}`).join(' '));
	let area = $derived(points.length ? `${points[0].x},${top + plotHeight} ${line} ${points.at(-1)!.x},${top + plotHeight}` : '');
	const format = (value: number) => new Intl.NumberFormat('sl-SI', { maximumFractionDigits: 3 }).format(value);
</script>

<div class="chart" role="img" aria-label="Dnevni graf vrednosti izbrane vrste meritve. Natančne vrednosti so v spodnji tabeli.">
	<svg viewBox={`0 0 ${width} ${height}`} aria-hidden="true">
		{#each [0, 1, 2, 3, 4] as tick}
			{@const y = top + (tick / 4) * plotHeight}
			<line x1={left} x2={width - right} y1={y} y2={y} stroke="var(--brand-border)" stroke-width="0.6" />
			<text x={left - 12} {y} dy="4" text-anchor="end">{format(ceiling * (1 - tick / 4))}</text>
		{/each}
		{#each [0, 4, 8, 12, 16, 20, 24] as hour}
			<text x={left + (hour / 24) * plotWidth} y={height - 12} text-anchor="middle">{String(hour).padStart(2, '0')}:00</text>
		{/each}
		{#if points.length}
			<polygon points={area} fill="var(--brand-pale)" />
			<polyline points={line} fill="none" stroke="var(--brand-olive)" stroke-width="2.5" stroke-linejoin="round" stroke-linecap="round" />
		{/if}
	</svg>
</div>

<style>
	.chart { width: 100%; overflow-x: auto; }
	svg { display: block; width: 100%; min-width: 570px; }
	text { font: 14px 'Geist Variable', sans-serif; fill: var(--brand-sage); }
</style>
