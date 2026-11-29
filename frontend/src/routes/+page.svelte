<script lang="ts">
	import { onMount } from 'svelte';
	import { Activity, ChartNoAxesCombined, ChevronDown, CircleHelp, Database, Download, Gauge, Layers, MapPin, Menu, ShieldCheck, Sun, X } from '@lucide/svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import MeasurementChart from '#lib/components/dashboard/measurement-chart.svelte';
	import BackendConnection from '#lib/components/dashboard/backend-connection.svelte';
	import { getDailyMeasurements, getMeters } from '#lib/api/client.js';
	import { localTime } from '#lib/charts/daily.js';
	import type { DailyMeasurements, Meter } from '#lib/types/energy.js';

	let meters = $state<Meter[]>([]);
	let metersLoading = $state(true);
	let metersError = $state('');
	let meterId = $state('');
	let date = $state('2026-11-27');
	let readingType = $state('');
	let dataset = $state<DailyMeasurements | null>(null);
	let status = $state<'idle' | 'loading' | 'ready' | 'error'>('idle');
	let errorMessage = $state('');
	let retry = $state(0);
	let showAll = $state(false);
	let menuOpen = $state(false);
	let metersController: AbortController | undefined;
	let current = $derived(dataset?.meter.id === Number(meterId) && dataset.date === date ? dataset : null);
	let series = $derived(current?.series.find((item) => item.readingType === readingType));
	let measurements = $derived(series?.measurements ?? []);
	let maximum = $derived(measurements.length ? Math.max(...measurements.map((row) => Number(row.value))) : null);
	let flagged = $derived(measurements.filter((row) => row.hasQualityFlags).length);
	let visibleRows = $derived(showAll ? measurements : measurements.slice(0, 8));
	let expected = $derived(current ? Math.round((Date.parse(current.endUtc) - Date.parse(current.startUtc)) / (current.intervalMinutes * 60_000)) : null);
	let ready = $derived(status === 'ready' && current !== null);
	const format = (value: number) => new Intl.NumberFormat('sl-SI', { maximumFractionDigits: 4 }).format(value);

	async function loadMeters() {
		metersController?.abort();
		const controller = new AbortController();
		metersController = controller;
		metersLoading = true;
		metersError = '';
		try {
			const data = await getMeters(fetch, controller.signal);
			if (controller.signal.aborted) return;
			meters = data;
			if (!data.some((item) => String(item.id) === meterId)) meterId = data[0] ? String(data[0].id) : '';
		} catch (error) {
			if (controller.signal.aborted) return;
			metersError = error instanceof Error ? error.message : 'Merilnih mest ni mogoče naložiti.';
		} finally {
			if (!controller.signal.aborted) metersLoading = false;
		}
	}

	onMount(() => {
		void loadMeters();
		return () => metersController?.abort();
	});

	$effect(() => {
		const id = Number(meterId);
		const selectedDate = date;
		void retry;
		const controller = new AbortController();
		dataset = null;
		showAll = false;
		errorMessage = '';
		if (!id || !selectedDate) {
			status = 'idle';
			return;
		}
		status = 'loading';
		void getDailyMeasurements(id, selectedDate, fetch, controller.signal).then((data) => {
			if (controller.signal.aborted) return;
			dataset = data;
			if (!data.series.some((item) => item.readingType === readingType)) readingType = data.series[0]?.readingType ?? '';
			status = 'ready';
		}).catch((error: unknown) => {
			if (controller.signal.aborted) return;
			status = 'error';
			errorMessage = error instanceof Error ? error.message : 'Meritev ni mogoče naložiti.';
		});
		return () => controller.abort();
	});

	function downloadCsv() {
		if (!current || !series || !measurements.length) return;
		const safeName = /^[=+@\-\t\r]/.test(current.meter.name) ? `'${current.meter.name}` : current.meter.name;
		const rows = [['merilno_mesto', 'cas_utc', 'cas_ljubljana', 'vrsta_meritve', 'enota', 'vrednost', 'ima_oznake_kakovosti', 'oznake_kakovosti'],
			...measurements.map((row) => [safeName, row.timestamp, localTime(row.timestamp, true), series!.readingType, series!.unit ?? '', row.value, String(row.hasQualityFlags), JSON.stringify(row.readingQualities)])];
		const csv = '\uFEFF' + rows.map((row) => row.map((cell) => `"${cell.replaceAll('"', '""')}"`).join(';')).join('\r\n');
		const url = URL.createObjectURL(new Blob([csv], { type: 'text/csv;charset=utf-8;' }));
		const link = document.createElement('a');
		link.href = url;
		link.download = `besolar-${current.meter.id}-${current.date}.csv`;
		link.click();
		setTimeout(() => URL.revokeObjectURL(url), 1000);
	}
