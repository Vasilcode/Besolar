<script lang="ts">
 import DetailDialog from '#lib/components/ui/detail-dialog.svelte';
 import ReportDialog from '#lib/components/dashboard/report-dialog.svelte';
	import { onMount, tick } from 'svelte';
 import { page } from '$app/state';
 import { goto, invalidateAll } from '$app/navigation';
 import { enhance, type SubmitFunction } from '$app/forms';
	import type { PageProps } from './$types';
	let { data, form }: PageProps = $props();
	import { ArrowLeft, ArrowRight, ArrowLeftRight, CalendarDays, ChartNoAxesCombined, ChartColumnIncreasing, ChevronDown, CircleHelp, Database, Download, List, MapPin, Menu, ShieldCheck, UserRound, Wallet, X } from '@lucide/svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import BrandLogo from '#lib/components/brand/brand-logo.svelte';
	import ThemeToggle from '#lib/components/theme/theme-toggle.svelte';
 import EnergySummary from '#lib/components/dashboard/energy-summary.svelte';
 import {calendarLabel,countLabel,energyStatus,shortCalendarLabel,shiftCalendarDay} from '#lib/charts/overview.js';
	const periodModule = () => import('#lib/components/dashboard/period-overview.svelte');
 let pro=$derived(data.viewMode==='pro');
	let view=$derived(page.url.searchParams.get('view')==='period'?'period':'day');
 let section=$derived(['overview','data',...(pro?['analyses','finance','comparison']:[])].includes(page.url.searchParams.get('section')??'')?page.url.searchParams.get('section')!:'overview');
 let viewName=$derived(pro?'Elektrarna Pro':'Elektrarna Lite');
 let viewDescription=$derived(pro?'Podrobne analize':'Osnovni pregled');
 let screenTitle=$derived(section==='data'?'Tabela meritev':view==='day'?'Dnevni pregled':section==='analyses'?'Analize':section==='finance'?'Finance':section==='comparison'?'Primerjava obdobij':'Pregled obdobja');
 const screenDescriptions:Record<string,string>={'Dnevni pregled':'Preverite, koliko energije ste iz omrežja prevzeli in koliko ste je oddali.','Pregled obdobja':'Oglejte si meritve za izbrane dni, mesece ali leta.','Analize':'Preverite, kdaj je obremenitev največja in kako se odjem in oddaja spreminjata čez dan in med letnimi časi.','Finance':'Preverite strošek prevzete energije in vrednost oddane energije po cenah, ki ste jih potrdili.','Primerjava obdobij':'Primerjajte dve obdobji in preverite spremembe.','Tabela meritev':'Oglejte si posamezne odčitke in preverite, ali so meritve popolne.'};
 const sectionHref=(key:string)=>`/?view=period&section=${key}`;
 function changeSection(key:string){void goto(sectionHref(key),{reset:false});}
 let mobile=$state(false),menuButton:HTMLButtonElement,sidebar:HTMLElement,viewPicker:HTMLDetailsElement;
 let switchingView = $state(false);
 let viewError = $state('');
 const switchView: SubmitFunction = ({ formData, cancel }) => {
  if (switchingView) {
   cancel();
   return;
  }
  const choice = formData.get('viewMode');
  switchingView = true;
  viewError = '';
  return async ({ result }) => {
   try {
    if (result.type !== 'redirect') {
     viewError = 'Pogleda ni mogoče spremeniti. Poskusite znova.';
     return;
    }
    if (choice === 'basic' && view === 'period' && ['analyses', 'finance', 'comparison'].includes(section)) {
     await goto(sectionHref('overview'), { replace: true, reset: false, refreshAll: true });
    } else {
     await invalidateAll();
    }
    if (viewPicker?.open) {
     viewPicker.open = false;
     viewPicker.querySelector('summary')?.focus();
    }
   } catch {
    viewError = 'Pogleda ni mogoče osvežiti. Osvežite stran in poskusite znova.';
   } finally {
    switchingView = false;
   }
  };
 };
 async function closeMenu(){menuOpen=false;await tick();menuButton?.focus();}
 async function toggleMenu(){if(menuOpen){closeMenu();return;}menuOpen=true;await tick();sidebar?.querySelector<HTMLElement>('button,a')?.focus();}
 function menuKeys(event:KeyboardEvent){if(event.key==='Escape'&&viewPicker?.open){viewPicker.open=false;viewPicker.querySelector<HTMLElement>('summary')?.focus();}if(!menuOpen||!mobile)return;if(event.key==='Escape'){event.preventDefault();closeMenu();}else if(event.key==='Tab'){const nodes=Array.from(sidebar.querySelectorAll<HTMLElement>('a[href],button,summary')).filter(el=>el.getClientRects().length>0&&(!el.closest('details:not([open])')||el.tagName==='SUMMARY'));const first=nodes[0],last=nodes.at(-1);if(event.shiftKey&&document.activeElement===first){event.preventDefault();last?.focus();}else if(!event.shiftKey&&document.activeElement===last){event.preventDefault();first?.focus();}}}
 async function openInfo(id: 'data-source' | 'connection') {
  if (menuOpen) await closeMenu();
  if (id === 'connection') diagnosticsOpen = true;
  else sourceOpen = true;
 }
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
 let dailyRowsOpen=$state(false);
 async function openReadings() {
  if (view === 'day') {
   dailyRowsOpen = true;
   return;
  }
  await tick();
  document.getElementById('readings')?.scrollIntoView({ block: 'start' });
 }

	const chartModule = () => import('#lib/components/dashboard/measurement-chart.svelte');
	const qualityModule=()=>import('#lib/components/dashboard/measurement-quality.svelte');
 const nightModule=()=>import('#lib/components/dashboard/night-overview.svelte');
 const patternsModule=()=>import('#lib/components/dashboard/historical-patterns.svelte');
 const durationModule=()=>import('#lib/components/dashboard/duration-curve.svelte');
 const insightsModule=()=>import('#lib/components/dashboard/energy-insights.svelte');
 let insightsOpen=$state(false);
 let durationOpen=$state(false);
 let patternsOpen=$state(false);
 let nightOpen=$state(false);
 let qualityOpen=$state(false);

	const connectionModule = () => import('#lib/components/dashboard/backend-connection.svelte');
	import { getDailyMeasurements, getMeterAvailability, getMeters } from '#lib/api/client.js';
	import { intervalLabel, dailyIntervalLabel, metricLabel, dailyReadingStates, dailySourceCsv, localTime } from '#lib/charts/daily.js';
	import type { DailyMeasurements, MeasurementSeries, Meter, MeterAvailability } from '#lib/types/energy.js';

	let meters = $state.raw<Meter[]>([]);
	let metersLoading = $state(true);
	let metersError = $state('');
	let meterId = $state('');
 let selectedMeter = $derived(meters.find((meter) => String(meter.id) === meterId));
	let date = $state('');
	let availability = $state.raw<MeterAvailability | null>(null);
	let availabilityError = $state('');
	let availabilityLoading = $state(false);
	let availabilityRetry = $state(0);
	let readingType = $state('');
	let together = $state(true);
	let dataset = $state.raw<DailyMeasurements | null>(null);
	let status = $state<'idle' | 'loading' | 'ready' | 'error'>('idle');
	let errorMessage = $state('');
	let retry = $state(0);
	let showAll = $state(false);
	let menuOpen = $state(false);
	let diagnosticsOpen = $state(false);
	let sourceOpen = $state(false);
	let metersController: AbortController | undefined;
	let current = $derived(dataset?.meter.id === Number(meterId) && dataset.date === date ? dataset : null);
	let series = $derived(current?.series.find((item) => item.readingType === readingType));
	let seriesColor = $derived(series?.direction==='export'?'var(--data-export)':series?.quantity==='power'?'var(--data-average)':'var(--data-import)');
 let readingOptions=$derived(current?.series.filter(s=>pro||s.quantity==='energy').toSorted((a,b)=>Number(a.quantity==='power')-Number(b.quantity==='power'))??[]);
 $effect(() => {
  if (!pro && readingOptions.length && !readingOptions.some(item => item.readingType === readingType)) {
   readingType = importSeries?.readingType ?? readingOptions[0].readingType;
  }
 });
 function chooseReading(value:string){if(value==='combined'&&importSeries){readingType=importSeries.readingType;together=true;}else{readingType=value;together=false;}showAll=false;}
 const readingName=(s:MeasurementSeries)=>s.quantity==='unknown'?`${s.label} (${s.readingType})`:s.quantity==='power'?'Moč odjema':s.direction==='export'?'V omrežje':'Iz omrežja';

	let measurements = $derived(series?.measurements ?? []);
 let readingStates=$derived(current?dailyReadingStates(measurements,current.startUtc,current.endUtc,current.intervalMinutes,series?.quantity):new Map());
 const excludedReading={duplicate:'Podvojen interval · izločen iz izračuna',invalid:'Negativna vrednost · izločena iz izračuna',offGrid:'Zunaj časovne mreže · izločen iz izračuna',unsupported:'Vrsta še ni opredeljena · brez izračuna'};
	let importSeries = $derived(current?.series.find(s=>s.quantity==='energy'&&s.direction==='import'));
	let exportSeries = $derived(current?.series.find(s=>s.quantity==='energy'&&s.direction==='export'));
	let energyTogether = $derived(together && series?.quantity==='energy' && series.direction==='import' && exportSeries!==undefined);
	let importAnalysis = $derived(current?.series.find(s => s.quantity === 'energy' && s.direction === 'import')?.analysis);
	let exportAnalysis = $derived(current?.series.find(s => s.quantity === 'energy' && s.direction === 'export')?.analysis);
 let dailyCoverage = $derived(energyStatus(importAnalysis,exportAnalysis));
	let balance = $derived(current?.energyBalance);
	let coverage = $derived(series?.analysis?.coverage);



	let visibleRows = $derived(showAll ? measurements : measurements.slice(0, 8));

	let ready = $derived(status === 'ready' && current !== null);
 let selectedCoverageAlert = $derived(ready && !dailyCoverage.needsAttention && coverage && coverage.status!=='complete');

	function stepDay(direction:number){
  if(!date||!availability?.firstDate||!availability.lastDate)return;
  const next=shiftCalendarDay(date,direction);
  if(next>=availability.firstDate&&next<=availability.lastDate)date=next;
 }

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
			if (!data.some((item) => String(item.id) === meterId)) {
    const requested = page.url.searchParams.get('meter');
    const initial = data.find((item) => String(item.id) === requested) ?? data[0];
    meterId = initial ? String(initial.id) : '';
   }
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
			availabilityError=error instanceof Error?error.message:'Ni mogoče preveriti, za katere dni so na voljo meritve.';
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
		const csv=dailySourceCsv(measurements,{startUtc:current.startUtc,endUtc:current.endUtc,intervalMinutes:current.intervalMinutes,meter:current.meter,readingType:series.readingType,unit:series.unit,quantity:series.quantity});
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
	<meta name="description" content="Dnevni pregled prevzete in oddane energije ter moči na vašem merilnem mestu." />
