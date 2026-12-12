<script lang="ts">
 import DetailDialog from '#lib/components/ui/detail-dialog.svelte';
 import DetailTrigger from '#lib/components/ui/detail-trigger.svelte';
 import ReportDialog from './report-dialog.svelte';
 import { untrack } from 'svelte';
 import { ChartNoAxesCombined } from '@lucide/svelte';
 import { Button } from '#lib/components/ui/button/index.js';
 import { getPeriodAnalytics, getPeriodComparison } from '#lib/api/client.js';
 import { metricLabel } from '#lib/charts/daily.js';
 import { energyStatus } from '#lib/charts/overview.js';
 import { heatmapWindow } from '#lib/charts/heatmap.js';
 import EnergySummary from './energy-summary.svelte';
 import type { MeterAvailability, PeriodAnalytics, AnalyticsResolution, PeriodComparison, FinanceReportInput, InsightsReport } from '#lib/types/energy.js';
 let { availability, pro=false, requestedSection='overview', onSectionChange, externalNavigation=false }: {availability:MeterAvailability;pro?:boolean;requestedSection?:string;onSectionChange?:(key:string)=>void;externalNavigation?:boolean}=$props();
 const financeModule=()=>import('./finance-workspace.svelte');
 const seasonsModule=()=>import('./seasonal-overview.svelte');
 const durationModule=()=>import('./duration-curve.svelte');
 const insightsModule=()=>import('./energy-insights.svelte');
 let confirmedFinance=$state.raw<FinanceReportInput|null>(null);
 let insightsOpen=$state(false);
 let hasReviewFinding=$state(false);
 let durationOpen=$state(false);
 const profileModule=()=>import('./day-profile.svelte');
 const patternsModule=()=>import('./historical-patterns.svelte');
 let patternsOpen=$state(false);
 const heatmapModule=()=>import('./energy-heatmap.svelte');
 let filtersOpen=$state(false);
 let workspace=$state('overview'),analysis=$state('heatmap'),financeVisited=$state(false);
 function selectWorkspace(key:string){workspace=key;if(key==='finance')financeVisited=true;onSectionChange?.(key);}
 $effect(()=>{const key=pro&&['analyses','finance','comparison'].includes(requestedSection)?requestedSection:requestedSection==='data'?'data':'overview';workspace=key;if(key==='finance')financeVisited=true;});
 $effect(()=>{if(!pro&&!['overview','data'].includes(workspace))workspace='overview';});
 const qualityModule=()=>import('./measurement-quality.svelte');
 const nightModule=()=>import('./night-overview.svelte');
 let nightOpen=$state(false);
 let qualityOpen=$state(false);

 const chartModule=()=>import('./period-chart.svelte');
 let from=$state(''),to=$state(''),resolution=$state<AnalyticsResolution>('day');
 let result=$state.raw<PeriodAnalytics|null>(null);
 let loading=$state(false),error=$state(''),mode=$state<'energy'|'power'|'net'>('energy');
 let previousFrom=$state(''),previousTo=$state('');
 let comparison=$state.raw<PeriodComparison|null>(null);
 let comparing=$state(false),comparisonError=$state('');
 let controller:AbortController|undefined,comparisonController:AbortController|undefined;
 let imported=$derived(result?.summary.series.find(s=>s.quantity==='energy'&&s.direction==='import')?.analysis);
 let exported=$derived(result?.summary.series.find(s=>s.quantity==='energy'&&s.direction==='export')?.analysis);
 let periodCoverage=$derived(energyStatus(imported,exported,'period'));
 let highlightInsights=$derived(workspace==='overview' && !periodCoverage.needsAttention && hasReviewFinding);
 function rememberFindings(report:InsightsReport) {
  if (!result || report.meter.id !== result.meter.id) return;
  const window = heatmapWindow(result.from,result.to);
  if (report.from === window.from && report.to === window.to) {
   hasReviewFinding = report.findings.some(f=>f.priority==='review');
  }
 }
 let dirty=$derived(result && (from!==result.from||to!==result.to||resolution!==result.resolution));
 let allRows=$state(false);
 let rows=$derived(allRows?result?.buckets:result?.buckets.slice(0,12));
 const names={importEnergy:'Skupni odjem',exportEnergy:'Skupna oddaja',netImport:'Neto odjem',averagePower:'Povprečna moč odjema',maximumPower:'Najvišja 15-minutna moč'};
 const shift=(date:string,days:number)=>{const d=new Date(`${date}T00:00:00Z`);d.setUTCDate(d.getUTCDate()+days);return d.toISOString().slice(0,10);};
 function preset(kind:'week'|'month'|'year'){
  to=availability.lastDate!;
  from=kind==='week'?shift(to,-6):kind==='month'?`${to.slice(0,7)}-01`:`${to.slice(0,4)}-01-01`;
  resolution=kind==='year'?'month':'day';void load();
 }
 async function load(){
  controller?.abort();comparisonController?.abort();confirmedFinance=null;comparison=null;comparisonError='';comparing=false;hasReviewFinding=false;
  const abort=new AbortController();controller=abort;loading=true;error='';result=null;allRows=false;
  try{
   const next=await getPeriodAnalytics(availability.meter.id,from,to,resolution,fetch,abort.signal);
   if(abort.signal.aborted)return;result=next;filtersOpen=false;
   const days=Math.round((Date.parse(next.to)-Date.parse(next.from))/86400000)+1;
   previousTo=shift(next.from,-1);previousFrom=shift(next.from,-days);
  }catch(e){if(!abort.signal.aborted)error=e instanceof Error?e.message:'Obdobja ni mogoče naložiti.';}
  finally{if(!abort.signal.aborted)loading=false;}
 }
 async function compare(){
  if(!result)return;comparisonController?.abort();const abort=new AbortController();comparisonController=abort;
  comparison=null;comparisonError='';comparing=true;
  try{const next=await getPeriodComparison(result.meter.id,result.from,result.to,previousFrom,previousTo,fetch,abort.signal);if(!abort.signal.aborted)comparison=next;}
  catch(e){if(!abort.signal.aborted)comparisonError=e instanceof Error?e.message:'Primerjave ni mogoče naložiti.';}
  finally{if(!abort.signal.aborted)comparing=false;}
 }
 $effect(()=>{if(!pro && mode==='power')mode='energy';});
 $effect(()=>{
  const id=availability.meter.id,last=availability.lastDate;
  if(id&&last)untrack(()=>preset('week'));
  return ()=>{controller?.abort();comparisonController?.abort();};
 });