</script>


<svelte:head>
	<title>Pregled meritev | Besolar</title>
	<meta name="description" content="Dnevni pregled merilnih mest, energije in moči v platformi Besolar." />
</svelte:head>

<a class="skip-link" href="#main">Preskoči na vsebino</a>
<div class="dashboard-shell">
	<aside class:open={menuOpen} class="sidebar" aria-label="Stranska navigacija">
		<a href="#main" class="brand" onclick={() => menuOpen = false}><span class="brand-symbol"><Sun size={25} /></span>besolar<span class="brand-dot">.</span></a>
		<div class="workspace"><span class="workspace-icon"><Layers size={18} /></span><div><strong>Razvojno okolje</strong><span>Meritve iz baze</span></div></div>
		<p class="nav-caption">DELOVNI PROSTOR</p>
		<nav>
			<a class="nav-item active" href="#main" onclick={() => menuOpen = false}><ChartNoAxesCombined size={19} /> Pregled meritev</a>
			<a class="nav-item" href="#readings" onclick={() => menuOpen = false}><Database size={19} /> Tabela meritev</a>
			<a class="nav-item" href="#connection" onclick={() => menuOpen = false}><Activity size={19} /> Povezava z API</a>
			<a class="nav-item" href="#data-source" onclick={() => menuOpen = false}><ShieldCheck size={19} /> O podatkih</a>
		</nav>
		<div class="sidebar-bottom"><div class="environment"><span>BE</span><div><strong>Besolar</strong><small>Lokalni razvoj · v0.1</small></div></div></div>
	</aside>
	{#if menuOpen}<button class="menu-backdrop" aria-label="Zapri navigacijo" onclick={() => menuOpen = false}></button>{/if}
	<div class="main-column">
		<header class="topbar"><div class="topbar-left"><Button variant="ghost" size="icon" class="mobile-menu" aria-label={menuOpen ? 'Zapri navigacijo' : 'Odpri navigacijo'} onclick={() => menuOpen = !menuOpen}>{#if menuOpen}<X size={20} />{:else}<Menu size={20} />{/if}</Button><span>Delovni prostor</span><span class="breadcrumb-divider">/</span><strong>Pregled</strong></div><span class="demo-badge"><Database size={14} /> MySQL · Rust API</span></header>
		<main id="main">
			<div class="page-heading"><div><p class="eyebrow">MERILNA MESTA / DNEVNI PREGLED</p><h1>Pregled meritev</h1><p class="page-description">Odčitki, dnevni potek in kakovost podatkov.</p></div><Button variant="outline" onclick={downloadCsv} disabled={!ready || !measurements.length}><Download size={16} /> Izvozi CSV</Button></div>
			<div class="demo-notice"><span class="notice-icon"><CircleHelp size={19} /></span><p><strong>Podatki iz testne baze.</strong> Izberi merilno mesto in dan. Začetni datum je 27. november 2026, za katerega so na voljo preverjene demo meritve.</p></div>
			<section class="filter-bar" aria-label="Izbira podatkov">
				<div class="meter-control"><span class="filter-icon"><MapPin size={20} /></span><div><label for="meter">Merilno mesto</label><div class="select-wrap"><select id="meter" bind:value={meterId} disabled={metersLoading || !meters.length}>
					{#if !meters.length}<option value="">{metersLoading ? 'Nalagam …' : 'Ni merilnih mest'}</option>{/if}
					{#each meters as item (item.id)}<option value={String(item.id)}>{item.name}</option>{/each}
				</select><ChevronDown size={16} /></div></div></div>
				<div class="date-control"><label for="date">Datum meritev</label><input id="date" type="date" min="1000-01-01" max="9999-12-30" bind:value={date} /><small>Lokalni čas · Europe/Ljubljana</small></div>
			</section>
			<div class="request-status" aria-live="polite" aria-atomic="true">
				{#if metersError}<div class="state-message" role="alert"><div><strong>Merilnih mest ni mogoče naložiti</strong><p>{metersError}</p></div><Button variant="outline" size="sm" onclick={() => void loadMeters()}>Poskusi znova</Button></div>
				{:else if metersLoading}<p class="state-message">Nalagam merilna mesta …</p>
				{:else if !meters.length}<p class="state-message">V bazi še ni merilnih mest.</p>
				{:else if status === 'loading'}<p class="state-message">Nalagam meritve za izbrani dan …</p>
				{:else if status === 'error'}<div class="state-message" role="alert"><div><strong>Meritev ni mogoče naložiti</strong><p>{errorMessage}</p></div><Button variant="outline" size="sm" onclick={() => retry += 1}>Poskusi znova</Button></div>
				{:else if status === 'idle'}<p class="state-message">Izberi datum za prikaz meritev.</p>{/if}
			</div>
			<div class="metric-grid" aria-label="Povzetek izbrane serije" aria-busy={status === 'loading'}>
				<section class="metric-card"><div class="metric-label">Število odčitkov <span class="metric-icon"><Database size={17} /></span></div><strong class="metric-value">{ready ? measurements.length : '—'}<span>odčitkov</span></strong><p>{expected !== null ? `Pričakovanih intervalov v dnevu: ${expected}` : 'Za izbrani dan in vrsto meritve'}</p></section>
				<section class="metric-card peak-metric"><div class="metric-label">Najvišja vrednost <span class="metric-icon"><ChartNoAxesCombined size={17} /></span></div><strong class="metric-value">{maximum === null ? '—' : format(maximum)}<span>{series?.unit ?? ''}</span></strong><p>{series?.label ?? 'Izberi vrsto meritve'}</p></section>
				<section class="metric-card"><div class="metric-label">Interval meritev <span class="metric-icon"><Gauge size={17} /></span></div><strong class="metric-value">{current?.intervalMinutes ?? '—'}<span>min</span></strong><p>Podatek iz merilnega vira</p></section>
				<section class="metric-card"><div class="metric-label">Odčitki z oznako <span class="metric-icon"><Activity size={17} /></span></div><strong class="metric-value">{ready ? flagged : '—'}<span>{ready ? `/ ${measurements.length}` : ''}</span></strong><p>Oznake kakovosti iz podatkovnega vira</p></section>
			</div>
			<section class="panel chart-panel" aria-labelledby="chart-title" aria-busy={status === 'loading'}>
				<div class="panel-heading"><div><h2 id="chart-title">Potek meritev skozi dan</h2><p>{current?.meter.name ?? 'Izbrano merilno mesto'} <span class="text-divider">·</span> Europe/Ljubljana</p></div><span class="subtle-tag">{current ? `${current.intervalMinutes}-minutni odčitki` : 'Dnevni pregled'}</span></div>
				{#if ready && current}
					<div class="reading-tabs" role="group" aria-label="Vrsta meritve">{#each current.series as item (item.readingType)}<button class:selected={readingType === item.readingType} aria-pressed={readingType === item.readingType} onclick={() => { readingType = item.readingType; showAll = false; }}>{item.label}{item.unit ? ` · ${item.unit}` : ''}</button>{/each}</div>
					{#if series && measurements.length}
						<div class="chart-caption"><span class="legend-key"></span> {series.label} <span class="unit-note">{series.unit ?? 'Enota ni določena'}</span></div>
						<MeasurementChart {measurements} startUtc={current.startUtc} endUtc={current.endUtc} intervalMinutes={current.intervalMinutes} label={series.label} unit={series.unit} />
						<p class="chart-explanation">Manjkajoči odčitki prekinejo črto. Časovni zamik GMT loči ure ob premiku ure.</p>
					{:else}<div class="empty-chart"><Database size={26} /><strong>Za izbrano vrsto meritve na ta dan ni podatkov.</strong><span>Izberi drug datum, merilno mesto ali vrsto meritve.</span></div>{/if}
					{#if series}<div class="chart-footer"><span>Šifra izbrane vrste</span><code>{series.readingType}</code></div>{/if}
				{:else}<div class="empty-chart"><ChartNoAxesCombined size={28} /><span>{status === 'loading' || metersLoading ? 'Pripravljam dnevni prikaz …' : 'Graf se prikaže po uspešnem nalaganju meritev.'}</span></div>{/if}
			</section>
			<section class="panel table-panel" id="readings" aria-labelledby="table-title">
				<div class="panel-heading"><div><h2 id="table-title">Posamezni odčitki</h2><p>Izvorne decimalne vrednosti izbrane serije{series?.unit ? ` (${series.unit})` : ''}.</p></div><span class="subtle-tag">{measurements.length} zapisov</span></div>
				<div class="table-scroll"><table><thead><tr><th scope="col">Čas odčitka</th><th scope="col">Merilno mesto</th><th scope="col">Vrsta</th><th scope="col" class="number-cell">Vrednost{series?.unit ? ` (${series.unit})` : ''}</th><th scope="col">Oznaka kakovosti</th></tr></thead><tbody>
					{#each visibleRows as row (row.id)}<tr><td class="time-cell"><time datetime={row.timestamp}>{localTime(row.timestamp, true)}</time></td><td>{current?.meter.name}</td><td>{series?.label}</td><td class="number-cell value-cell">{row.value.replace('.', ',')}</td><td><span class:flagged={row.hasQualityFlags} class="quality-tag">{row.hasQualityFlags ? 'Prisotna oznaka' : 'Brez dodatne oznake'}</span>{#if row.hasQualityFlags}<details class="quality-details"><summary>Podrobnosti</summary><code>{JSON.stringify(row.readingQualities)}</code></details>{/if}</td></tr>
					{:else}<tr><td colspan="5">{status === 'loading' || metersLoading ? 'Nalagam odčitke …' : ready ? 'Za izbrano serijo ni odčitkov.' : 'Odčitki trenutno niso na voljo.'}</td></tr>{/each}
				</tbody></table></div>
				<div class="table-footer"><span>Prikazanih {visibleRows.length} od {measurements.length} odčitkov</span>{#if measurements.length > 8}<Button variant="ghost" size="sm" onclick={() => showAll = !showAll}>{showAll ? 'Prikaži manj' : 'Prikaži vse odčitke'}</Button>{/if}</div>
			</section>
			<BackendConnection />
			<section class="source-note" id="data-source"><ShieldCheck size={21} /><div><h2>Pregleden izvor podatkov</h2><p>Merilna mesta in odčitke preberemo iz MySQL prek Rust API-ja. Energijo (kWh) in povprečno moč (kW) prikazujemo v ločenih serijah. Oddaja v omrežje ne predstavlja celotne proizvodnje elektrarne. Vrednosti v tabeli in izvozu ohranijo izvorno decimalno natančnost. Oznaka kakovosti sama po sebi ne pomeni napake meritve.</p></div></section>
			<footer class="page-footer"><span>Besolar · Razvojni predogled</span><span>Zgodovinski podatki, brez spremljanja v živo</span></footer>
		</main>
	</div>
</div>

<style>
 :global(html) { scroll-behavior: smooth; scroll-padding-top: 24px; }
 :global(body) { margin: 0; background: var(--brand-white); color: var(--brand-forest); }
 :global(:focus-visible) { outline: 3px solid var(--brand-olive); outline-offset: 4px; }
 .skip-link { position: fixed; top: -80px; left: 20px; z-index: 100; padding: 12px 20px; background: var(--brand-white); border: 2px solid var(--brand-olive); }
 .skip-link:focus { top: 12px; }
 .dashboard-shell { display: flex; min-height: 100vh; }
 .sidebar { position: fixed; inset: 0 auto 0 0; z-index: 30; display: flex; width: 240px; flex-direction: column; padding: 35px 20px 24px; background: var(--brand-forest); color: var(--brand-white); }
 .brand { display: flex; align-items: center; gap: 10px; width: fit-content; padding: 0 10px; font-size: 30px; font-weight: 650; letter-spacing: -1.5px; }
 .brand-symbol { color: var(--brand-lime); display: flex; }
 .brand-dot { color: var(--brand-lime); margin-left: -10px; }
 .workspace { display: flex; gap: 11px; align-items: center; margin: 36px 10px 39px; padding: 21px 0; border-top: 1px solid var(--brand-sage); border-bottom: 1px solid var(--brand-sage); }
 .workspace-icon { color: var(--brand-border); }
 .workspace strong, .workspace div > span { display: block; }
 .workspace strong { font-size: 14px; font-weight: 550; }
 .workspace div > span { margin-top: 3px; font-size: 13px; color: var(--brand-border); }
 .nav-caption { margin: 0 10px 16px; font-size: 11px; letter-spacing: 1.2px; color: var(--brand-border); }
 nav { display: grid; gap: 7px; }
 .nav-item { display: flex; align-items: center; gap: 11px; padding: 13px 10px; font-size: 14px; font-weight: 500; color: var(--brand-pale); border-left: 3px solid transparent; }
 .nav-item:hover { background: var(--brand-olive); color: var(--brand-white); }
 .nav-item.active { border-left-color: var(--brand-lime); color: var(--brand-white); background: var(--brand-olive); }
 .sidebar-bottom { margin-top: auto; padding-top: 55px; }
 .environment { display: flex; gap: 11px; align-items: center; margin: 25px 10px 0; padding-top: 20px; border-top: 1px solid var(--brand-sage); }
 .environment > span { display: grid; place-items: center; width: 34px; height: 34px; border: 1px solid var(--brand-sage); color: var(--brand-lime); font-size: 12px; font-weight: 650; }
 .environment strong { display: block; font-size: 14px; font-weight: 550; }
 .environment small { display: block; font-size: 12px; color: var(--brand-border); margin-top: 3px; }
 .main-column { margin-left: 240px; min-width: 0; width: calc(100% - 240px); }
 .topbar { display: flex; align-items: center; justify-content: space-between; min-height: 72px; padding: 0 44px; border-bottom: 1px solid var(--brand-border); }
 .topbar-left { display: flex; align-items: center; gap: 17px; font-size: 14px; color: var(--brand-sage); }
 .topbar-left strong { color: var(--brand-forest); font-weight: 500; }
 .breadcrumb-divider { color: var(--brand-sage); }
 .demo-badge { display: inline-flex; gap: 7px; align-items: center; padding: 5px 0; font-size: 13px; color: var(--brand-olive); font-weight: 550; }
 main { max-width: 1510px; margin: 0 auto; padding: 42px 44px 0; }
 .page-heading { display: flex; align-items: center; justify-content: space-between; gap: 20px; margin-bottom: 25px; }
 .eyebrow { margin: 0 0 12px; color: var(--brand-olive); font-size: 11px; font-weight: 600; letter-spacing: 1.2px; }
 h1 { margin: 0; font-size: clamp(30px, 3vw, 39px); letter-spacing: -1.4px; font-weight: 550; line-height: 1.2; }
 .page-description { margin: 12px 0 0; font-size: 16px; color: var(--brand-sage); line-height: 1.6; }
 .demo-notice { display: flex; align-items: flex-start; gap: 10px; margin-bottom: 32px; padding: 12px 0; border-top: 1px solid var(--brand-border); border-bottom: 1px solid var(--brand-border); }
 .notice-icon { flex-shrink: 0; margin-top: 2px; color: var(--brand-olive); }
 .demo-notice p { margin: 0; font-size: 14px; line-height: 1.6; color: var(--brand-sage); }
 .demo-notice strong { color: var(--brand-forest); font-weight: 550; }
 .filter-bar { display: flex; align-items: center; justify-content: space-between; gap: 20px; margin-bottom: 25px; padding: 0 0 25px; border-bottom: 1px solid var(--brand-border); }
 .meter-control { display: flex; align-items: center; gap: 14px; }
 .filter-icon { display: flex; color: var(--brand-olive); }
 .meter-control label, .date-control > label { display: block; margin-bottom: 7px; font-size: 14px; color: var(--brand-sage); }
 .select-wrap { position: relative; }
 select { width: 205px; max-width: 100%; padding-right: 28px; border: 0; background: transparent; appearance: none; font: inherit; color: var(--brand-forest); font-size: 18px; font-weight: 550; cursor: pointer; }
 .select-wrap :global(svg) { position: absolute; right: 5px; top: 7px; pointer-events: none; color: var(--brand-olive); }
 .date-control { text-align: right; }
 .date-control input { padding: 7px 10px; border: 1px solid var(--brand-border); background: var(--brand-white); color: var(--brand-forest); font: inherit; font-size: 16px; }
 .state-message { display: flex; align-items: center; justify-content: space-between; gap: 16px; margin: 0 0 24px; padding: 18px; background: var(--brand-pale); font-size: 14px; }
 .state-message p { margin: 6px 0 0; }
 .empty-chart { min-height: 250px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 14px; padding: 24px; background: var(--brand-pale); color: var(--brand-sage); text-align: center; font-size: 14px; }
 .empty-chart strong { color: var(--brand-forest); font-weight: 500; }
 .chart-explanation { font-size: 12px; color: var(--brand-sage); margin: 10px 0 0; }
 .quality-details { margin-top: 6px; max-width: 260px; white-space: normal; }
 .quality-details summary { cursor: pointer; font-size: 12px; }
 select:disabled { cursor: wait; opacity: 0.6; }
 .date-control small { display: block; margin-top: 5px; font-size: 12px; color: var(--brand-sage); }
 .metric-grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); margin: 0 0 36px; border-bottom: 1px solid var(--brand-border); }
 .metric-card { padding: 17px 20px 24px; border-right: 1px solid var(--brand-border); }
 .metric-card:first-child { padding-left: 0; }
 .metric-card:last-child { border-right: 0; }
 .peak-metric { background: var(--brand-pale); border-top: 3px solid var(--brand-lime); padding-top: 14px; }
 .metric-label { display: flex; justify-content: space-between; align-items: center; gap: 8px; font-size: 14px; font-weight: 500; color: var(--brand-sage); }
 .metric-icon { display: none; }
 .metric-value { display: block; margin: 16px 0 10px; font-size: 34px; font-weight: 500; line-height: 1.2; letter-spacing: -1px; font-variant-numeric: tabular-nums; }
 .metric-value span { margin-left: 8px; font-size: 14px; font-weight: 400; letter-spacing: 0; color: var(--brand-sage); }
 .metric-card p { font-size: 13px; line-height: 1.6; color: var(--brand-sage); margin: 0; }
 .panel { background: var(--brand-white); margin-bottom: 36px; }
 .panel-heading { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 0 0 22px; }
 h2 { font-size: 20px; font-weight: 550; letter-spacing: -0.5px; margin: 0; }
 .panel-heading p { font-size: 14px; color: var(--brand-sage); margin: 7px 0 0; line-height: 1.5; }
 .text-divider { margin: 0 6px; }
 .subtle-tag { flex-shrink: 0; font-size: 13px; color: var(--brand-sage); }
 .reading-tabs { display: flex; flex-wrap: wrap; gap: 0 25px; margin-bottom: 23px; border-bottom: 1px solid var(--brand-border); }
 .reading-tabs button { border: 0; border-bottom: 3px solid transparent; padding: 10px 0 12px; margin-bottom: -1px; color: var(--brand-sage); font-size: 14px; font-weight: 500; cursor: pointer; }
 .reading-tabs button:hover { color: var(--brand-olive); }
 .reading-tabs button.selected { border-bottom-color: var(--brand-olive); color: var(--brand-forest); }
 .chart-caption { display: flex; align-items: center; gap: 8px; margin-bottom: 16px; font-size: 14px; color: var(--brand-olive); }
 .legend-key { width: 22px; height: 3px; background: var(--brand-olive); }
 .unit-note { margin-left: auto; font-size: 13px; color: var(--brand-sage); }
 .chart-footer { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; padding: 14px 0; margin-top: 12px; border-bottom: 1px solid var(--brand-border); font-size: 13px; color: var(--brand-sage); }
 code { font-size: 12px; overflow-wrap: anywhere; color: var(--brand-sage); }
 .table-scroll { width: 100%; overflow-x: auto; }
 table { width: 100%; border-collapse: collapse; text-align: left; white-space: nowrap; }
 th { background: var(--brand-pale); padding: 12px 18px; font-size: 14px; color: var(--brand-forest); font-weight: 550; }
 td { padding: 14px 18px; font-size: 14px; color: var(--brand-sage); border-bottom: 1px solid var(--brand-border); }
 .time-cell { color: var(--brand-forest); font-weight: 500; }
 .number-cell { text-align: right; font-variant-numeric: tabular-nums; }
 .value-cell { font-weight: 550; color: var(--brand-forest); }
 .quality-tag { font-size: 13px; color: var(--brand-sage); }
 .quality-tag.flagged { background: var(--brand-lime); color: var(--brand-forest); padding: 3px 6px; }
 .table-footer { display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 13px 0; font-size: 13px; color: var(--brand-sage); }
 .source-note { display: flex; gap: 13px; padding-bottom: 28px; color: var(--brand-olive); }
 .source-note :global(svg) { flex-shrink: 0; margin-top: 2px; }
 .source-note h2 { font-size: 16px; color: var(--brand-forest); }
 .source-note p { margin: 7px 0 0; max-width: 920px; font-size: 14px; line-height: 1.75; color: var(--brand-sage); }
 .page-footer { display: flex; justify-content: space-between; gap: 15px; padding: 21px 0 25px; border-top: 1px solid var(--brand-border); font-size: 12px; color: var(--brand-sage); }
 :global(.mobile-menu) { display: none; }
 .menu-backdrop { display: none; }
 @media (max-width: 1250px) {
  main { padding: 30px 28px 0; }
  .topbar { padding: 0 28px; }
  .metric-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .metric-card { border-bottom: 1px solid var(--brand-border); }
  .metric-card:nth-child(2) { border-right: 0; }
  .metric-card:nth-child(3) { padding-left: 0; border-bottom: 0; }
  .metric-card:nth-child(4) { border-bottom: 0; }
 }
 @media (max-width: 850px) {
  .sidebar { transform: translateX(-100%); transition: transform 180ms ease; }
  .sidebar.open { transform: translateX(0); }
  .main-column { width: 100%; margin-left: 0; }
  :global(.mobile-menu) { display: inline-flex; }
  .menu-backdrop { display: block; position: fixed; inset: 0; z-index: 25; background: var(--brand-forest); opacity: 0.45; }
  .topbar-left { gap: 12px; }
 }
 @media (max-width: 540px) {
  main { padding: 25px 18px 0; }
  .topbar { padding: 0 13px; min-height: 65px; }
  .topbar-left > span:first-of-type, .breadcrumb-divider { display: none; }
  .page-heading { align-items: flex-start; flex-direction: column; gap: 16px; }
  .metric-card { padding: 15px 12px 20px; }
  .metric-value { font-size: 29px; }
  .metric-label { font-size: 14px; }
  .filter-bar { flex-wrap: wrap; }
  .date-control { width: 100%; text-align: left; padding-top: 10px; }
  .date-control small { display: inline; margin-left: 9px; }
  .panel-heading { align-items: flex-start; }
  .panel-heading .subtle-tag { display: none; }
  .table-footer { align-items: flex-start; flex-direction: column; gap: 8px; }
  .page-footer { flex-direction: column; gap: 5px; }
 }
 @media (prefers-reduced-motion: reduce) {
  :global(html) { scroll-behavior: auto; }
  .sidebar { transition: none; }
 }
</style>
