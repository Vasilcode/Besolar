<script lang="ts">
	import { ChartCore, Svg, Axis, Grid, Spline, Points, Highlight, Tooltip } from 'layerchart/svg';
	import { scaleUtc } from 'd3-scale';
	import type { DailyMeasurement } from '#lib/types/energy.js';
	import { dailyPlot, localTime, utcOffset, intervalLabel } from '#lib/charts/daily.js';

	let { measurements, startUtc, endUtc, intervalMinutes, label, unit, comparison, color = 'var(--data-import)' }: {
		measurements: DailyMeasurement[];
		startUtc: string;
		endUtc: string;
		intervalMinutes: number;
		label: string;
		unit: string | null;
		comparison?: {measurements:DailyMeasurement[];label:string};
		color?: string;
	} = $props();

	let plot = $derived(dailyPlot(measurements, startUtc, endUtc, intervalMinutes));
	let secondary = $derived(comparison ? dailyPlot(comparison.measurements,startUtc,endUtc,intervalMinutes) : null);
	let data = $derived([
		...plot.data.map(d=>({...d,group:`primary-${d.group}`,label,color})),
		...(secondary?.data.map(d=>({...d,group:`secondary-${d.group}`,label:comparison!.label,color:'var(--data-export)'}))??[])
	]);
	let marked = $derived(data.filter((point) => point.row.hasQualityFlags));
	const formatter = new Intl.NumberFormat('sl-SI', { maximumFractionDigits: 4 });
	const format = (value: number) => formatter.format(value);
	const axisTime = (value: Date | number) => {
		const timestamp = Number(value);

		return `${timestamp === plot.end ? '24:00' : localTime(timestamp)}\n${utcOffset(timestamp)}`;
	};
</script>

<div class="chart" role="group" aria-label={`${comparison ? `${label} in ${comparison.label}` : label}${unit ? ` (${unit})` : ''}. Lokalni čas Europe/Ljubljana. Prekinitve pomenijo manjkajoče odčitke. Natančne vrednosti so v spodnji tabeli.`}>
	<ChartCore
		{data} x="time" y="value" valueAxis="y" xScale={scaleUtc()}
		xDomain={[new Date(plot.start), new Date(plot.end)]} yDomain={[Math.min(plot.minimum, secondary?.minimum??plot.minimum), Math.max(plot.maximum, secondary?.maximum??plot.maximum)]}
		xNice={false} yNice={false} height={320} motion="none"
		padding={{ top: 16, right: 25, bottom: 64, left: 68 }}
		series={[{ key: 'value', label, value: 'value', color }]}
		tooltipContext={{ mode: 'quadtree-x' }}
	>
		{#snippet children()}
			<Svg>
				<Grid y={{ stroke: 'var(--border)', strokeWidth: 0.6 }} />
				<Spline g="group" stroke={(d:{color:string})=>d.color} strokeWidth={2.5} motion="none" />
				<Points data={data.filter(d=>d.color===color)} r={2} fill={color} stroke="var(--background)" strokeWidth={0.5} />
				{#if comparison}<Points data={data.filter(d=>d.color==='var(--data-export)')} r={2} fill="var(--data-export)" stroke="var(--background)" strokeWidth={0.5} />{/if}
				{#if marked.length}<Points data={marked} r={3.5} fill="var(--chart-mark)" stroke="var(--chart-mark-stroke)" strokeWidth={1} />{/if}
				<Axis placement="left" ticks={5} {format} tickMarks={false} tickLabelProps={{ stroke: 'none', strokeWidth: 0, fontSize: 12 }} />
				<Axis placement="bottom" ticks={plot.ticks.map((value) => new Date(value))} format={axisTime} tickMultiline tickOcclusion tickMarks={false} tickLabelProps={{ stroke: 'none', strokeWidth: 0, fontSize: 12, lineHeight: '16px' }} />
				<Highlight lines points />
			</Svg>
			<Tooltip.Root variant="none" motion="none" fadeDuration={0}>
				{#snippet children({ data: point })}
					<div class="reading-tooltip" data-testid="reading-tooltip">
						<time datetime={point.row.timestamp}>{intervalLabel(point.row.timestamp, intervalMinutes)}</time>
						<span>{point.label}</span>
						<strong>{point.row.value.replace('.', ',')} <small>{unit ?? 'Enota ni določena'}</small></strong>
						{#if point.row.hasQualityFlags}<p>Prisotna oznaka kakovosti</p>{/if}
					</div>
				{/snippet}
			</Tooltip.Root>
		{/snippet}
	</ChartCore>
</div>

<style>
	.chart { width: 100%; min-width: 0; color: var(--muted-foreground); }
	.chart :global(.lc-axis text) { fill: var(--muted-foreground); font-family: 'Geist Variable', sans-serif; font-size: 12px; font-weight: 400; font-variant-numeric: tabular-nums; letter-spacing: 0; stroke: none; stroke-width: 0; paint-order: normal; text-shadow: none; }
	.chart :global(.lc-axis.placement-bottom text) { fill: var(--foreground); }
	.chart :global(.lc-axis.placement-bottom text tspan:nth-child(2)) { fill: var(--muted-foreground); font-size: 11px; }
	.reading-tooltip { display: grid; gap: 7px; min-width: 170px; max-width: 260px; padding: 13px 16px; border: 1px solid var(--border); border-radius: var(--radius); background: var(--popover); color: var(--foreground); box-shadow: 0 3px 12px #243c2f14; font-size: 13px; }
	.reading-tooltip time { color: var(--muted-foreground); font-size: 12px; }
	.reading-tooltip strong { font-size: 20px; font-weight: 550; font-variant-numeric: tabular-nums; }
	.reading-tooltip small { font-size: 12px; font-weight: 400; color: var(--muted-foreground); }
	.reading-tooltip p { margin: 0; font-size: 12px; color: var(--chart-line); }
</style>