</svelte:head>

{#snippet dataFreshness()}
 <p class="data-freshness">
  {#if availability?.lastDate}
   {#if view === 'day' && date === availability.lastDate}
    <span>Gledate zadnji dan z meritvami.</span>
   {:else}
    <span>Meritve so na voljo do <strong>{shortCalendarLabel(availability.lastDate)}</strong>.</span>
   {/if}
  {/if}
  <span>Meritve niso prikazane v živo.</span>
 </p>
{/snippet}

<a class="skip-link" href="#main">Preskoči na vsebino</a>
<svelte:window onkeydown={menuKeys} onpointerdown={event=>{if(viewPicker?.open&&event.target instanceof Node&&!viewPicker.contains(event.target))viewPicker.open=false;}}/>
<div class="dashboard-shell">
 <aside bind:this={sidebar} class:open={menuOpen} class="sidebar" id="main-navigation" aria-label="Glavni meni" role={mobile&&menuOpen?'dialog':undefined} aria-modal={mobile&&menuOpen?true:undefined} inert={mobile&&!menuOpen}>
  <div class="sidebar-heading"><a href="/" class="brand" aria-label="elektrarna.si – dnevni pregled" onclick={()=>menuOpen=false}><BrandLogo /></a><button class="drawer-close" onclick={closeMenu} aria-label="Zapri meni"><X size={20}/></button></div>
  <a class="workspace" href="/profil" aria-label={`Spremeni pogled: ${viewName}`} onclick={()=>menuOpen=false}><span>Vaša elektrika</span><span class="view-badge">{pro?'Pro':'Lite'}</span></a>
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
   <details class="view-picker" bind:this={viewPicker}>
    <summary>{viewName}<ChevronDown size={16} aria-hidden="true" /></summary>
    <form method="POST" action="/profil" aria-label="Izbira pogleda" aria-busy={switchingView} use:enhance={switchView}>
     <p>Kateri pregled želite?</p>
     {#if viewError}<p class="view-error" role="alert">{viewError}</p>{/if}
     <button name="viewMode" value="basic" disabled={switchingView || !pro} aria-pressed={!pro}><strong>Elektrarna Lite</strong><span>Osnovni pregled</span></button>
     <button name="viewMode" value="pro" disabled={switchingView || pro} aria-pressed={pro}><strong>Elektrarna Pro</strong><span>Podrobne analize</span></button>
     <a href="/profil">Več o pogledih</a>
    </form>
   </details>
   <div class="account-actions"><a href="/profil" class="profile-link" aria-label="Profil in nastavitve"><UserRound size={18}/><span>Profil</span></a><ThemeToggle/>{#if data.user}<span class="account-name">{data.user.name||data.user.email}</span><form method="POST" action="?/odjava"><Button type="submit" variant="outline" size="sm">Odjava</Button></form>{:else}<a class="account-link" href="/prijava">{data.authUnavailable?'Preveri prijavo':'Prijava'}</a>{/if}</div>
  </header>
		<main id="main">
			{#if form?.authError}<p class="state-message" role="alert">{form.authError}</p>{/if}
            <div class="page-heading" class:daily-heading={view === 'day'}>
             <div>
              {#if view === 'period'}<p class="eyebrow">{viewName} · {viewDescription}</p>{/if}
              <h1>{view === 'day' && section !== 'data' ? 'Vaš pregled elektrike' : screenTitle}</h1>
              {#if view === 'period'}<p class="page-description">{screenDescriptions[screenTitle]}</p>{/if}
             </div>
             {#if selectedMeter?.source==='demo'}<span class="test-label">Testni podatki</span>{/if}
            </div>
            <section class="selection-panel" class:daily-selection={view === 'day'} aria-label="Izbira podatkov">
             <div class="meter-control">
              <label for="meter"><MapPin size={18} aria-hidden="true" />Merilno mesto</label>
              <select id="meter" bind:value={meterId} disabled={metersLoading || !meters.length}>
               {#if !meters.length}<option value="">{metersLoading ? 'Nalagam …' : 'Ni merilnih mest'}</option>{/if}
               {#each meters as item (item.id)}<option value={String(item.id)}>{item.name}</option>{/each}
              </select>
             </div>
             {#if view === 'day'}
              <div class="day-control" role="group" aria-labelledby="day-label">
               <p id="day-label">Datum meritev</p>
               <div class="day-navigation">
                <Button variant="outline" aria-label="Prejšnji dan" onclick={() => stepDay(-1)} disabled={!date || !availability?.firstDate || date <= availability.firstDate || availabilityLoading}>
                 <ArrowLeft size={18} aria-hidden="true" /><span>Prejšnji dan</span>
                </Button>
                {#if availability?.lastDate && date}
                 <details class="calendar-picker">
                  <summary aria-label={`Datum meritev, ${calendarLabel(date)}. Izberite drug datum.`}>
                   <CalendarDays size={18} aria-hidden="true" /><time datetime={date}>{calendarLabel(date)}</time><ChevronDown size={16} aria-hidden="true" />
                  </summary>
                  <div class="calendar-options">
                   <label for="date">Izberite datum</label>
                   <input id="date" type="date" min={availability.firstDate ?? undefined} max={availability.lastDate} value={date} onchange={({ currentTarget }) => {
                    if (currentTarget.value && currentTarget.validity.valid) date = currentTarget.value;
                    else currentTarget.value = date;
                   }} />
                   <Button variant="ghost" onclick={() => { date = availability?.lastDate ?? date; }} disabled={date === availability.lastDate}>Zadnji dan s podatki</Button>
                  </div>
                 </details>
                {:else}
                 <span class="date-unavailable">Datum ni na voljo</span>
                {/if}
                <Button variant="outline" aria-label="Naslednji dan" onclick={() => stepDay(1)} disabled={!date || !availability?.lastDate || date >= availability.lastDate || availabilityLoading}>
                 <span>Naslednji dan</span><ArrowRight size={18} aria-hidden="true" />
                </Button>
               </div>
              </div>
             {:else}
              {@render dataFreshness()}
             {/if}
            </section>
			<div class="request-status" aria-live="polite" aria-atomic="true">
				{#if metersError}<div class="state-message" role="alert"><div><strong>Merilnih mest ni mogoče naložiti</strong><p>{metersError}</p></div><Button variant="outline" size="sm" onclick={() => void loadMeters()}>Poskusi znova</Button></div>
				{:else if metersLoading}<p class="state-message">Nalagam merilna mesta …</p>
				{:else if !meters.length}<div class="state-message"><p>Za prikaz meritev dodajte svoje merilno mesto.</p><a class="account-link" href="/profil#dodaj-podatke">Dodaj podatke</a></div>
				{:else if availabilityError}<div class="state-message" role="alert"><div><strong>Podatki o razpoložljivih dneh trenutno niso dosegljivi</strong><p>{availabilityError}</p></div><Button variant="outline" size="sm" onclick={() => availabilityRetry += 1}>Poskusi znova</Button></div>
				{:else if availabilityLoading}<p class="state-message">Preverjam razpoložljive meritve …</p>
				{:else if availability && !availability.lastDate}<p class="state-message">Za izbrano merilno mesto še ni podprtih meritev.</p>
				{:else if view==='day' && status === 'loading'}<p class="state-message">Nalagam meritve za izbrani dan …</p>
				{:else if view==='day' && status === 'error'}<div class="state-message" role="alert"><div><strong>Meritev ni mogoče naložiti</strong><p>{errorMessage}</p></div><Button variant="outline" size="sm" onclick={() => retry += 1}>Poskusi znova</Button></div>
				{:else if view==='day' && status === 'idle'}<p class="state-message">Izberite dan, za katerega želite videti meritve.</p>{/if}
			</div>
			{#if view==='period'}
				{#if availability?.lastDate && availability.meter.id===Number(meterId)}{#key availability.meter.id}{#await periodModule()}<p>Pripravljam pregled obdobij …</p>{:then {default:PeriodOverview}}<PeriodOverview {availability} {pro} requestedSection={section} onSectionChange={changeSection} externalNavigation />{:catch}<p role="alert">Pregleda obdobij ni mogoče naložiti. Osvežite stran.</p>{/await}{/key}{/if}
			{:else}
            {#if ready}
             <EnergySummary imported={importAnalysis} exported={exportAnalysis} {balance} onQuality={() => qualityOpen = true} qualityDialogId="daily-quality-dialog" />
            {/if}
            {@render dataFreshness()}

			<div class="daily-workspace">
			<section class="panel chart-panel" aria-labelledby="chart-title" aria-busy={status === 'loading'}>
				<div class="panel-heading"><div><h2 id="chart-title">Izmenjava z omrežjem skozi dan</h2><p>Vsaka meritev zajema {current?.intervalMinutes??15} minut. Ure so prikazane po lokalnem času (Europe/Ljubljana).</p></div><span class="subtle-tag">{current ? `${current.intervalMinutes}-minutni odčitki` : 'Dnevni pregled'}</span></div>
				{#if ready && current}

                    <div class="reading-tabs" role="group" aria-label="Vrsta meritve">{#each readingOptions as item (item.readingType)}<button class:selected={!energyTogether && readingType===item.readingType} aria-pressed={!energyTogether&&readingType===item.readingType} onclick={()=>chooseReading(item.readingType)}>{readingName(item)}{#if item.unit} · {item.unit}{/if}</button>{/each}{#if importSeries&&exportSeries}<button class:selected={energyTogether} aria-pressed={energyTogether} onclick={()=>chooseReading('combined')}>Obe smeri · kWh</button>{/if}</div>
                    <label class="mobile-reading-picker"><span id="daily-chart-picker-label">Prikaz grafa</span><select aria-labelledby="daily-chart-picker-label" value={energyTogether?'combined':readingType} onchange={event=>chooseReading(event.currentTarget.value)}>{#each readingOptions as item (item.readingType)}<option value={item.readingType}>{readingName(item)}{#if item.unit} · {item.unit}{/if}</option>{/each}{#if importSeries&&exportSeries}<option value="combined">Obe smeri · kWh</option>{/if}</select></label>

					{#if series?.quantity==='unknown'}<div class="empty-chart"><strong>Pri tej vrsti odčitkov pomen vrednosti in merska enota še nista potrjena.</strong><span>Izvorne odčitke si lahko ogledate v tabeli meritev. V izračune jih ne vključujemo.</span></div>{:else if series&&(measurements.length||(energyTogether&&exportSeries?.measurements.length))}

						{#await chartModule()}
							<div class="empty-chart" role="status">Pripravljam graf …</div>
						{:then { default: MeasurementChart }}
							<MeasurementChart {measurements} startUtc={current.startUtc} endUtc={current.endUtc} intervalMinutes={current.intervalMinutes} label={series.quantity==='energy'?(series.direction==='export'?'V omrežje':'Iz omrežja'):series.label} unit={series.unit} quantity={series.quantity} color={seriesColor} total={series.analysis?.available.energyKwh} complete={series.analysis?.coverage.status==='complete'} comparison={energyTogether && exportSeries ? {measurements:exportSeries.measurements,label:'V omrežje',total:exportSeries.analysis?.available.energyKwh,complete:exportSeries.analysis?.coverage.status==='complete'} : undefined} />
						{:catch}<div class="empty-chart" role="alert">Grafa ni mogoče naložiti. Poskusite osvežiti stran ali si oglejte odčitke v tabeli.</div>{/await}
						<p class="chart-explanation">{#if importAnalysis?.available.peakIntervalEndUtc&&importAnalysis.available.maximumPowerKw!=='0'}{importAnalysis.coverage.status==='complete'?'Največ energije iz omrežja ste prevzeli':'Po razpoložljivih meritvah ste največ energije iz omrežja prevzeli'} v intervalu {dailyIntervalLabel(importAnalysis.available.peakIntervalEndUtc,current.startUtc,current.endUtc,current.intervalMinutes)}.{:else if importAnalysis?.coverage.status==='complete'}Ta dan iz omrežja niste prevzeli energije.{/if}</p>
					{:else}<div class="empty-chart"><Database size={26} /><strong>Za izbrano vrsto meritve na ta dan ni podatkov.</strong><span>Izberite drug datum, merilno mesto ali vrsto meritve.</span></div>{/if}
					{#if pro && series}<DetailDialog class="chart-footer" title="Podrobnosti vrste meritve"><code>{series.readingType}</code></DetailDialog>{/if}
				{:else}<div class="empty-chart"><ChartNoAxesCombined size={28} /><span>{status === 'loading' || metersLoading ? 'Pripravljam dnevni prikaz …' : 'Graf se bo prikazal, ko bodo meritve na voljo.'}</span></div>{/if}
			</section>
            </div>
            {#if pro&&ready}<section class="power-details" aria-label="Podrobnosti moči odjema"><h2>Moč odjema</h2><dl><div><dt>Povprečna moč v času z uporabnimi meritvami</dt><dd>{metricLabel(importAnalysis?.available.averagePowerKw)} kW</dd></div><div><dt>Najvišja 15-minutna povprečna moč</dt><dd>{metricLabel(importAnalysis?.available.maximumPowerKw)} kW</dd></div><div><dt>Pokritost izbrane serije</dt><dd>{metricLabel(coverage?.usablePercent,2)} %<small>Uporabni intervali: {coverage?.usableIntervals??0} / {coverage?.expectedIntervals??0}</small></dd></div></dl></section>{/if}
			<DetailDialog class="panel table-panel reading-details" id="readings" bind:open={dailyRowsOpen} title="Posamezni odčitki" priority={ready && measurements.length > 0 && !dailyCoverage.needsAttention && !selectedCoverageAlert ? 'important' : 'standard'} icon={List} wide>{#snippet label()}Prikaži posamezne {current?.intervalMinutes??15}-minutne meritve <span>{countLabel(measurements.length, 'record')}</span>{/snippet}
				<div class="panel-heading"><div><h2 id="table-title">Posamezni odčitki</h2><p>V tabeli so izvorne vrednosti izbrane vrste meritve{series?.unit ? ` (${series.unit})` : ''}.</p></div><Button variant="outline" onclick={downloadCsv} disabled={!ready||!measurements.length}><Download size={18}/>Prenesi meritve</Button></div>
				<div class="table-scroll"><table><thead><tr><th scope="col">Interval meritve</th><th scope="col">Merilno mesto</th><th scope="col">Vrsta</th><th scope="col" class="number-cell">Vrednost{series?.unit ? ` (${series.unit})` : ''}</th><th scope="col">Uporabnost in oznake kakovosti</th></tr></thead><tbody>
					{#each visibleRows as row (row.id)}<tr><td class="time-cell"><time datetime={row.timestamp}>{readingStates.get(row.id)==='offGrid'?`Čas zapisa: ${localTime(row.timestamp,true)}`:intervalLabel(row.timestamp, current?.intervalMinutes ?? 15)}</time></td><td>{current?.meter.name}</td><td>{series?.label}</td><td class="number-cell value-cell">{row.value.replace('.', ',')}</td><td>{#if readingStates.get(row.id) in excludedReading}<strong class="reading-notice">{excludedReading[readingStates.get(row.id) as keyof typeof excludedReading]}</strong>{/if}<span class:flagged={row.hasQualityFlags} class="quality-tag">{row.hasQualityFlags ? 'Prisotna oznaka' : 'Brez dodatne oznake'}</span>{#if row.hasQualityFlags}<DetailDialog class="quality-details" title="Podrobnosti"><code>{JSON.stringify(row.readingQualities)}</code></DetailDialog>{/if}</td></tr>
					{:else}<tr><td colspan="5">{status === 'loading' || metersLoading ? 'Nalagam odčitke …' : ready ? 'Za izbrano vrsto meritve ni odčitkov.' : 'Odčitki trenutno niso na voljo.'}</td></tr>{/each}
				</tbody></table></div>
				<div class="table-footer"><span>Prikaz odčitkov: {visibleRows.length} / {measurements.length}</span>{#if measurements.length > 8}<Button variant="ghost" size="sm" onclick={() => showAll = !showAll}>{showAll ? 'Prikaži manj' : 'Prikaži vse odčitke'}</Button>{/if}</div>
			</DetailDialog>
  {#if availability&&date}<DetailDialog class="quality-details-panel" id="daily-insights" bind:open={insightsOpen} title="Ugotovitve in naslednji koraki" wide>{#if insightsOpen}<div class="quality-content">{#await insightsModule()}<p>Pripravljam ugotovitve …</p>{:then {default:Insights}}<Insights {availability} from={date} to={date} {pro}/>{:catch}<p role="alert">Ugotovitev ni mogoče odpreti. Osvežite stran.</p>{/await}</div>{/if}</DetailDialog>{/if}
  {#if availability&&date}<ReportDialog id="daily-reports" {availability} from={date} to={date} {pro} />{/if}
            {#if availability&&date}<DetailDialog class="quality-details-panel" id="daily-quality" bind:open={qualityOpen} title="Pokritost in kakovost podatkov" priority={selectedCoverageAlert?'attention':'standard'} wide>{#snippet label()}{selectedCoverageAlert?(coverage?.missingIntervals?'Preveri manjkajoče meritve':'Preveri izbrane meritve'):'Pokritost in kakovost podatkov'}{/snippet}{#if qualityOpen}<div class="quality-content">{#await qualityModule()}<p>Pripravljam pregled kakovosti …</p>{:then {default:MeasurementQuality}}<MeasurementQuality meterId={availability.meter.id} from={date} to={date} {availability} {pro} preferredReadingType={readingType}/>{:catch}<p role="alert">Pregleda kakovosti ni mogoče naložiti. Osvežite stran.</p>{/await}</div>{/if}</DetailDialog>{/if}
  {#if availability&&date}<DetailDialog class="quality-details-panel" id="daily-night" bind:open={nightOpen} title="Nočni odjem in osnovna obremenitev" wide>{#if nightOpen}<div class="quality-content">{#await nightModule()}<p>Pripravljam nočni pregled …</p>{:then {default:NightOverview}}<NightOverview meterId={availability.meter.id} from={date} to={date}/>{:catch}<p role="alert">Nočnega pregleda ni mogoče naložiti. Osvežite stran.</p>{/await}</div>{/if}</DetailDialog>{/if}
  {#if availability&&date}<DetailDialog class="quality-details-panel" id="daily-patterns" bind:open={patternsOpen} title="Primerjava s preteklimi meritvami" wide>{#if patternsOpen}<div class="quality-content">{#await patternsModule()}<p>Pripravljam primerjavo …</p>{:then {default:HistoricalPatterns}}<HistoricalPatterns meterId={availability.meter.id} from={date} to={date}/>{:catch}<p role="alert">Primerjave ni mogoče naložiti. Osvežite stran.</p>{/await}</div>{/if}</DetailDialog>{/if}
  {#if availability&&date}<DetailDialog class="quality-details-panel" id="daily-load" bind:open={durationOpen} title="Konice in trajanje obremenitve" wide>{#if durationOpen}<div class="quality-content">{#await durationModule()}<p>Pripravljam pregled obremenitev …</p>{:then {default:DurationOverview}}<DurationOverview meterId={availability.meter.id} from={date} to={date} {pro}/>{:catch}<p role="alert">Pregleda obremenitev ni mogoče naložiti. Osvežite stran.</p>{/await}</div>{/if}</DetailDialog>{/if}

			{/if}
			{#if pro}<DetailDialog class="diagnostics" id="connection" bind:open={diagnosticsOpen} title="Preverjanje povezave s podatkovnim virom" wide>
				{#if diagnosticsOpen}{#await connectionModule()}<p>Pripravljam preverjanje povezave …</p>{:then { default: BackendConnection }}<BackendConnection />{:catch}<p>Preverjanja ni mogoče naložiti.</p>{/await}{/if}
			</DetailDialog>{/if}
			{#if !pro}<p class="pro-hint">Za primerjavo obdobij, podrobnosti o moči in finančni pregled odprite <a href="/profil">Elektrarna Pro · Podrobne analize</a>. Oba pogleda uporabljata iste meritve.</p>{/if}
			<DetailDialog class="source-note" id="data-source" bind:open={sourceOpen} title="O podatkih in izračunih">{#snippet label()}<ShieldCheck size={18} /> O podatkih in izračunih{/snippet}<div><p>{#if selectedMeter?.source==='demo'}Prikazane meritve so iz testne baze. {:else if selectedMeter?.source==='mojElektro'}Prikazane meritve so bile uvožene iz portala Moj Elektro. {:else if selectedMeter?.source==='mojElektroFile'}Prikazane meritve so iz naložene datoteke Moj Elektro. Za osvežitev naložite nov izvoz. {/if}Ob odprtju pregleda vidite zadnji dan, za katerega so na izbranem merilnem mestu na voljo meritve.</p><p>V pregledu vidite odčitke izbranega merilnega mesta in podatek o tem, koliko jih je na voljo. {#if pro}Energijo (kWh) in povprečno moč (kW) prikazujemo v ločenih serijah.{/if} Podatek o oddaji zajema samo energijo, ki je šla v omrežje. Za pregled celotne proizvodnje potrebujete tudi podatke elektrarne. Povzetke zaokrožimo na največ tri decimalna mesta. V dnevni tabeli in izvozu so odčitki zapisani z vsemi izvirnimi decimalkami. Oznaka kakovosti sama po sebi ne pomeni napake meritve.</p></div></DetailDialog>
			<footer class="page-footer"><span>elektrarna.si · Razvojni predogled</span><span>Zgodovinski podatki, brez spremljanja v živo</span></footer>
		</main>
	</div>
</div>

<style>
 :global(html){scroll-behavior:smooth;scroll-padding-top:24px}:global(body){margin:0;background:var(--background);color:var(--foreground)}:global(:focus-visible){outline:3px solid var(--text-accent);outline-offset:4px}
 .dashboard-shell{display:flex;min-height:100vh}.dashboard-shell :global(button){min-height:44px}.skip-link{position:fixed;top:-100px;left:20px;z-index:100;padding:12px 20px;background:var(--background);border:2px solid var(--text-accent)}.skip-link:focus{top:12px}
 .sidebar{overflow-y:auto;position:fixed;inset:0 auto 0 0;z-index:30;display:flex;width:240px;flex-direction:column;padding:30px 16px 24px;background:var(--sidebar);color:var(--sidebar-foreground);overscroll-behavior:contain}.sidebar-heading{display:flex;align-items:center;justify-content:space-between;gap:12px}.brand{display:block;width:190px;max-width:100%;--logo-ink:var(--brand-white);--logo-accent:var(--brand-lime)}.workspace{display:flex;align-items:center;justify-content:space-between;gap:12px;margin:26px 8px 30px;padding:12px 6px;font-size:17px;font-weight:500;line-height:1.5;color:var(--brand-pale)}.workspace:hover{color:var(--brand-white)}.workspace:focus-visible{outline:2px solid var(--brand-lime);outline-offset:3px}.view-badge{font-size:12px;font-weight:550;letter-spacing:.3px;padding:3px 9px;border:1px solid var(--brand-sage);border-radius:4px;color:var(--brand-pale)}.nav-caption{margin:0 14px 12px;font-size:12px;letter-spacing:1px;color:var(--brand-border)}.sidebar nav{display:grid;gap:6px}.nav-item{display:flex;align-items:center;gap:11px;border-radius:4px;padding:14px;min-height:48px;line-height:1.5;font-size:15px;color:var(--brand-pale)}.nav-item :global(svg){flex-shrink:0}.nav-item:hover{background:color-mix(in srgb,var(--brand-white) 8%,transparent)}.nav-item.active{color:var(--brand-forest);background:var(--brand-pale);font-weight:550}.sidebar-bottom{margin-top:auto;padding-top:32px}.sidebar-help{margin-top:8px;color:var(--brand-pale)}.sidebar-help summary{display:flex;gap:11px;align-items:center;min-height:48px;padding:12px 14px;cursor:pointer;font-size:15px;list-style:none}.sidebar-help summary::-webkit-details-marker{display:none}.sidebar-help summary :global(svg:last-child){margin-left:auto}.sidebar-help>div{display:grid;gap:4px;padding:4px 10px 12px 35px}.sidebar-help a{padding:10px 8px;min-height:44px;font-size:14px;line-height:1.6}.sidebar-help a:hover{background:color-mix(in srgb,var(--brand-white) 8%,transparent)}.sidebar-note{font-size:14px;line-height:1.7;color:var(--brand-border);margin:24px 14px 0}.drawer-close{display:none}.nav-item:focus-visible,.sidebar-help :is(a,summary):focus-visible,.drawer-close:focus-visible{outline:2px solid var(--brand-lime);outline-offset:2px}
 .main-column{margin-left:240px;min-width:0;width:calc(100% - 240px)}.topbar{display:flex;align-items:center;gap:16px;flex-wrap:wrap;min-height:76px;padding:14px 44px}.topbar-left{display:flex;align-items:center;gap:12px}.current-location{font-size:14px;font-weight:450;color:var(--muted-foreground)}.menu-trigger{display:none}.account-actions{min-width:0;display:flex;align-items:center;gap:12px;font-size:14px}.account-name{max-width:150px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:var(--muted-foreground)}.account-link{color:var(--text-accent);font-weight:550;padding:12px 0}.profile-link{display:flex;align-items:center;gap:7px;min-height:44px;padding:8px;color:var(--muted-foreground)}
 .view-picker{position:relative;margin-left:auto;font-size:14px}.view-picker>summary{display:flex;align-items:center;gap:10px;min-height:44px;cursor:pointer;list-style:none;padding:8px}.view-picker>summary::-webkit-details-marker{display:none}.view-picker>form{position:absolute;right:0;top:100%;z-index:20;width:270px;max-width:calc(100vw - 36px);padding:16px;background:var(--popover);color:var(--popover-foreground);border:1px solid var(--field-border)}.view-picker form p{font-size:14px;color:var(--muted-foreground);margin-bottom:10px}.view-picker button{display:block;text-align:left;width:100%;padding:12px;cursor:pointer}.view-picker button:disabled{background:var(--summary-background);opacity:1}.view-picker strong{display:block;font-size:16px;font-weight:550}.view-picker button span{display:block;margin-top:4px;font-size:14px;color:var(--muted-foreground)}.view-picker form a{display:block;padding:14px 12px;color:var(--text-accent);text-decoration:underline;text-underline-offset:3px}
 main{max-width:1440px;margin:0 auto;padding:32px 44px 0}.page-heading{display:flex;justify-content:space-between;align-items:flex-start;gap:16px;margin-bottom:32px}.eyebrow{font-size:14px;color:var(--text-accent);line-height:1.7;margin-bottom:12px}h1{font-size:clamp(30px,3vw,42px);letter-spacing:-1.3px;font-weight:550;line-height:1.2}.page-description{font-size:18px;color:var(--muted-foreground);line-height:1.75;margin-top:14px;overflow-wrap:anywhere}.test-label{font-size:14px;color:var(--muted-foreground);white-space:nowrap;margin-top:6px}
 .selection-panel { margin: 30px 0 24px; min-width: 0; }
 .meter-control { max-width: 460px; margin-bottom: 24px; min-width: 0; }
 .meter-control label, .day-control > p {
  display: flex; gap: 8px; align-items: center;
  font-size: 15px; color: var(--muted-foreground); margin-bottom: 8px;
 }
 select, input {
  font: inherit; background: var(--background); color: var(--foreground);
  border: 1px solid var(--field-border); border-radius: 3px;
  min-height: 48px; padding: 10px 12px; max-width: 100%; min-width: 0;
 }
 .meter-control select { width: 100%; font-size: 17px; }
 select:disabled { opacity: .6; cursor: wait; }
 .daily-heading { margin-bottom: 20px; }
 .daily-selection {
  display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, auto);
  align-items: start; gap: 16px 28px; margin: 0 0 20px;
 }
 .daily-selection .meter-control { margin-bottom: 0; }
 .day-control { min-width: 0; }
 .day-navigation { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; gap: 8px; align-items: start; }
 .day-navigation > :global(button) { min-width: 44px; min-height: 48px; padding-inline: 12px; font-size: 15px; }
 .calendar-picker > summary, .date-unavailable {
  display: flex; align-items: center; justify-content: center; gap: 8px;
  min-height: 48px; padding: 8px 12px; font-size: 16px; text-align: center;
 }
 .calendar-picker > summary {
  border: 1px solid var(--field-border); border-radius: 3px; cursor: pointer; list-style: none;
  background: var(--background); color: var(--foreground);
 }
 .calendar-picker > summary::-webkit-details-marker { display: none; }
 .calendar-picker > summary :global(svg) { flex-shrink: 0; }
 .calendar-picker[open] > summary :global(svg:last-child) { transform: rotate(180deg); }
 .calendar-options { display: grid; gap: 8px; padding-block: 12px 0; }
 .calendar-options label, .date-unavailable { color: var(--muted-foreground); }
 .calendar-options :global(button) { white-space: normal; color: var(--text-accent); padding-inline: 0; }
 .data-freshness { display: flex; flex-wrap: wrap; gap: 6px 20px; font-size: 15px; color: var(--muted-foreground); line-height: 1.65; }
 .data-freshness strong { font-weight: 500; color: var(--foreground); }
 .request-status ~ .data-freshness { margin: 12px 0 32px; }
 .view-picker .view-error { font-size: 15px; color: var(--foreground); }
 @media (max-width: 1150px) {
  .day-navigation > :global(button span) { display: none; }
 }
 .state-message{display:flex;align-items:center;justify-content:space-between;gap:16px;margin:20px 0;padding:20px;background:var(--secondary);font-size:16px;line-height:1.75}.state-message p{margin:6px 0 0}.empty-chart{min-height:220px;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:14px;padding:24px;background:var(--summary-background);color:var(--muted-foreground);text-align:center;font-size:16px;line-height:1.75}.empty-chart strong{color:var(--foreground);font-weight:500}
 .daily-workspace{min-width:0;margin-bottom:40px}.panel{min-width:0;margin-bottom:36px}.chart-panel{padding:0;border:0;background:transparent;box-shadow:none}.panel-heading{display:flex;align-items:flex-start;justify-content:space-between;gap:16px;flex-wrap:wrap;margin-bottom:24px}h2{font-size:22px;font-weight:550;letter-spacing:-.4px;line-height:1.5}.panel-heading p{font-size:16px;line-height:1.75;color:var(--muted-foreground);margin-top:8px}.subtle-tag{font-size:14px;color:var(--muted-foreground)}.reading-tabs{display:flex;flex-wrap:wrap;gap:12px 24px;margin-bottom:24px}.reading-tabs button{font-size:16px;color:var(--muted-foreground);padding:10px 0;cursor:pointer;border-bottom:2px solid transparent}.reading-tabs button.selected{color:var(--foreground);border-bottom-color:var(--text-accent);font-weight:550}.mobile-reading-picker{display:none}.chart-explanation{font-size:16px;line-height:1.8;margin:24px 0;color:var(--muted-foreground)}:global(.chart-footer){margin:24px 0;font-size:16px;color:var(--muted-foreground)}code{font-size:14px;overflow-wrap:anywhere;color:var(--muted-foreground)}
 .power-details{margin:20px 0 48px;max-width:900px}.power-details dl{margin-top:20px;display:grid;gap:18px}.power-details dl>div{display:flex;justify-content:space-between;gap:20px;font-size:16px;line-height:1.7}.power-details dt{color:var(--muted-foreground)}.power-details dd{text-align:right;font-variant-numeric:tabular-nums}.power-details small{display:block;font-size:14px;color:var(--muted-foreground)}
 :global(.reading-details){padding:0;border:0}:global(.reading-details) .panel-heading{margin-top:24px}.table-scroll{width:100%;overflow-x:auto}table{width:100%;border-collapse:collapse;text-align:left;white-space:nowrap}th{padding:14px 16px;font-size:15px;color:var(--muted-foreground);font-weight:500;border-bottom:1px solid var(--border)}td{padding:16px;font-size:16px;color:var(--foreground);border-bottom:1px solid var(--border)}.time-cell{font-variant-numeric:tabular-nums}.number-cell{text-align:right;font-variant-numeric:tabular-nums}.value-cell{font-weight:550}.reading-notice{display:block;font-size:14px;font-weight:550;margin-bottom:8px}.quality-tag{font-size:14px;color:var(--muted-foreground)}.quality-tag.flagged{color:var(--foreground)}:global(.quality-details){margin-top:6px;max-width:260px;white-space:normal}.table-footer{display:flex;justify-content:space-between;align-items:center;gap:12px;flex-wrap:wrap;font-size:15px;color:var(--muted-foreground);margin-top:18px}
 :global(.quality-details-panel){margin:32px 0;min-width:0}.quality-content{padding:8px 0 24px;min-width:0}:global(.diagnostics){margin-bottom:32px;padding-top:18px;font-size:16px;color:var(--muted-foreground)}.pro-hint{margin:32px 0;font-size:16px;line-height:1.8;color:var(--muted-foreground)}.pro-hint a{color:var(--text-accent);text-decoration:underline;text-underline-offset:3px}:global(.source-note){padding:20px 0;color:var(--text-accent)}:global(.source-note)>div{max-width:850px;padding:12px 0}:global(.source-note) p{font-size:16px;line-height:1.8;color:var(--muted-foreground);margin:12px 0}.page-footer{display:flex;justify-content:space-between;gap:16px;flex-wrap:wrap;padding:32px 0;font-size:14px;color:var(--muted-foreground)}.menu-backdrop{display:none}
 @media(max-width:1250px){main{padding:28px 28px 0}.topbar{padding-inline:28px}.account-name{display:none}}
 @media(max-width:850px){.sidebar{transform:translateX(-100%);transition:transform 180ms ease;width:280px;max-width:calc(100vw - 24px)}.sidebar.open{transform:translateX(0)}.main-column{width:100%;margin-left:0}.menu-backdrop{display:block;position:fixed;inset:0;z-index:25;background:var(--brand-forest);opacity:.45}.menu-trigger{display:inline-flex;align-items:center;gap:8px;padding:8px 10px;font-size:15px;border:1px solid var(--field-border);border-radius:3px;cursor:pointer}.drawer-close{display:grid;place-items:center;min-width:44px;min-height:44px;border:1px solid var(--brand-sage);border-radius:3px;color:var(--brand-white);cursor:pointer}.sidebar .brand{max-width:170px}.current-location{display:none}}
 @media(max-width:600px){main{padding:24px 18px 0}.topbar{padding:12px 18px;gap:8px 12px}.topbar-left{flex:1}.account-actions{gap:8px}.view-picker{margin-left:0;order:3;flex-basis:100%}.view-picker>summary{width:fit-content;padding-left:0}.view-picker>form{left:0;right:auto}.profile-link{font-size:14px;padding-inline:0}.page-heading{display:block}.test-label{display:block;margin-top:12px}.page-description{font-size:16px}.daily-heading{display:flex;flex-wrap:wrap;gap:6px;margin-bottom:16px}.daily-heading .test-label{margin-top:0}.daily-selection{grid-template-columns:minmax(0,1fr);gap:12px;margin-bottom:16px}.meter-control{max-width:none}.calendar-picker>summary{padding-inline:8px}.calendar-picker>summary :global(svg:first-child){display:none}.data-freshness{display:grid;gap:6px}.panel-heading .subtle-tag{display:none}.reading-tabs{display:none}.mobile-reading-picker{display:grid;gap:8px;font-size:15px;color:var(--muted-foreground);margin-bottom:24px}.mobile-reading-picker select{width:100%;font-weight:400;font-size:16px}.power-details dl>div{flex-wrap:wrap;gap:6px}.power-details dd{text-align:left}.state-message{align-items:flex-start;flex-wrap:wrap}.page-footer{display:grid}}
 @media(prefers-reduced-motion:reduce){:global(html){scroll-behavior:auto}.sidebar{transition:none}}
</style>