</script>
{#snippet periodInsights(data:PeriodAnalytics)}
 <DetailDialog class="quality-panel" id="period-insights" bind:open={insightsOpen} title="Ugotovitve in naslednji koraki" priority={highlightInsights?'important':'standard'} icon={highlightInsights?ChartNoAxesCombined:undefined} wide>
  {#if insightsOpen}
   <div class="quality-content">
    {#await insightsModule()}<p>Pripravljam ugotovitve …</p>
    {:then {default:Insights}}<Insights {availability} from={data.from} to={data.to} {pro} onReport={rememberFindings}/>
    {:catch}<p role="alert">Ugotovitev ni mogoče odpreti. Osvežite stran.</p>{/await}
   </div>
  {/if}
 </DetailDialog>
{/snippet}
<section aria-label="Pregled obdobja" class="overview">
 <div class="period-context"><div><span class="context-label">Izbrano obdobje</span><h2 class="period-title">{result?`${result.from} – ${result.to}`:'Pripravljam pregled …'}</h2></div><Button variant="outline" disabled={loading} aria-expanded={filtersOpen} aria-controls="period-filters" onclick={()=>filtersOpen=!filtersOpen}>{filtersOpen?'Zapri nastavitve':'Spremeni obdobje'}</Button></div>
 <div id="period-filters" class="filter-panel" hidden={!filtersOpen}>
 <div class="presets" role="group" aria-label="Hitra izbira obdobja"><Button variant="outline" size="sm" onclick={()=>preset('week')}>Zadnjih 7 dni</Button><Button variant="outline" size="sm" onclick={()=>preset('month')}>Mesec do zadnje meritve</Button><Button variant="outline" size="sm" onclick={()=>preset('year')}>Leto do zadnje meritve</Button></div>
 <form class="filters" onsubmit={e=>{e.preventDefault();void load();}}>
  <label>Od<input type="date" min="1000-01-01" max="9999-12-30" required bind:value={from} /></label>
  <label>Do vključno<input type="date" min={from||'1000-01-01'} max="9999-12-30" required bind:value={to} /></label>
  <label><span id="period-resolution-label">Združevanje</span><select aria-labelledby="period-resolution-label" bind:value={resolution}><option value="hour">Po urah</option><option value="day">Po dnevih</option><option value="month">Po mesecih</option></select></label>
  <Button type="submit" disabled={loading}>Prikaži obdobje</Button>
 </form>
 <p class="hint">Na voljo: {availability.firstDate}–{availability.lastDate}. Lokalni datumi · Europe/Ljubljana. Največ 1096 dni in 800 skupin.</p>
 </div>
 {#if dirty}<p class="note" role="status">Za prikaz novih rezultatov izberite »Prikaži obdobje«.</p>{/if}
 <div aria-live="polite">{#if loading}<p class="note">Nalagam povzetke obdobja …</p>{:else if error}<p class="note" role="alert">{error} Izberite krajše obdobje ali združite meritve v večje časovne skupine.</p>{/if}</div>
 {#if result}
  <nav class="workspace-nav" class:external-navigation={externalNavigation} aria-label="Vsebina obdobja">{#each [{key:'overview',label:'Pregled'},{key:'analyses',label:'Analize'},{key:'finance',label:'Finance'},{key:'data',label:'Podatki'},{key:'comparison',label:'Primerjava'}].filter(t=>pro||['overview','data'].includes(t.key)) as tab}<button class:chosen={workspace===tab.key} aria-pressed={workspace===tab.key} onclick={()=>selectWorkspace(tab.key)}>{tab.label}</button>{/each}</nav>
  {#if workspace==='overview'}
  <EnergySummary {imported} {exported} balance={result.summary.energyBalance} scope="period" onQuality={() => qualityOpen = true} qualityDialogId="period-quality-dialog" />
  <div class="period-actions">
   <ReportDialog id="period-reports" {availability} from={result.from} to={result.to} {pro} financeInput={confirmedFinance} featured={!periodCoverage.needsAttention && !highlightInsights} />
   {@render periodInsights(result)}
  </div>
  {#if pro}<dl class="secondary-summary"><div><dt>Povprečna moč odjema</dt><dd>{metricLabel(imported?.available.averagePowerKw)} kW</dd></div><div><dt>Najvišja 15-minutna moč</dt><dd>{metricLabel(imported?.available.maximumPowerKw)} kW</dd></div></dl>{/if}
  <section class="panel" aria-labelledby="period-chart-title">
   <h2 id="period-chart-title">{mode==='energy'?'Odjem in oddaja':mode==='power'?'Moč odjema':'Razlika prevzem–oddaja'} skozi obdobje</h2>
   <div class="tabs" role="group" aria-label="Vsebina grafa">{#each [{key:'energy',label:'Energija · kWh'},{key:'power',label:'Moč · kW'},{key:'net',label:'Razlika · kWh'}].filter(t=>pro||t.key!=='power') as tab}<button class:chosen={mode===tab.key} aria-pressed={mode===tab.key} onclick={()=>mode=tab.key as typeof mode}>{tab.label}</button>{/each}</div>
   {#await chartModule()}<p>Pripravljam graf …</p>{:then {default:PeriodChart}}<PeriodChart {result} {mode} />{:catch}<p role="alert">Grafa ni mogoče naložiti. Rezultati so na voljo v tabeli.</p>{/await}
   <p class="hint">Svetlejši stolpci pomenijo nepopolno pokritost. Vrzeli so manjkajoči podatki.</p>
   <DetailDialog class="calculation-help" title="Kako berem te podatke?">  <p class="hint">Povzetke zaokrožimo na največ tri decimalna mesta. Neto odjem dobimo tako, da od prevzete energije odštejemo oddano. Upoštevamo intervale z uporabnimi meritvami v obeh smereh. Pozitivna vrednost pomeni, da ste več energije prevzeli, negativna pa, da ste je več oddali. Za celotno porabo objekta ali znesek v evrih potrebujemo dodatne podatke. {#if pro}Povprečna moč upošteva dejansko pokrito trajanje.{/if}</p></DetailDialog>
  </section>
  {/if}
  {#if pro&&workspace==='analyses'}
   <section class="panel"><h2>Podrobne analize</h2><p class="hint">Izberite analizo, ki vas zanima. Podatki se naložijo, ko jo odprete.</p>
   <div class="tabs" role="group" aria-label="Vrsta analize">{#each [{key:'insights',label:'Ugotovitve'},{key:'heatmap',label:'Toplotni zemljevid'},{key:'patterns',label:'Primerjava s preteklostjo'},{key:'profile',label:'Dnevni profil'},{key:'duration',label:'Trajanje moči'},{key:'seasons',label:'Letni časi'}] as tab}<button class:chosen={analysis===tab.key} aria-pressed={analysis===tab.key} onclick={()=>analysis=tab.key}>{tab.label}</button>{/each}</div>
   <div class="analysis-content">{#if analysis==='insights'}{#await insightsModule()}<p>Pripravljam ugotovitve …</p>{:then {default:Insights}}<Insights {availability} from={result.from} to={result.to} {pro} onReport={rememberFindings}/>{:catch}<p role="alert">Ugotovitev ni mogoče odpreti.</p>{/await}{:else if analysis==='patterns'}{#await patternsModule()}<p>Nalagam primerjavo …</p>{:then {default:HistoricalPatterns}}<HistoricalPatterns meterId={result.meter.id} from={result.from} to={result.to}/>{:catch}<p role="alert">Primerjave ni mogoče naložiti.</p>{/await}{:else if analysis==='heatmap'}{#await heatmapModule()}<p>Nalagam …</p>{:then {default:Component}}<Component meterId={result.meter.id} from={result.from} to={result.to} />{:catch}<p role="alert">Prikaza ni mogoče naložiti.</p>{/await}
   {:else if analysis==='profile'}{#await profileModule()}<p>Nalagam …</p>{:then {default:Component}}<Component meterId={result.meter.id} from={result.from} to={result.to} />{:catch}<p role="alert">Prikaza ni mogoče naložiti.</p>{/await}
   {:else if analysis==='duration'}{#await durationModule()}<p>Nalagam …</p>{:then {default:Component}}<Component meterId={result.meter.id} from={result.from} to={result.to} />{:catch}<p role="alert">Prikaza ni mogoče naložiti.</p>{/await}
   {:else}{#await seasonsModule()}<p>Nalagam …</p>{:then {default:Component}}<Component meterId={result.meter.id} from={result.from} to={result.to} />{:catch}<p role="alert">Prikaza ni mogoče naložiti.</p>{/await}{/if}</div></section>
  {/if}
  {#if pro&&financeVisited}<section class="panel" hidden={workspace!=='finance'} aria-label="Finančni pregled">{#await financeModule()}<p>Pripravljam finančni pregled …</p>{:then {default:FinanceWorkspace}}<FinanceWorkspace meterId={result.meter.id} from={result.from} to={result.to} active={workspace==='finance'} onConfirmed={input=>confirmedFinance=input} />{:catch}<p role="alert">Finančnega pregleda ni mogoče naložiti.</p>{/await}</section>{/if}
  {#if workspace==='data'}
  <section class="panel" id="readings" aria-labelledby="period-table-title">
   <h2 id="period-table-title">Podatki po časovnih skupinah</h2>
   <DetailTrigger priority={periodCoverage.needsAttention?'attention':'standard'} controlId="period-quality-dialog" onclick={() => qualityOpen = true}>
    {periodCoverage.hasMissing?'Preveri manjkajoče meritve':'Pregled kakovosti'}
   </DetailTrigger>
   <p class="hint">Na manjšem zaslonu lahko tabelo pomaknete levo ali desno.</p><div class="scroll" role="region" aria-label="Tabela povzetkov po skupinah"><table><thead><tr><th>Obdobje</th><th>Odjem (kWh)</th><th>Oddaja (kWh)</th><th>Razlika (kWh)</th>{#if pro}<th>Povprečna moč (kW)</th><th>Najvišja moč (kW)</th>{/if}<th>Pokritost odjema / oddaje</th></tr></thead><tbody>
    {#each rows??[] as bucket (bucket.startUtc)}
     {@const i=bucket.series.find(s=>s.quantity==='energy'&&s.direction==='import')!.analysis}
     {@const e=bucket.series.find(s=>s.quantity==='energy'&&s.direction==='export')!.analysis}
     <tr><th scope="row">{bucket.label}{#if bucket.calendarPartial}<small>Del meseca</small>{/if}{#if bucket.series.some(s=>s.analysis.coverage.annotatedIntervals>0)}<small>Prisotne oznake kakovosti</small>{/if}</th><td title={i.available.energyKwh??''}>{metricLabel(i.available.energyKwh)}</td><td title={e.available.energyKwh??''}>{metricLabel(e.available.energyKwh)}</td><td title={bucket.energyBalance.available.netImportKwh??''}>{metricLabel(bucket.energyBalance.available.netImportKwh)}<small>Meritve v obeh smereh: {bucket.energyBalance.matchedIntervals} / {bucket.energyBalance.expectedIntervals}</small></td>{#if pro}<td>{metricLabel(i.available.averagePowerKw)}</td><td>{metricLabel(i.available.maximumPowerKw)}</td>{/if}<td>{i.coverage.usableIntervals}/{i.coverage.expectedIntervals}<br />{e.coverage.usableIntervals}/{e.coverage.expectedIntervals}</td></tr>
    {/each}
   </tbody></table></div>
   {#if result.buckets.length>12}<Button variant="ghost" onclick={()=>allRows=!allRows}>{allRows?'Prikaži manj':`Prikaži vseh ${result.buckets.length} skupin`}</Button>{/if}
  </section>
  {/if}
  {#if pro&&workspace==='comparison'}<section class="panel" aria-labelledby="compare-title">
   <h2 id="compare-title">Primerjava dveh obdobij</h2>
   <p class="hint">Izbrano obdobje {result.from}–{result.to} lahko primerjate z drugim obdobjem. Privzeto je izbrano predhodno obdobje z enakim številom koledarskih dni.</p>
   <form class="filters" onsubmit={e=>{e.preventDefault();void compare();}}>
    <label>Primerjava od<input type="date" min="1000-01-01" max="9999-12-30" required bind:value={previousFrom} /></label><label>Primerjava do vključno<input type="date" min={previousFrom||'1000-01-01'} max="9999-12-30" required bind:value={previousTo} /></label><Button type="submit" disabled={comparing}>Primerjaj</Button>
   </form>
   <div aria-live="polite">{#if comparing}<p class="hint">Računam primerjavo …</p>{:else if comparisonError}<p class="note" role="alert">{comparisonError}</p>{/if}</div>
   {#if comparison}
    <p class="hint">Primerjalno obdobje: {comparison.previousFrom}–{comparison.previousTo}.{#if previousFrom!==comparison.previousFrom||previousTo!==comparison.previousTo} Za primerjavo na novo izbranih datumov izberite »Primerjaj«.{/if}</p>
    {#if !comparison.sameDuration}<p class="note">Obdobji se razlikujeta po trajanju. Na razliko lahko vpliva tudi premik ure. Pri izračunu uporabimo vrednosti za celotno trajanje vsakega obdobja.</p>{/if}
    <div class="scroll" role="region" aria-label="Tabela primerjave obdobij"><table><thead><tr><th>Kazalnik</th><th>Izbrano</th><th>Primerjalno</th><th>Razlika</th><th>Sprememba</th><th>Zanesljivost</th></tr></thead><tbody>{#each comparison.metrics as m}<tr><th scope="row">{names[m.key]}<small>{m.unit}</small></th><td>{metricLabel(m.current)}</td><td>{metricLabel(m.previous)}</td><td>{metricLabel(m.change?.difference)}</td><td>{m.change?.percentChange!=null?`${metricLabel(m.change.percentChange,2)} %`:'—'}{#if m.change?.percentUnavailableReason}<small>Osnova je nič ali negativna</small>{/if}</td><td>{m.currentComplete&&m.previousComplete?'Popolna pokritost':'Delni ali manjkajoči podatki'}{#if m.hasAnnotations}<small>Prisotne oznake kakovosti</small>{/if}</td></tr>{/each}</tbody></table></div>
    <p class="hint">Od vrednosti v izbranem obdobju odštejemo vrednost v primerjalnem obdobju. Odstotno spremembo prikažemo le, če je primerjalna vrednost večja od nič. Razlike izračuna strežnik v Rustu z decimalno natančnostjo. Za oceno finančnega prihranka bi poleg spremembe odjema potrebovali tudi cene.</p>
   {/if}
  </section>{/if}
  {#if workspace!=='analyses' && workspace!=='overview'}{@render periodInsights(result)}{/if}
  {#if workspace!=='overview'}
   <ReportDialog id="period-reports" {availability} from={result.from} to={result.to} {pro} financeInput={confirmedFinance} featured={workspace==='data' && !periodCoverage.needsAttention} />
  {/if}
  <DetailDialog class="quality-panel" id="period-quality" bind:open={qualityOpen} title="Pokritost in kakovost podatkov" wide>{#if qualityOpen}<div class="quality-content">{#await qualityModule()}<p>Pripravljam pregled kakovosti …</p>{:then {default:MeasurementQuality}}<MeasurementQuality meterId={result.meter.id} from={result.from} to={result.to} {availability} {pro}/>{:catch}<p role="alert">Pregleda kakovosti ni mogoče naložiti. Osvežite stran.</p>{/await}</div>{/if}</DetailDialog>
  <DetailDialog class="quality-panel" id="period-night" bind:open={nightOpen} title="Nočni odjem in osnovna obremenitev" wide>{#if nightOpen}<div class="quality-content">{#await nightModule()}<p>Pripravljam nočni pregled …</p>{:then {default:NightOverview}}<NightOverview meterId={result.meter.id} from={result.from} to={result.to}/>{:catch}<p role="alert">Nočnega pregleda ni mogoče naložiti. Osvežite stran.</p>{/await}</div>{/if}</DetailDialog>
  {#if workspace!=='analyses'}<DetailDialog class="quality-panel" id="period-patterns" bind:open={patternsOpen} title="Primerjava s preteklimi meritvami" wide>{#if patternsOpen}<div class="quality-content">{#await patternsModule()}<p>Pripravljam primerjavo …</p>{:then {default:HistoricalPatterns}}<HistoricalPatterns meterId={result.meter.id} from={result.from} to={result.to}/>{:catch}<p role="alert">Primerjave ni mogoče naložiti. Osvežite stran.</p>{/await}</div>{/if}</DetailDialog>{/if}
  {#if workspace!=='analyses'}<DetailDialog class="quality-panel" id="period-load" bind:open={durationOpen} title="Konice in trajanje obremenitve" wide>{#if durationOpen}<div class="quality-content">{#await durationModule()}<p>Pripravljam pregled obremenitev …</p>{:then {default:DurationOverview}}<DurationOverview meterId={result.meter.id} from={result.from} to={result.to} {pro}/>{:catch}<p role="alert">Pregleda obremenitev ni mogoče naložiti. Osvežite stran.</p>{/await}</div>{/if}</DetailDialog>{/if}

 {/if}
</section>
<style>
 .period-actions :global(.report-entry) { margin-bottom: 12px; }
 .period-actions :global(.quality-panel) { margin-top: 12px; }
 .overview{min-width:0}.period-context{display:flex;align-items:center;justify-content:space-between;gap:20px;margin-top:28px}.context-label{font-size:15px;color:var(--muted-foreground)}.period-title{font-size:20px;font-weight:550;line-height:1.6;margin-top:8px;font-variant-numeric:tabular-nums}.period-context :global(button){min-height:48px;white-space:normal;height:auto}
 .filter-panel{padding:24px 0;margin-top:16px}.filter-panel[hidden]{display:none}.presets,.filters,.tabs{display:flex;gap:12px;flex-wrap:wrap;align-items:end}.presets{margin-bottom:20px}.presets :global(button){min-height:44px;white-space:normal;height:auto;text-align:left}.filters :global(button){min-height:48px}.filters label{display:grid;gap:8px;font-size:16px;color:var(--muted-foreground);min-width:0}input,select{min-height:48px;background:var(--background);color:var(--foreground);border:1px solid var(--field-border);border-radius:3px;padding:10px 12px;max-width:100%;min-width:0}.hint{font-size:16px;line-height:1.8;color:var(--muted-foreground);margin:16px 0}.note{border-left:3px solid var(--text-accent);background:var(--secondary);padding:16px 20px;font-size:16px;line-height:1.8;margin:24px 0}
 .workspace-nav{display:flex;gap:16px;flex-wrap:wrap;margin:28px 0}.workspace-nav button{padding:12px 0;min-height:48px;color:var(--muted-foreground);border-bottom:2px solid transparent;cursor:pointer;font-size:16px}.workspace-nav button.chosen{color:var(--foreground);border-color:var(--text-accent);font-weight:550}.secondary-summary{display:grid;gap:16px;max-width:850px;margin-bottom:40px}.secondary-summary>div{display:flex;justify-content:space-between;gap:20px;font-size:16px;line-height:1.7}.secondary-summary dt{color:var(--muted-foreground)}.secondary-summary dd{font-variant-numeric:tabular-nums}
 .panel{margin:40px 0 48px;padding:0;min-width:0;border:0;border-radius:0;box-shadow:none;background:transparent}.panel[hidden]{display:none}h2{font-size:22px;font-weight:550;line-height:1.5;margin-bottom:20px}.tabs{gap:8px 20px}.tabs button{padding:10px 0;min-height:44px;border-bottom:2px solid transparent;font-size:16px;color:var(--muted-foreground);cursor:pointer}.tabs .chosen{color:var(--foreground);border-color:var(--text-accent)}.panel>.tabs{margin-bottom:24px}.analysis-content{margin-top:32px}:global(.calculation-help){margin-top:24px}:global(.calculation-help) .hint{max-width:850px}
 .scroll{overflow-x:auto;max-width:100%}table{width:100%;border-collapse:collapse;font-size:16px;font-variant-numeric:tabular-nums}th,td{text-align:right;white-space:nowrap;padding:16px 14px;border-bottom:1px solid var(--border)}th{font-weight:500}th:first-child{text-align:left}td small,th small{display:block;font-size:14px;color:var(--muted-foreground);font-weight:400;white-space:normal}thead{color:var(--muted-foreground)}:global(.quality-panel){margin:32px 0;min-width:0}.quality-content{padding:8px 0 24px;min-width:0}
 @media(min-width:851px){.workspace-nav.external-navigation{display:none}}@media(max-width:600px){.period-context{align-items:flex-start;flex-wrap:wrap;gap:16px}.period-title{font-size:18px}.filters{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:16px 12px}.filters :global(button){grid-column:1/-1}.presets{gap:10px}.workspace-nav{gap:8px 18px}.workspace-nav button{font-size:15px}.secondary-summary>div{flex-wrap:wrap;gap:6px}}
@media(max-width:480px){.filters{grid-template-columns:minmax(0,1fr)}.filters input,.filters select{width:100%}}
</style>
