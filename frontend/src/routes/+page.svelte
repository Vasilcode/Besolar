<script lang="ts">
	import { onMount, untrack, tick } from 'svelte';
 import { page } from '$app/state';
 import { goto } from '$app/navigation';
	import type { PageProps } from './$types';
	let { data, form }: PageProps = $props();
	import { Activity, ArrowLeftRight, CalendarDays, ChartNoAxesCombined, ChartColumnIncreasing, ChevronDown, CircleHelp, Database, Download, MapPin, Menu, ShieldCheck, UserRound, Wallet, X } from '@lucide/svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import BrandLogo from '#lib/components/brand/brand-logo.svelte';
	import ThemeToggle from '#lib/components/theme/theme-toggle.svelte';
	const periodModule = () => import('#lib/components/dashboard/period-overview.svelte');
 let pro=$derived(data.viewMode==='pro');
	let view=$derived(page.url.searchParams.get('view')==='period'?'period':'day');
 let section=$derived(['overview','data',...(pro?['analyses','finance','comparison']:[])].includes(page.url.searchParams.get('section')??'')?page.url.searchParams.get('section')!:'overview');
 let viewName=$derived(pro?'Elektrarna Pro':'Elektrarna Lite');
 let screenTitle=$derived(section==='data'?'Tabela meritev':view==='day'?'Dnevni pregled':section==='analyses'?'Analize':section==='finance'?'Finance':section==='comparison'?'Primerjava obdobij':'Pregled obdobja');
 const screenDescriptions:Record<string,string>={'Dnevni pregled':'Koliko energije prevzamete iz omrežja in koliko je oddate.','Pregled obdobja':'Spremljajte meritve skozi več dni, mesecev ali let.','Analize':'Raziščite dnevne vzorce, obremenitve in letne čase.','Finance':'Ovrednotite energijo po svojih potrjenih pogodbenih cenah.','Primerjava obdobij':'Primerjajte dve obdobji in preverite spremembe.','Tabela meritev':'Natančne vrednosti in pokritost izbranih meritev.'};
 const sectionHref=(key:string)=>`/?view=period&section=${key}`;
 function changeSection(key:string){void goto(sectionHref(key),{reset:false});}
 let mobile=$state(false),menuButton:HTMLButtonElement,sidebar:HTMLElement;
 async function closeMenu(){menuOpen=false;await tick();menuButton?.focus();}
 async function toggleMenu(){if(menuOpen){closeMenu();return;}menuOpen=true;await tick();sidebar?.querySelector<HTMLElement>('button,a')?.focus();}
 function menuKeys(event:KeyboardEvent){if(!menuOpen||!mobile)return;if(event.key==='Escape'){event.preventDefault();closeMenu();}else if(event.key==='Tab'){const nodes=Array.from(sidebar.querySelectorAll<HTMLElement>('a[href],button,summary')).filter(el=>el.getClientRects().length>0&&(!el.closest('details:not([open])')||el.tagName==='SUMMARY'));const first=nodes[0],last=nodes.at(-1);if(event.shiftKey&&document.activeElement===first){event.preventDefault();last?.focus();}else if(!event.shiftKey&&document.activeElement===last){event.preventDefault();first?.focus();}}}
 async function openInfo(id:string){menuOpen=false;await tick();const target=document.getElementById(id);if(target instanceof HTMLDetailsElement)target.open=true;await tick();target?.querySelector<HTMLElement>('summary')?.focus();target?.scrollIntoView({block:'start'});}
 $effect(()=>{if(view==='day'&&section==='data')dailyRowsOpen=true;});
 $effect(()=>{if(!menuOpen||!mobile)return;const previous=document.body.style.overflow;document.body.style.overflow='hidden';return()=>{document.body.style.overflow=previous;};});
 let navItems=$derived([
  {key:'day',label:'Dnevni pregled',icon:ChartNoAxesCombined,href:'/',active:view==='day'&&section!=='data'},
  {key:'overview',label:'Pregled obdobja',icon:CalendarDays,href:sectionHref('overview'),active:view==='period'&&section==='overview'},
  ...(pro?[
   {key:'analyses',label:'Analize',icon:ChartColumnIncreasing,href:sectionHref('analyses'),active:view==='period'&&section==='analyses'},
   {key:'finance',label:'Finance',icon:Wallet,href:sectionHref('finance'),active:view==='period'&&section==='finance'},
   {key:'comparison',label:'Primerjava obdobij',icon:ArrowLeftRight,href:sectionHref('comparison'),active:view==='period'&&section==='comparison'}]:[]),
  {key:'data',label:'Tabela meritev',icon:Database,href:`/?view=${view}&section=data#readings`,active:section==='data'}
 ]);
 let dailyRowsOpen=$state(false),dataRequest=$state(0);
 async function openReadings(){menuOpen=false;if(view==='day')dailyRowsOpen=true;await tick();document.getElementById('readings')?.scrollIntoView({behavior:'smooth',block:'start'});}

	const chartModule = () => import('#lib/components/dashboard/measurement-chart.svelte');
	const qualityModule=()=>import('#lib/components/dashboard/measurement-quality.svelte');
 let qualityOpen=$state(false);
 async function openQuality(){qualityOpen=true;await tick();document.querySelector<HTMLElement>('#daily-quality>summary')?.focus();document.getElementById('daily-quality')?.scrollIntoView({block:'start'});}
	const connectionModule = () => import('#lib/components/dashboard/backend-connection.svelte');
	import { getDailyMeasurements, getMeterAvailability, getMeters } from '#lib/api/client.js';
	import { intervalLabel, metricLabel } from '#lib/charts/daily.js';
	import type { DailyMeasurements, Meter, MeterAvailability } from '#lib/types/energy.js';

	let meters = $state.raw<Meter[]>([]);
	let metersLoading = $state(true);
	let metersError = $state('');
	let meterId = $state('');
	let date = $state('');
	let availability = $state.raw<MeterAvailability | null>(null);
	let availabilityError = $state('');
	let availabilityLoading = $state(false);
	let availabilityRetry = $state(0);
	let readingType = $state('');
	let together = $state(untrack(()=>data.viewMode==='basic'));
	let dataset = $state.raw<DailyMeasurements | null>(null);
	let status = $state<'idle' | 'loading' | 'ready' | 'error'>('idle');
	let errorMessage = $state('');
	let retry = $state(0);
	let showAll = $state(false);
	let menuOpen = $state(false);
	let diagnosticsOpen = $state(false);
	let metersController: AbortController | undefined;
	let current = $derived(dataset?.meter.id === Number(meterId) && dataset.date === date ? dataset : null);
	let series = $derived(current?.series.find((item) => item.readingType === readingType));
	let seriesColor = $derived(series?.direction==='export'?'var(--data-export)':series?.quantity==='power'?'var(--data-average)':'var(--data-import)');
 let readingOptions=$derived(current?.series.filter(s=>pro||s.quantity==='energy').toSorted((a,b)=>Number(a.quantity==='power')-Number(b.quantity==='power'))??[]);
 function chooseReading(value:string){if(value==='combined'&&importSeries){readingType=importSeries.readingType;together=true;}else{readingType=value;together=false;}showAll=false;}

	let measurements = $derived(series?.measurements ?? []);
	let importSeries = $derived(current?.series.find(s=>s.quantity==='energy'&&s.direction==='import'));
	let exportSeries = $derived(current?.series.find(s=>s.quantity==='energy'&&s.direction==='export'));
	let energyTogether = $derived(together && series?.quantity==='energy' && series.direction==='import' && exportSeries!==undefined);
	let importAnalysis = $derived(current?.series.find(s => s.quantity === 'energy' && s.direction === 'import')?.analysis);
	let exportAnalysis = $derived(current?.series.find(s => s.quantity === 'energy' && s.direction === 'export')?.analysis);
	let balance = $derived(current?.energyBalance);
	let coverage = $derived(series?.analysis?.coverage);
	let partial = $derived(current?.series.some(s => (pro || s.quantity==='energy') && s.analysis && s.analysis.coverage.status !== 'complete'));
	let annotated = $derived(current?.series.some(s => (pro || s.quantity==='energy') && s.summary.qualityFlagCount > 0));
	let flagged = $derived(series?.summary.qualityFlagCount ?? 0);
	let visibleRows = $derived(showAll ? measurements : measurements.slice(0, 8));
	let expected = $derived(coverage?.expectedIntervals ?? null);
	let ready = $derived(status === 'ready' && current !== null);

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
  const media=window.matchMedia('(max-width:850px)');
  const update=()=>{mobile=media.matches;if(!mobile)menuOpen=false;};update();media.addEventListener('change',update);
  return ()=>{metersController?.abort();media.removeEventListener('change',update);};
 });

	$effect(() => {
		const id=Number(meterId);void availabilityRetry;
		const controller=new AbortController();availability=null;availabilityError='';availabilityLoading=Boolean(id);
		if(!id)return;
		void getMeterAvailability(id,fetch,controller.signal).then(result=>{
			if(controller.signal.aborted)return;
			availability=result;
			if(!result.lastDate)date='';
			else if(!date || date<result.firstDate! || date>result.lastDate)date=result.lastDate;
		}).catch((error:unknown)=>{
			if(controller.signal.aborted)return;
			availabilityError=error instanceof Error?error.message:'Razpoložljivosti meritev ni mogoče naložiti.';
		}).finally(()=>{if(!controller.signal.aborted)availabilityLoading=false;});
		return ()=>controller.abort();
	});

	$effect(() => {
		const id = Number(meterId);
		const selectedDate = date;
		void retry;
		const controller = new AbortController();
		dataset = null;
		showAll = false;
		errorMessage = '';
		if (view !== 'day' || !id || !selectedDate || availabilityLoading || availability?.meter.id !== id || !availability.lastDate) {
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
		const rows = [['merilno_mesto', 'interval_od_utc', 'interval_do_utc', 'interval_ljubljana', 'vrsta_meritve', 'enota', 'vrednost', 'ima_oznake_kakovosti', 'oznake_kakovosti'],
			...measurements.map((row) => [safeName, new Date(Date.parse(row.timestamp) - current.intervalMinutes * 60_000).toISOString(), row.timestamp, intervalLabel(row.timestamp, current.intervalMinutes), series!.readingType, series!.unit ?? '', row.value, String(row.hasQualityFlags), JSON.stringify(row.readingQualities)])];
		const csv = '\uFEFF' + rows.map((row) => row.map((cell) => `"${cell.replaceAll('"', '""')}"`).join(';')).join('\r\n');
		const url = URL.createObjectURL(new Blob([csv], { type: 'text/csv;charset=utf-8;' }));
		const link = document.createElement('a');
		link.href = url;
		link.download = `elektrarna-si-${current.meter.id}-${current.date}.csv`;
		link.click();
		setTimeout(() => URL.revokeObjectURL(url), 1000);
	}
</script>


<svelte:head>
	<title>{screenTitle} | {viewName}</title>
	<meta name="description" content="Dnevni pregled merilnih mest, energije in moči v platformi elektrarna.si." />
</svelte:head>

<a class="skip-link" href="#main">Preskoči na vsebino</a>
<svelte:window onkeydown={menuKeys} />
<div class="dashboard-shell">
 <aside bind:this={sidebar} class:open={menuOpen} class="sidebar" id="main-navigation" aria-label="Glavni meni" role={mobile&&menuOpen?'dialog':undefined} aria-modal={mobile&&menuOpen?true:undefined} inert={mobile&&!menuOpen}>
  <div class="sidebar-heading"><a href="/" class="brand" aria-label="elektrarna.si – dnevni pregled" onclick={()=>menuOpen=false}><BrandLogo /></a><button class="drawer-close" onclick={closeMenu} aria-label="Zapri meni"><X size={20}/></button></div>
  <div class="workspace"><span class="workspace-dot"></span><span>{viewName}</span></div>
  <p class="nav-caption">VAŠ PREGLED</p>
  <nav aria-label="Glavni pregledi">{#each navItems as item (item.key)}<a class="nav-item" class:active={item.active} href={item.href} aria-current={item.active?'page':undefined} onclick={()=>{menuOpen=false;if(item.key==='data')void openReadings();}}><item.icon size={20}/><span>{item.label}</span></a>{/each}</nav>
  <div class="sidebar-bottom">
   <a class="nav-item" href="/profil" onclick={()=>menuOpen=false}><UserRound size={20}/><span>Profil in nastavitve</span></a>
   <details class="sidebar-help"><summary><CircleHelp size={20}/><span>Pomoč in podatki</span><ChevronDown size={16}/></summary><div>
    <a href="#data-source" onclick={event=>{event.preventDefault();void openInfo('data-source');}}>Kako razumeti podatke</a>
    {#if pro}<a href="#connection" onclick={event=>{event.preventDefault();void openInfo('connection');}}>Preveri povezavo s podatki</a>{/if}
    <a href="/profil" onclick={()=>menuOpen=false}>Razlika med Lite in Pro</a>
   </div></details>
   <p class="sidebar-note">{pro?'Podrobne analize, ko jih potrebujete.':'Ključni podatki za vsak dan.'}</p>
  </div>
 </aside>
 {#if menuOpen&&mobile}<button class="menu-backdrop" aria-label="Zapri meni" tabindex="-1" onclick={closeMenu}></button>{/if}
 <div class="main-column" inert={mobile&&menuOpen}>
  <header class="topbar">
   <div class="topbar-left"><button bind:this={menuButton} class="menu-trigger" aria-expanded={menuOpen} aria-controls="main-navigation" onclick={()=>void toggleMenu()}><Menu size={20}/><span>Meni</span></button><strong class="current-location">{screenTitle}</strong></div>
   <form method="POST" action="/profil" class="mode-switch" aria-label="Izbira pogleda"><button name="viewMode" value="basic" disabled={!pro} class:chosen={!pro} aria-pressed={!pro}>Elektrarna Lite</button><button name="viewMode" value="pro" disabled={pro} class:chosen={pro} aria-pressed={pro}>Elektrarna Pro</button></form>
   <div class="account-actions"><a href="/profil" class="profile-link" aria-label="Profil in nastavitve"><UserRound size={18}/><span>Profil</span></a><ThemeToggle/>{#if data.user}<span class="account-name">{data.user.name||data.user.email}</span><form method="POST" action="?/odjava"><Button type="submit" variant="outline" size="sm">Odjava</Button></form>{:else}<a class="account-link" href="/prijava">{data.authUnavailable?'Preveri prijavo':'Prijava'}</a>{/if}</div>
  </header>
		<main id="main">
			{#if form?.authError}<p class="state-message" role="alert">{form.authError}</p>{/if}
			<div class="page-heading"><div><p class="eyebrow">{viewName}</p><h1>{screenTitle}</h1><p class="page-description">{screenDescriptions[screenTitle]} <span class="test-label">Testni podatki</span></p></div>{#if view === 'day'}<Button variant="outline" onclick={downloadCsv} disabled={!ready || !measurements.length}><Download size={16} /> Izvozi CSV</Button>{/if}</div>
			<div class="selection-panel">
			<section class="filter-bar" aria-label="Izbira podatkov">
				<div class="meter-control"><span class="filter-icon"><MapPin size={20} /></span><div><label for="meter">Merilno mesto</label><div class="select-wrap"><select id="meter" bind:value={meterId} disabled={metersLoading || !meters.length}>
					{#if !meters.length}<option value="">{metersLoading ? 'Nalagam …' : 'Ni merilnih mest'}</option>{/if}
					{#each meters as item (item.id)}<option value={String(item.id)}>{item.name}</option>{/each}
				</select><ChevronDown size={16} /></div></div></div>
				{#if view==='day'}<div class="date-control"><label for="date">Datum meritev</label><input id="date" type="date" min={availability?.firstDate ?? '1000-01-01'} max={availability?.lastDate ?? '9999-12-30'} disabled={availabilityLoading || !availability?.lastDate} bind:value={date} /><small>Lokalni čas · Europe/Ljubljana</small>{#if availability?.firstDate}<small>Na voljo: {availability.firstDate}–{availability.lastDate}</small>{/if}</div>{/if}
			</section>
			</div>
			<div class="request-status" aria-live="polite" aria-atomic="true">
				{#if metersError}<div class="state-message" role="alert"><div><strong>Merilnih mest ni mogoče naložiti</strong><p>{metersError}</p></div><Button variant="outline" size="sm" onclick={() => void loadMeters()}>Poskusi znova</Button></div>
				{:else if metersLoading}<p class="state-message">Nalagam merilna mesta …</p>
				{:else if !meters.length}<p class="state-message">V bazi še ni merilnih mest.</p>
				{:else if availabilityError}<div class="state-message" role="alert"><div><strong>Razpoložljivosti ni mogoče preveriti</strong><p>{availabilityError}</p></div><Button variant="outline" size="sm" onclick={() => availabilityRetry += 1}>Poskusi znova</Button></div>
				{:else if availabilityLoading}<p class="state-message">Preverjam razpoložljive meritve …</p>
				{:else if availability && !availability.lastDate}<p class="state-message">Za izbrano merilno mesto še ni podprtih meritev.</p>
				{:else if view==='day' && status === 'loading'}<p class="state-message">Nalagam meritve za izbrani dan …</p>
				{:else if view==='day' && status === 'error'}<div class="state-message" role="alert"><div><strong>Meritev ni mogoče naložiti</strong><p>{errorMessage}</p></div><Button variant="outline" size="sm" onclick={() => retry += 1}>Poskusi znova</Button></div>
				{:else if view==='day' && status === 'idle'}<p class="state-message">Izberi datum za prikaz meritev.</p>{/if}
			</div>
			{#if view==='period'}
				{#if availability?.lastDate && availability.meter.id===Number(meterId)}{#key availability.meter.id}{#await periodModule()}<p>Pripravljam pregled obdobij …</p>{:then {default:PeriodOverview}}<PeriodOverview {availability} {pro} {dataRequest} requestedSection={section} onSectionChange={changeSection} externalNavigation />{:catch}<p role="alert">Pregleda obdobij ni mogoče naložiti. Osveži stran.</p>{/await}{/key}{/if}
			{:else}
			<div class="metric-grid" aria-label="Energetski povzetek" aria-busy={status === 'loading'}>
				<section class="metric-card"><div class="metric-label">Skupni odjem</div><strong class="metric-value" title={importAnalysis?.available.energyKwh ?? ''}>{metricLabel(importAnalysis?.available.energyKwh)}<span>kWh</span></strong><p>Vsota uporabnih intervalov odjema</p></section>
				<section class="metric-card"><div class="metric-label">Skupna oddaja</div><strong class="metric-value" title={exportAnalysis?.available.energyKwh ?? ''}>{metricLabel(exportAnalysis?.available.energyKwh)}<span>kWh</span></strong><p>Vsota uporabnih intervalov oddaje</p></section>
				<section class="metric-card"><div class="metric-label">Neto odjem</div><strong class="metric-value" title={balance?.available.netImportKwh ?? ''}>{metricLabel(balance?.available.netImportKwh)}<span>kWh</span></strong><p>Prevzeta − oddana energija. {balance?.available.direction === 'netImport' ? 'Presežek odjema' : balance?.available.direction === 'netExport' ? 'Presežek oddaje' : balance?.available.direction === 'balanced' ? 'Odjem in oddaja sta izenačena' : 'Ni skupnih uporabnih intervalov'}{#if balance && !balance.complete} · {balance.matchedIntervals}/{balance.expectedIntervals} skupnih intervalov{/if}</p></section>

			</div>
			{#if ready && (partial || annotated)}<div class="calculation-note" role="status">{#if partial}Nekateri intervali manjkajo ali niso primerni za izračun. Seštevki veljajo za razpoložljive uporabne intervale, razlika pa za skupne intervale odjema in oddaje. {/if}{#if annotated}Povzetki vključujejo označene meritve. Pomen oznak kakovosti še ni potrjen.{/if}</div>{/if}
			<div class="daily-workspace">
			<section class="panel chart-panel" aria-labelledby="chart-title" aria-busy={status === 'loading'}>
				<div class="panel-heading"><div><h2 id="chart-title">Potek meritev skozi dan</h2><p>{current?.meter.name ?? 'Izbrano merilno mesto'} <span class="text-divider">·</span> Europe/Ljubljana</p></div><span class="subtle-tag">{current ? `${current.intervalMinutes}-minutni odčitki` : 'Dnevni pregled'}</span></div>
				{#if ready && current}

                    <div class="reading-tabs" role="group" aria-label="Vrsta meritve">{#each readingOptions as item (item.readingType)}<button class:selected={!energyTogether && readingType===item.readingType} aria-pressed={!energyTogether&&readingType===item.readingType} onclick={()=>chooseReading(item.readingType)}>{item.quantity==='power'?'Moč odjema':item.direction==='export'?'Oddaja':'Odjem'} · {item.unit}</button>{/each}{#if importSeries&&exportSeries}<button class:selected={energyTogether} aria-pressed={energyTogether} onclick={()=>chooseReading('combined')}>Odjem in oddaja · kWh</button>{/if}</div>
                    <label class="mobile-reading-picker"><span id="daily-chart-picker-label">Prikaz grafa</span><select aria-labelledby="daily-chart-picker-label" value={energyTogether?'combined':readingType} onchange={event=>chooseReading(event.currentTarget.value)}>{#each readingOptions as item (item.readingType)}<option value={item.readingType}>{item.label} · {item.unit}</option>{/each}{#if importSeries&&exportSeries}<option value="combined">Odjem in oddaja · kWh</option>{/if}</select></label>

					{#if series && measurements.length}
						<div class="chart-caption"><span class="legend-key" style:background={seriesColor}></span> {series.label} <span class="unit-note">{series.unit ?? 'Enota ni določena'}</span>{#if energyTogether}<span style="width:12px;height:4px;background:var(--data-export);margin-left:18px"></span> {exportSeries?.label}{/if}</div>
						{#await chartModule()}
							<div class="empty-chart" role="status">Pripravljam graf …</div>
						{:then { default: MeasurementChart }}
							<MeasurementChart {measurements} startUtc={current.startUtc} endUtc={current.endUtc} intervalMinutes={current.intervalMinutes} label={series.label} unit={series.unit} color={seriesColor} comparison={energyTogether && exportSeries ? {measurements:exportSeries.measurements,label:exportSeries.label} : undefined} />
						{:catch}<div class="empty-chart" role="alert">Grafa ni mogoče naložiti. Osveži stran; odčitki so na voljo v tabeli.</div>{/await}
						<p class="chart-explanation">Manjkajoči odčitki prekinejo črto. Časovni zamik GMT loči ure ob premiku ure.</p>
					{:else}<div class="empty-chart"><Database size={26} /><strong>Za izbrano vrsto meritve na ta dan ni podatkov.</strong><span>Izberi drug datum, merilno mesto ali vrsto meritve.</span></div>{/if}
					{#if pro && series}<details class="chart-footer"><summary>Podrobnosti vrste meritve</summary><code>{series.readingType}</code></details>{/if}
				{:else}<div class="empty-chart"><ChartNoAxesCombined size={28} /><span>{status === 'loading' || metersLoading ? 'Pripravljam dnevni prikaz …' : 'Graf se prikaže po uspešnem nalaganju meritev.'}</span></div>{/if}
			</section>
			<aside class="supporting-metrics" aria-label="Pokritost in moč">				{#if pro}<section class="metric-card"><div class="metric-label">Povprečna moč odjema</div><strong class="metric-value" title={importAnalysis?.available.averagePowerKw ?? ''}>{metricLabel(importAnalysis?.available.averagePowerKw)}<span>kW</span></strong><p>Iz energije za pokrite intervale</p></section>
				<section class="metric-card peak-metric"><div class="metric-label">Najvišja moč odjema</div><strong class="metric-value" title={importAnalysis?.available.maximumPowerKw ?? ''}>{metricLabel(importAnalysis?.available.maximumPowerKw)}<span>kW</span></strong><p>{importAnalysis?.available.peakIntervalEndUtc ? intervalLabel(importAnalysis.available.peakIntervalEndUtc, current?.intervalMinutes ?? 15) : 'Ni podatkov'} · iz energije, {current?.intervalMinutes ?? 15}-min povprečje</p></section>
				{/if}<section class="metric-card coverage-metric"><div class="metric-label">{pro?'Pokritost izbrane serije':series?.direction==='export'?'Pokritost oddaje':'Pokritost odjema'}</div><strong class="metric-value">{metricLabel(coverage?.usablePercent, 2)}<span>%</span></strong><p>{coverage ? `${coverage.usableIntervals}/${coverage.expectedIntervals} uporabljenih intervalov · ${flagged} z oznako` : 'Ni računskih podatkov'}<br /><span>{expected !== null ? `Pričakovanih intervalov v dnevu: ${expected}` : 'Izberi dan in vrsto meritve'}</span></p><Button variant="ghost" size="sm" onclick={()=>void openQuality()} disabled={!availability||!date}>Pregled kakovosti</Button></section>
			</aside></div>
			<details class="panel table-panel reading-details" id="readings" bind:open={dailyRowsOpen}><summary>Posamezni odčitki <span>{measurements.length} zapisov · odpri tabelo</span></summary>
				<div class="panel-heading"><div><h2 id="table-title">Posamezni odčitki</h2><p>Izvorne decimalne vrednosti izbrane serije{series?.unit ? ` (${series.unit})` : ''}.</p></div><span class="subtle-tag">{measurements.length} zapisov</span></div>
				<div class="table-scroll"><table><thead><tr><th scope="col">Interval meritve</th><th scope="col">Merilno mesto</th><th scope="col">Vrsta</th><th scope="col" class="number-cell">Vrednost{series?.unit ? ` (${series.unit})` : ''}</th><th scope="col">Oznaka kakovosti</th></tr></thead><tbody>
					{#each visibleRows as row (row.id)}<tr><td class="time-cell"><time datetime={row.timestamp}>{intervalLabel(row.timestamp, current?.intervalMinutes ?? 15)}</time></td><td>{current?.meter.name}</td><td>{series?.label}</td><td class="number-cell value-cell">{row.value.replace('.', ',')}</td><td><span class:flagged={row.hasQualityFlags} class="quality-tag">{row.hasQualityFlags ? 'Prisotna oznaka' : 'Brez dodatne oznake'}</span>{#if row.hasQualityFlags}<details class="quality-details"><summary>Podrobnosti</summary><code>{JSON.stringify(row.readingQualities)}</code></details>{/if}</td></tr>
					{:else}<tr><td colspan="5">{status === 'loading' || metersLoading ? 'Nalagam odčitke …' : ready ? 'Za izbrano serijo ni odčitkov.' : 'Odčitki trenutno niso na voljo.'}</td></tr>{/each}
				</tbody></table></div>
				<div class="table-footer"><span>Prikazanih {visibleRows.length} od {measurements.length} odčitkov</span>{#if measurements.length > 8}<Button variant="ghost" size="sm" onclick={() => showAll = !showAll}>{showAll ? 'Prikaži manj' : 'Prikaži vse odčitke'}</Button>{/if}</div>
			</details>
            {#if availability&&date}<details class="quality-details-panel" id="daily-quality" bind:open={qualityOpen}><summary>Pokritost in kakovost podatkov</summary>{#if qualityOpen}<div class="quality-content">{#await qualityModule()}<p>Pripravljam pregled kakovosti …</p>{:then {default:MeasurementQuality}}<MeasurementQuality meterId={availability.meter.id} from={date} to={date} {availability} {pro} preferredReadingType={readingType}/>{:catch}<p role="alert">Pregleda kakovosti ni mogoče naložiti. Osvežite stran.</p>{/await}</div>{/if}</details>{/if}

			{/if}
			{#if pro}<details class="diagnostics" id="connection" ontoggle={(event) => diagnosticsOpen = event.currentTarget.open}>
				<summary>Preverjanje povezave s podatkovnim virom</summary>
				{#if diagnosticsOpen}{#await connectionModule()}<p>Nalagam preverjanje …</p>{:then { default: BackendConnection }}<BackendConnection />{:catch}<p>Preverjanja ni mogoče naložiti.</p>{/await}{/if}
			</details>{/if}
			{#if !pro}<p class="pro-hint">Za podrobnejše grafe, moč in finance izberite <a href="/profil">Elektrarna Pro</a>. V Elektrarna Lite ostanejo ključni podatki na enem mestu.</p>{/if}
			<details class="source-note" id="data-source"><summary><ShieldCheck size={18} /> O podatkih in izračunih</summary><div><p>Podatki prihajajo iz testne baze. Začetni datum je zadnji razpoložljivi dan izbranega merilnega mesta.</p><p>Prikazujemo odčitke izbranega merilnega mesta in njihovo pokritost. {#if pro}Podatke preberemo iz MySQL prek Rust API-ja. Energijo (kWh) in povprečno moč (kW) prikazujemo v ločenih serijah.{/if} Oddaja v omrežje ne predstavlja celotne proizvodnje elektrarne. Povzetki so prikazani na največ tri decimalna mesta. Posamezni odčitki v dnevni tabeli in izvozu ohranijo izvorno decimalno natančnost. Oznaka kakovosti sama po sebi ne pomeni napake meritve.</p></div></details>
			<footer class="page-footer"><span>elektrarna.si · Razvojni predogled</span><span>Zgodovinski podatki, brez spremljanja v živo</span></footer>
		</main>
	</div>
</div>

<style>
 .reading-details>summary{cursor:pointer;min-height:48px;padding:20px;font-size:16px;font-weight:550}.reading-details>summary span{font-size:12px;font-weight:400;color:var(--muted-foreground);margin-left:12px}.reading-details[open]>summary{border-bottom:1px solid var(--border)}
 .pro-hint{border-top:1px solid var(--border);padding:20px 0;font-size:14px;line-height:1.7;color:var(--muted-foreground)}.pro-hint a{color:var(--text-accent);text-decoration:underline;text-underline-offset:3px}
 :global(html) { scroll-behavior: smooth; scroll-padding-top: 24px; }
 :global(body) { margin: 0; background: var(--background); color: var(--foreground); }
 :global(:focus-visible) { outline: 3px solid var(--text-accent); outline-offset: 4px; }
 .skip-link { position: fixed; top: -80px; left: 20px; z-index: 100; padding: 12px 20px; background: var(--background); border: 2px solid var(--text-accent); }
 .skip-link:focus { top: 12px; }
 .dashboard-shell { display: flex; min-height: 100vh; }
 .sidebar { overflow-y:auto; position: fixed; inset: 0 auto 0 0; z-index: 30; display: flex; width: 240px; flex-direction: column; padding: 35px 20px 24px; background: var(--sidebar); color: var(--sidebar-foreground); }
 .brand { display: flex; align-items: center; gap: 10px; width: fit-content; padding: 0; font-size: 24px; --logo-ink: var(--brand-white); --logo-accent: var(--brand-lime); }
 .workspace { display:flex;align-items:center;gap:8px;margin:26px 10px 44px;font-size:12px;color:var(--brand-pale) }.workspace-dot{width:6px;height:6px;border-radius:50%;background:var(--brand-lime)}




 .nav-caption { margin: 0 10px 16px; font-size: 11px; letter-spacing: 1.2px; color: var(--brand-border); }
 nav { display: grid; gap: 7px; }
 .nav-item { display: flex; align-items: center; gap: 11px; padding: 13px 10px; font-size: 14px; font-weight: 500; color: var(--brand-pale); border-left: 3px solid transparent; }
 .main-column { margin-left: 240px; min-width: 0; width: calc(100% - 240px); }
 .topbar { display: flex; align-items: center; justify-content: space-between; min-height: 72px; padding: 0 44px; border-bottom: 1px solid var(--border); }
 .topbar-left { display: flex; align-items: center; gap: 17px; font-size: 14px; color: var(--muted-foreground); }
 .topbar-left strong { color: var(--foreground); font-weight: 500; }
 .account-actions { min-width: 0; display: flex; align-items: center; gap: 10px; font-size: 13px; }
 .account-name { min-width: 0; max-width: 190px; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; color: var(--muted-foreground); }
 .account-link { color: var(--text-accent); font-weight: 550; padding: 8px 0; }
 main { max-width: 1560px; margin: 0 auto; padding: 42px 44px 0; }
 .page-heading { display: flex; align-items: center; justify-content: space-between; gap: 20px; margin-bottom: 25px; }
 .eyebrow { margin: 0 0 12px; color: var(--text-accent); font-size: 11px; font-weight: 600; letter-spacing: 1.2px; }
 h1 { margin: 0; font-size: clamp(30px, 3vw, 39px); letter-spacing: -1.4px; font-weight: 550; line-height: 1.2; }
 .page-description { margin: 12px 0 0; font-size: 16px; color: var(--muted-foreground); line-height: 1.6; }




 .filter-bar { display: flex; align-items: center; justify-content: space-between; gap: 20px; margin-bottom: 25px; padding: 0 0 25px; border-bottom: 1px solid var(--border); }
 .meter-control { display: flex; align-items: center; gap: 14px; }
 .filter-icon { display: flex; color: var(--text-accent); }
 .meter-control label, .date-control > label { display: block; margin-bottom: 7px; font-size: 14px; color: var(--muted-foreground); }
 .select-wrap { position: relative; }
 select { width: 205px; max-width: 100%; padding-right: 28px; border: 0; background: transparent; appearance: none; font: inherit; color: var(--foreground); font-size: 18px; font-weight: 550; cursor: pointer; }
 .select-wrap :global(svg) { position: absolute; right: 5px; top: 7px; pointer-events: none; color: var(--text-accent); }
 .date-control { text-align: right; }
 .date-control input { padding: 7px 10px; border: 1px solid var(--border); background: var(--background); color: var(--foreground); font: inherit; font-size: 16px; }
 .state-message { display: flex; align-items: center; justify-content: space-between; gap: 16px; margin: 0 0 24px; padding: 18px; background: var(--secondary); font-size: 14px; }
 .state-message p { margin: 6px 0 0; }
 .empty-chart { min-height: 250px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 14px; padding: 24px; background: var(--secondary); color: var(--muted-foreground); text-align: center; font-size: 14px; }
 .empty-chart strong { color: var(--foreground); font-weight: 500; }
 .chart-explanation { font-size: 12px; color: var(--muted-foreground); margin: 10px 0 0; }
 .quality-details { margin-top: 6px; max-width: 260px; white-space: normal; }
 .quality-details summary { cursor: pointer; font-size: 12px; }
 select:disabled { cursor: wait; opacity: 0.6; }
 .date-control small { display: block; margin-top: 5px; font-size: 12px; color: var(--muted-foreground); }
 .metric-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap:28px; margin: 30px 0; }
 .metric-card { padding: 12px 0; min-width:0; }
 .metric-card:first-child { padding-left: 0; }
 .metric-card:nth-child(3n) { border-right: 0; }
 .metric-card:nth-child(4) { padding-left: 0; }
 .metric-value span { display: block; margin-top: 6px; }
 .calculation-note { margin: -15px 0 30px; padding: 14px; background: var(--secondary); color: var(--foreground); font-size: 14px; line-height: 1.65; }

 .metric-label { display: flex; justify-content: space-between; align-items: center; gap: 8px; font-size: 14px; font-weight: 500; color: var(--muted-foreground); }
 .metric-value { display: block; margin: 16px 0 10px; font-size: 34px; font-weight: 500; line-height: 1.2; letter-spacing: -1px; font-variant-numeric: tabular-nums; }
 .metric-value span { margin-left: 0; font-size: 14px; font-weight: 400; letter-spacing: 0; color: var(--muted-foreground); }
 .metric-card p { font-size: 13px; line-height: 1.6; color: var(--muted-foreground); margin: 0; }
 .panel { background: var(--background); margin-bottom: 36px; }
 .panel-heading { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 0 0 22px; }
 h2 { font-size: 20px; font-weight: 550; letter-spacing: -0.5px; margin: 0; }
 .panel-heading p { font-size: 14px; color: var(--muted-foreground); margin: 7px 0 0; line-height: 1.5; }
 .text-divider { margin: 0 6px; }
 .subtle-tag { flex-shrink: 0; font-size: 13px; color: var(--muted-foreground); }
 .reading-tabs { display: flex; flex-wrap: wrap; gap: 0 25px; margin-bottom: 23px; border-bottom: 1px solid var(--border); }
 .reading-tabs button { border: 0; border-bottom: 3px solid transparent; padding: 10px 0 12px; margin-bottom: -1px; color: var(--muted-foreground); font-size: 14px; font-weight: 500; cursor: pointer; }
 .reading-tabs button:hover { color: var(--text-accent); }
 .reading-tabs button.selected { border-bottom-color: var(--text-accent); color: var(--foreground); }
 .chart-caption { display: flex; align-items: center; gap: 8px; margin-bottom: 16px; font-size: 14px; color: var(--text-accent); }
 .legend-key { width: 22px; height: 3px; background: var(--chart-line); }
 .unit-note { margin-left: auto; font-size: 13px; color: var(--muted-foreground); }
 .chart-footer { padding: 14px 0; margin-top: 12px; border-bottom: 1px solid var(--border); font-size: 13px; color: var(--muted-foreground); }
 code { font-size: 12px; overflow-wrap: anywhere; color: var(--muted-foreground); }
 .table-scroll { width: 100%; overflow-x: auto; }
 table { width: 100%; border-collapse: collapse; text-align: left; white-space: nowrap; }
 th { background: var(--secondary); padding: 12px 18px; font-size: 14px; color: var(--foreground); font-weight: 550; }
 td { padding: 14px 18px; font-size: 14px; color: var(--muted-foreground); border-bottom: 1px solid var(--border); }
 .time-cell { color: var(--foreground); font-weight: 500; }
 .number-cell { text-align: right; font-variant-numeric: tabular-nums; }
 .value-cell { font-weight: 550; color: var(--foreground); }
 .quality-tag { font-size: 13px; color: var(--muted-foreground); }
 .quality-tag.flagged { background: var(--accent); color: var(--accent-foreground); padding: 3px 6px; }
 .table-footer { display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 13px 0; font-size: 13px; color: var(--muted-foreground); }
 .diagnostics { margin-bottom: 32px; border-top: 1px solid var(--border); padding-top: 18px; font-size: 14px; color: var(--muted-foreground); }
 .diagnostics > summary { cursor: pointer; color: var(--text-accent); }
 .source-note { padding:20px 0; border-top:1px solid var(--border); color:var(--text-accent); }
 .source-note>summary{display:flex;align-items:center;gap:10px;cursor:pointer;min-height:44px;font-size:14px}.source-note>summary::after{content:"+";margin-left:auto;font-size:20px}.source-note[open]>summary::after{content:"−"}.source-note>div{max-width:760px;padding:12px 0}
 .source-note :global(svg) { flex-shrink: 0; margin-top: 2px; }

 .source-note p { margin: 7px 0 0; max-width: 920px; font-size: 14px; line-height: 1.75; color: var(--muted-foreground); }
 .page-footer { display: flex; justify-content: space-between; gap: 15px; padding: 21px 0 25px; border-top: 1px solid var(--border); font-size: 12px; color: var(--muted-foreground); }
 .menu-backdrop { display: none; }
 @media (max-width: 1250px) {
  main { padding: 30px 28px 0; }
  .topbar { padding: 0 28px; }

 }
 @media (max-width: 850px) {
  .sidebar { transform: translateX(-100%); transition: transform 180ms ease; }
  .sidebar.open { transform: translateX(0); }
  .main-column { width: 100%; margin-left: 0; }
  .menu-backdrop { display: block; position: fixed; inset: 0; z-index: 25; background: var(--brand-forest); opacity: 0.45; }
  .topbar-left { gap: 12px; }
 }
 @media (max-width: 540px) {
  main { padding: 25px 18px 0; }
  .topbar { padding: 0 13px; min-height: 65px; }
  .account-name { display: none; }
  .account-actions { gap: 8px; }

  .page-heading { align-items: flex-start; flex-direction: column; gap: 16px; }
  .metric-card { padding: 15px 12px 20px; }
  .metric-value { font-size: 26px; overflow-wrap: anywhere; }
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

 .test-label{display:inline-block;font-size:11px;line-height:1.5;border:1px solid var(--border);border-radius:3px;padding:3px 7px;margin-left:12px;vertical-align:middle;white-space:nowrap}
 .selection-panel{display:flex;align-items:center;justify-content:space-between;gap:24px;flex-wrap:wrap;border-block:1px solid var(--border);padding:20px 0;margin-top:30px}
 .selection-panel .filter-bar{border:0;margin:0;padding:0;gap:28px;width:100%}.date-control small{display:none}.date-control input{min-height:44px}.select-wrap select{min-height:44px}
 .daily-workspace{display:grid;grid-template-columns:minmax(0,1fr) 230px;gap:28px;align-items:start;margin-bottom:32px}.chart-panel{min-width:0;border:1px solid var(--border);border-radius:6px;padding:24px;margin:0}.supporting-metrics{border:1px solid var(--border);border-radius:6px;padding:4px 20px}.supporting-metrics .metric-card{padding:22px 0;border:0;border-bottom:1px solid var(--border)}.supporting-metrics .metric-card:last-child{border-bottom:0}.supporting-metrics .metric-value{font-size:25px;margin:12px 0 8px;letter-spacing:-.6px}.supporting-metrics .metric-value span{display:inline;margin-left:7px}.supporting-metrics .metric-label{font-size:13px}.supporting-metrics .metric-card p{font-size:12px}
 .chart-footer>summary{cursor:pointer;min-height:32px}.chart-footer code{display:block;padding:10px 0}.reading-details{border:1px solid var(--border);border-radius:6px}.reading-details>.panel-heading,.reading-details>.table-footer{padding:20px}.reading-details>summary span{float:right}.metric-value{overflow-wrap:anywhere}.metric-grid>.metric-card{border-right:1px solid var(--border);padding-right:20px}.metric-grid>.metric-card:last-child{border:0}
 @media(max-width:1350px){.daily-workspace{grid-template-columns:minmax(0,1fr)}.supporting-metrics{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:22px;border:0;padding:0}.supporting-metrics .metric-card{border-bottom:0}.selection-panel{gap:18px}.selection-panel .filter-bar{flex:1;justify-content:space-between}}
 @media(max-width:650px){.metric-grid{gap:16px;margin-block:24px}.metric-label{font-size:12px}.metric-value{font-size:25px}.metric-card p{font-size:12px}.metric-grid>.metric-card{padding-right:10px}.chart-panel{padding:20px 14px}.supporting-metrics{grid-template-columns:repeat(2,minmax(0,1fr));gap:12px}.coverage-metric{grid-column:1/-1}.selection-panel .filter-bar{width:100%;justify-content:space-between}.selection-panel .meter-control{min-width:0;flex:1}.selection-panel .meter-control>div{min-width:0}.selection-panel .date-control{width:auto;padding:0;text-align:left}.selection-panel .filter-icon{display:none}.selection-panel select{width:150px;font-size:15px}.selection-panel .date-control input{width:145px;font-size:14px}.selection-panel .filter-bar{gap:12px}.test-label{margin-left:0}.page-description{display:flex;flex-wrap:wrap;gap:8px;align-items:center}.reading-details>summary span{display:block;float:none;margin:8px 0 0}.chart-caption{flex-wrap:wrap;font-size:12px}.reading-tabs{gap:0 16px}.reading-tabs button{font-size:13px;min-height:44px}}
 @media(max-width:650px){.metric-grid{grid-template-columns:repeat(2,minmax(0,1fr))}.metric-grid>.metric-card:nth-child(2){border:0}.metric-grid>.metric-card:last-child{grid-column:1/-1;border-top:1px solid var(--border);padding-top:16px}}
 @media(max-width:380px){.selection-panel .filter-bar{align-items:flex-start;flex-wrap:wrap}.selection-panel .meter-control{flex-basis:100%}.selection-panel select{width:100%}.selection-panel .meter-control>div{width:100%}.selection-panel .date-control{width:100%}.selection-panel .date-control input{width:100%}}


 .mobile-reading-picker{display:none}.page-heading :global(button){min-height:44px}
 @media(max-width:650px){.reading-tabs{display:none}.mobile-reading-picker{display:grid;gap:8px;font-size:12px;color:var(--muted-foreground);margin-bottom:24px}.mobile-reading-picker select{width:100%;font-size:14px;font-weight:400;border:1px solid var(--border);border-radius:4px;padding:10px 12px;appearance:auto;min-height:44px;background:var(--background)}}

 .sidebar-heading{display:flex;align-items:center;justify-content:space-between;gap:12px}.sidebar{padding:30px 16px 24px}.sidebar .brand{max-width:190px}.sidebar .workspace{margin:22px 14px 28px}.sidebar .nav-caption{margin:0 14px 12px;font-size:10px;letter-spacing:1.4px}.sidebar nav{gap:6px}.nav-item{border:0;border-radius:5px;padding:14px;min-height:48px;line-height:1.5;font-size:14px;font-weight:450}.nav-item :global(svg){flex-shrink:0}.nav-item:hover{background:color-mix(in srgb,var(--brand-white) 8%,transparent)}.nav-item.active{color:var(--brand-forest);background:var(--brand-pale);font-weight:550}.sidebar-bottom{margin-top:auto;padding-top:32px}.sidebar-help{margin-top:8px;color:var(--brand-pale)}.sidebar-help summary{display:flex;gap:11px;align-items:center;min-height:48px;padding:12px 14px;cursor:pointer;font-size:14px;list-style:none}.sidebar-help summary::-webkit-details-marker{display:none}.sidebar-help summary :global(svg:last-child){margin-left:auto}.sidebar-help>div{display:grid;gap:4px;padding:4px 10px 12px 35px}.sidebar-help a{padding:10px 8px;min-height:44px;font-size:13px;line-height:1.6;border-radius:4px}.sidebar-help a:hover{background:color-mix(in srgb,var(--brand-white) 8%,transparent)}.sidebar-note{border-top:1px solid var(--brand-sage);font-size:12px;line-height:1.7;color:var(--brand-border);margin:22px 14px 0;padding-top:18px}.drawer-close{display:none}.topbar{gap:18px;flex-wrap:wrap;padding-block:14px}.topbar-left{gap:12px}.current-location{font-size:14px}.mode-switch{display:flex;gap:4px;border:1px solid var(--border);padding:3px;border-radius:6px;margin-left:auto}.mode-switch button{cursor:pointer;min-height:44px;padding:9px 14px;font-size:13px;border-radius:4px;color:var(--muted-foreground);white-space:nowrap}.mode-switch button.chosen{background:var(--foreground);color:var(--background);font-weight:550}.mode-switch button:hover:not(.chosen){background:var(--secondary)}.profile-link{display:flex;align-items:center;gap:7px;min-height:44px;padding:8px;color:var(--muted-foreground)}.menu-trigger{display:none}.nav-item:focus-visible,.sidebar-help :is(a,summary):focus-visible,.drawer-close:focus-visible{outline:2px solid var(--brand-lime);outline-offset:2px}
 @media(max-width:1100px){.topbar-left{flex:1}.account-actions{margin-left:auto}.mode-switch{margin-left:0;order:3}.account-name{max-width:120px}}
 @media(max-width:850px){.menu-trigger{display:inline-flex;align-items:center;gap:8px;min-height:44px;padding:8px 10px;font-size:14px;border:1px solid var(--border);border-radius:4px;cursor:pointer}.drawer-close{display:grid;place-items:center;min-width:44px;min-height:44px;border:1px solid var(--brand-sage);border-radius:4px;color:var(--brand-white);cursor:pointer}.sidebar{width:280px;max-width:calc(100vw - 24px)}.sidebar .brand{max-width:170px}.sidebar .workspace{margin-bottom:20px}.sidebar-heading{gap:8px}.sidebar-bottom{padding-top:24px}.sidebar{overscroll-behavior:contain}.current-location{font-size:13px}}
 @media(max-width:540px){.topbar{gap:10px 8px;padding:12px 18px}.current-location{display:none}.mode-switch{width:100%;margin:0}.mode-switch button{flex:1;padding-inline:8px;font-size:13px}.profile-link{padding-inline:4px;font-size:13px}.account-actions{gap:8px}.account-link{min-height:44px;display:inline-flex;align-items:center}.page-heading{gap:14px}.page-description{font-size:14px;line-height:1.7}.eyebrow{font-size:11px}.sidebar .nav-item{min-height:48px}}
.quality-details-panel{margin-bottom:28px;border:1px solid var(--border);border-radius:6px;min-width:0}.quality-details-panel>summary{cursor:pointer;min-height:48px;padding:20px;font-size:15px;font-weight:550}.quality-content{padding:0 24px 24px;min-width:0}.supporting-metrics :global(button){min-height:44px;margin-top:12px;padding-inline:0;color:var(--text-accent)}@media(max-width:600px){.quality-content{padding:0 14px 20px}}
</style>
