<script lang="ts">
 import { untrack, tick } from 'svelte';
 import { Button } from '#lib/components/ui/button/index.js';
 import { getPeriodAnalytics, getPeriodComparison } from '#lib/api/client.js';
 import { metricLabel } from '#lib/charts/daily.js';
 import type { MeterAvailability, PeriodAnalytics, AnalyticsResolution, PeriodComparison } from '#lib/types/energy.js';
 let { availability, pro=false, dataRequest=0, requestedSection='overview', onSectionChange, externalNavigation=false }: {availability:MeterAvailability;pro?:boolean;dataRequest?:number;requestedSection?:string;onSectionChange?:(key:string)=>void;externalNavigation?:boolean}=$props();
 const financeModule=()=>import('./finance-workspace.svelte');
 const seasonsModule=()=>import('./seasonal-overview.svelte');
 const durationModule=()=>import('./duration-curve.svelte');
 const profileModule=()=>import('./day-profile.svelte');
 const heatmapModule=()=>import('./energy-heatmap.svelte');
 let filtersOpen=$state(false);
 let workspace=$state('overview'),analysis=$state('heatmap'),financeVisited=$state(false);
 function selectWorkspace(key:string){workspace=key;if(key==='finance')financeVisited=true;onSectionChange?.(key);}
 $effect(()=>{const key=pro&&['analyses','finance','comparison'].includes(requestedSection)?requestedSection:requestedSection==='data'?'data':'overview';workspace=key;if(key==='finance')financeVisited=true;});
 $effect(()=>{if(dataRequest>0)workspace='data';});
 $effect(()=>{if(!pro&&!['overview','data'].includes(workspace))workspace='overview';});
 const qualityModule=()=>import('./measurement-quality.svelte');
 let qualityOpen=$state(false);
 async function openQuality(){qualityOpen=true;await tick();document.querySelector<HTMLElement>('#period-quality>summary')?.focus();document.getElementById('period-quality')?.scrollIntoView({block:'start'});}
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
 let dirty=$derived(result && (from!==result.from||to!==result.to||resolution!==result.resolution));
 let partial=$derived(result?.summary.series.some(s=>s.analysis.coverage.status!=='complete'));
 let annotated=$derived(result?.summary.series.some(s=>s.analysis.coverage.annotatedIntervals>0));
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
  controller?.abort();comparisonController?.abort();comparison=null;comparisonError='';comparing=false;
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
 {#if dirty}<p class="note" role="status">Izbira je spremenjena. Klikni »Prikaži obdobje«, da posodobiš rezultate.</p>{/if}
 <div aria-live="polite">{#if loading}<p class="note">Nalagam povzetke obdobja …</p>{:else if error}<p class="note" role="alert">{error} Poskusi krajše obdobje ali večje združevanje.</p>{/if}</div>
 {#if result}
  <nav class="workspace-nav" class:external-navigation={externalNavigation} aria-label="Vsebina obdobja">{#each [{key:'overview',label:'Pregled'},{key:'analyses',label:'Analize'},{key:'finance',label:'Finance'},{key:'data',label:'Podatki'},{key:'comparison',label:'Primerjava'}].filter(t=>pro||['overview','data'].includes(t.key)) as tab}<button class:chosen={workspace===tab.key} aria-pressed={workspace===tab.key} onclick={()=>selectWorkspace(tab.key)}>{tab.label}</button>{/each}</nav>
  {#if workspace==='overview'}
  <div class="metrics" aria-label="Povzetek obdobja">
   {#each [{label:'Skupni odjem',value:imported?.available.energyKwh,unit:'kWh'},{label:'Skupna oddaja',value:exported?.available.energyKwh,unit:'kWh'},{label:'Neto odjem',value:result.summary.energyBalance.available.netImportKwh,unit:'kWh'}] as metric}
    <div><span>{metric.label}</span><strong title={metric.value??''}>{metricLabel(metric.value)}<small>{metric.unit}</small></strong></div>
   {/each}
  </div>
  <div class="secondary-summary"><span>Pokritost odjema <strong>{metricLabel(imported?.coverage.usablePercent,2)} %</strong></span><Button variant="ghost" size="sm" onclick={()=>void openQuality()}>Pregled kakovosti</Button>{#if pro}<span>Povprečna moč <strong>{metricLabel(imported?.available.averagePowerKw)} kW</strong></span><span>Najvišja 15-min moč <strong>{metricLabel(imported?.available.maximumPowerKw)} kW</strong></span>{/if}</div>
  {#if partial||annotated}<p class="note">{#if partial}Obdobje vsebuje manjkajoče ali neuporabne intervale. Seštevki veljajo za razpoložljive meritve. {/if}{#if annotated}Vključene so tudi označene meritve; pomen oznak še ni potrjen.{/if}</p>{/if}
  <section class="panel" aria-labelledby="period-chart-title">
   <h2 id="period-chart-title">{mode==='energy'?'Odjem in oddaja':mode==='power'?'Moč odjema':'Neto odjem'} skozi obdobje</h2>
   <div class="tabs" role="group" aria-label="Vsebina grafa">{#each [{key:'energy',label:'Energija · kWh'},{key:'power',label:'Moč · kW'},{key:'net',label:'Neto · kWh'}].filter(t=>pro||t.key!=='power') as tab}<button class:chosen={mode===tab.key} aria-pressed={mode===tab.key} onclick={()=>mode=tab.key as typeof mode}>{tab.label}</button>{/each}</div>
   {#await chartModule()}<p>Pripravljam graf …</p>{:then {default:PeriodChart}}<PeriodChart {result} {mode} />{:catch}<p role="alert">Grafa ni mogoče naložiti. Rezultati so na voljo v tabeli.</p>{/await}
   <p class="hint">Svetlejši stolpci pomenijo nepopolno pokritost. Vrzeli so manjkajoči podatki.</p>
   <details class="calculation-help"><summary>Kako berem te podatke?</summary>  <p class="hint">Prikaz povzetkov je zaokrožen na največ tri decimalna mesta. Neto odjem = prevzeta − oddana energija na skupnih uporabnih intervalih. Pozitivno pomeni presežek odjema, negativno presežek oddaje. To ni celotna poraba objekta ali finančni rezultat. {#if pro}Povprečna moč upošteva dejansko pokrito trajanje.{/if}</p></details>
  </section>
  {/if}
  {#if pro&&workspace==='analyses'}
   <section class="panel"><h2>Podrobne analize</h2><p class="hint">Izberi en prikaz. Vsaka analiza se naloži, ko jo odpreš.</p>
   <div class="tabs" role="group" aria-label="Vrsta analize">{#each [{key:'heatmap',label:'Toplotni zemljevid'},{key:'profile',label:'Dnevni profil'},{key:'duration',label:'Trajanje moči'},{key:'seasons',label:'Letni časi'}] as tab}<button class:chosen={analysis===tab.key} aria-pressed={analysis===tab.key} onclick={()=>analysis=tab.key}>{tab.label}</button>{/each}</div>
   <div class="analysis-content">{#if analysis==='heatmap'}{#await heatmapModule()}<p>Nalagam …</p>{:then {default:Component}}<Component meterId={result.meter.id} from={result.from} to={result.to} />{:catch}<p role="alert">Prikaza ni mogoče naložiti.</p>{/await}
   {:else if analysis==='profile'}{#await profileModule()}<p>Nalagam …</p>{:then {default:Component}}<Component meterId={result.meter.id} from={result.from} to={result.to} />{:catch}<p role="alert">Prikaza ni mogoče naložiti.</p>{/await}
   {:else if analysis==='duration'}{#await durationModule()}<p>Nalagam …</p>{:then {default:Component}}<Component meterId={result.meter.id} from={result.from} to={result.to} />{:catch}<p role="alert">Prikaza ni mogoče naložiti.</p>{/await}
   {:else}{#await seasonsModule()}<p>Nalagam …</p>{:then {default:Component}}<Component meterId={result.meter.id} from={result.from} to={result.to} />{:catch}<p role="alert">Prikaza ni mogoče naložiti.</p>{/await}{/if}</div></section>
  {/if}
  {#if pro&&financeVisited}<section class="panel" hidden={workspace!=='finance'} aria-label="Finančni pregled">{#await financeModule()}<p>Pripravljam finančni pregled …</p>{:then {default:FinanceWorkspace}}<FinanceWorkspace meterId={result.meter.id} from={result.from} to={result.to} active={workspace==='finance'} />{:catch}<p role="alert">Finančnega pregleda ni mogoče naložiti.</p>{/await}</section>{/if}
  {#if workspace==='data'}
  <section class="panel" id="readings" aria-labelledby="period-table-title">
   <h2 id="period-table-title">Podatki po časovnih skupinah</h2><Button variant="outline" onclick={()=>void openQuality()}>Pregled kakovosti</Button>
   <p class="hint">Na manjšem zaslonu lahko tabelo pomakneš vodoravno.</p><div class="scroll" role="region" aria-label="Tabela povzetkov po skupinah"><table><thead><tr><th>Obdobje</th><th>Odjem (kWh)</th><th>Oddaja (kWh)</th><th>Neto (kWh)</th>{#if pro}<th>Povprečna moč (kW)</th><th>Najvišja moč (kW)</th>{/if}<th>Pokritost odjema / oddaje</th></tr></thead><tbody>
    {#each rows??[] as bucket (bucket.startUtc)}
     {@const i=bucket.series.find(s=>s.quantity==='energy'&&s.direction==='import')!.analysis}
     {@const e=bucket.series.find(s=>s.quantity==='energy'&&s.direction==='export')!.analysis}
     <tr><th scope="row">{bucket.label}{#if bucket.calendarPartial}<small>Del meseca</small>{/if}{#if bucket.series.some(s=>s.analysis.coverage.annotatedIntervals>0)}<small>Prisotne oznake kakovosti</small>{/if}</th><td title={i.available.energyKwh??''}>{metricLabel(i.available.energyKwh)}</td><td title={e.available.energyKwh??''}>{metricLabel(e.available.energyKwh)}</td><td title={bucket.energyBalance.available.netImportKwh??''}>{metricLabel(bucket.energyBalance.available.netImportKwh)}<small>{bucket.energyBalance.matchedIntervals}/{bucket.energyBalance.expectedIntervals} skupnih</small></td>{#if pro}<td>{metricLabel(i.available.averagePowerKw)}</td><td>{metricLabel(i.available.maximumPowerKw)}</td>{/if}<td>{i.coverage.usableIntervals}/{i.coverage.expectedIntervals}<br />{e.coverage.usableIntervals}/{e.coverage.expectedIntervals}</td></tr>
    {/each}
   </tbody></table></div>
   {#if result.buckets.length>12}<Button variant="ghost" onclick={()=>allRows=!allRows}>{allRows?'Prikaži manj':`Prikaži vseh ${result.buckets.length} skupin`}</Button>{/if}
  </section>
  {/if}
  {#if pro&&workspace==='comparison'}<section class="panel" aria-labelledby="compare-title">
   <h2 id="compare-title">Primerjava dveh obdobij</h2>
   <p class="hint">Izbrano obdobje {result.from}–{result.to} primerjaj z drugim obdobjem. Privzeto je izbrano predhodno obdobje z enakim številom koledarskih dni.</p>
   <form class="filters" onsubmit={e=>{e.preventDefault();void compare();}}>
    <label>Primerjava od<input type="date" min="1000-01-01" max="9999-12-30" required bind:value={previousFrom} /></label><label>Primerjava do vključno<input type="date" min={previousFrom||'1000-01-01'} max="9999-12-30" required bind:value={previousTo} /></label><Button type="submit" disabled={comparing}>Primerjaj</Button>
   </form>
   <div aria-live="polite">{#if comparing}<p class="hint">Računam primerjavo …</p>{:else if comparisonError}<p class="note" role="alert">{comparisonError}</p>{/if}</div>
   {#if comparison}
    <p class="hint">Primerjava z {comparison.previousFrom}–{comparison.previousTo}.{#if previousFrom!==comparison.previousFrom||previousTo!==comparison.previousTo} Izbira se je spremenila; za nove rezultate klikni »Primerjaj«.{/if}</p>
    {#if !comparison.sameDuration}<p class="note">Obdobji imata različno dejansko trajanje (tudi zaradi premika ure). Razlika je neposredna in ni preračunana na enako trajanje.</p>{/if}
    <div class="scroll" role="region" aria-label="Tabela primerjave obdobij"><table><thead><tr><th>Kazalnik</th><th>Izbrano</th><th>Primerjalno</th><th>Razlika</th><th>Sprememba</th><th>Zanesljivost</th></tr></thead><tbody>{#each comparison.metrics as m}<tr><th scope="row">{names[m.key]}<small>{m.unit}</small></th><td>{metricLabel(m.current)}</td><td>{metricLabel(m.previous)}</td><td>{metricLabel(m.change?.difference)}</td><td>{m.change?.percentChange!=null?`${metricLabel(m.change.percentChange,2)} %`:'—'}{#if m.change?.percentUnavailableReason}<small>Osnova je nič ali negativna</small>{/if}</td><td>{m.currentComplete&&m.previousComplete?'Popolna pokritost':'Delni ali manjkajoči podatki'}{#if m.hasAnnotations}<small>Prisotne oznake kakovosti</small>{/if}</td></tr>{/each}</tbody></table></div>
    <p class="hint">Razlika = izbrano − primerjalno. Manjši odjem sam po sebi še ne pomeni finančnega prihranka. Odstotka pri ničelni ali negativni primerjalni osnovi ne prikazujemo. Izračune razlik opravi Rust z decimalno natančnostjo.</p>
   {/if}
  </section>{/if}
  <details class="quality-panel" id="period-quality" bind:open={qualityOpen}><summary>Pokritost in kakovost podatkov</summary>{#if qualityOpen}<div class="quality-content">{#await qualityModule()}<p>Pripravljam pregled kakovosti …</p>{:then {default:MeasurementQuality}}<MeasurementQuality meterId={result.meter.id} from={result.from} to={result.to} {availability} {pro}/>{:catch}<p role="alert">Pregleda kakovosti ni mogoče naložiti. Osvežite stran.</p>{/await}</div>{/if}</details>

 {/if}
</section>
<style>
 .workspace-nav{display:flex;gap:8px;flex-wrap:wrap;border-bottom:1px solid var(--border);margin:24px 0}.workspace-nav button{padding:14px 18px;min-height:48px;color:var(--muted-foreground);border-bottom:2px solid transparent;cursor:pointer;font-size:14px}.workspace-nav button.chosen{color:var(--foreground);border-color:var(--text-accent)}.analysis-content{margin-top:28px}.panel[hidden]{display:none}

 .overview{min-width:0}.presets,.filters,.tabs{display:flex;gap:12px;flex-wrap:wrap;align-items:end}.presets{margin-bottom:20px}.presets :global(button){min-height:40px}.filters :global(button){min-height:44px}.filters label{display:grid;gap:7px;font-size:13px;color:var(--muted-foreground)}input,select{min-height:44px;background:var(--background);color:var(--foreground);border:1px solid var(--border);border-radius:var(--radius);padding:8px 12px;max-width:100%;min-width:0}.hint{font-size:13px;line-height:1.7;color:var(--muted-foreground);margin:14px 0}.note{border-left:3px solid var(--text-accent);background:var(--secondary);padding:14px 18px;font-size:13px;line-height:1.7;margin:20px 0}.period-title{font-size:16px;margin:28px 0 8px}.metrics{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:28px;margin:28px 0 12px}.metrics>div{padding:12px 0;min-width:0}.metrics span{font-size:12px;color:var(--muted-foreground)}.metrics strong{display:block;font-size:clamp(20px,2.1vw,30px);font-weight:550;overflow-wrap:anywhere;font-variant-numeric:tabular-nums}.metrics small{display:block;font-size:13px;color:var(--muted-foreground);font-weight:400}.panel{margin:28px 0;padding:24px;border:1px solid var(--border);border-radius:6px;min-width:0}h2{font-size:17px;font-weight:550;margin-bottom:16px}.tabs{gap:4px}.tabs button{padding:10px 14px;min-height:44px;border-bottom:2px solid transparent;font-size:13px;color:var(--muted-foreground);cursor:pointer}.tabs .chosen{color:var(--foreground);border-color:var(--text-accent)}.scroll{overflow-x:auto;max-width:100%}table{width:100%;border-collapse:collapse;font-size:13px;font-variant-numeric:tabular-nums}th,td{text-align:right;white-space:nowrap;padding:14px 12px;border-bottom:1px solid var(--border)}th{font-weight:500}th:first-child{text-align:left}td small,th small{display:block;font-size:11px;color:var(--muted-foreground);font-weight:400;white-space:normal}thead{color:var(--muted-foreground)}@media(max-width:600px){.metrics{grid-template-columns:repeat(2,minmax(0,1fr))}.filters{display:grid;grid-template-columns:repeat(2,minmax(0,1fr))}.filters label{min-width:0}.filters :global(button){grid-column:1/-1}.presets :global(button){white-space:normal;text-align:left;height:auto;min-height:40px}.tabs button{padding-inline:9px}}

 .period-context{display:flex;align-items:center;justify-content:space-between;gap:20px;margin-top:24px}.context-label{font-size:12px;color:var(--muted-foreground)}.period-context .period-title{font-size:18px;margin:6px 0 0;font-weight:550;font-variant-numeric:tabular-nums}.filter-panel{border:1px solid var(--border);border-radius:6px;padding:24px;margin-top:20px}.filter-panel[hidden]{display:none}.secondary-summary{display:flex;gap:12px 28px;flex-wrap:wrap;font-size:12px;line-height:1.8;color:var(--muted-foreground);padding-bottom:22px}.secondary-summary strong{font-weight:500;color:var(--foreground);margin-left:7px;white-space:nowrap}.workspace-nav{gap:4px;padding:4px;background:color-mix(in srgb,var(--border) 20%,var(--background));border:0;border-radius:6px;margin-block:24px}.workspace-nav button{flex:1;padding:12px 10px;border:0;border-radius:4px}.workspace-nav button.chosen{background:var(--background);box-shadow:0 1px 3px color-mix(in srgb,var(--foreground) 12%,transparent);font-weight:550}.calculation-help{border-top:1px solid var(--border);margin-top:20px}.calculation-help summary{cursor:pointer;min-height:44px;padding-top:14px;font-size:13px;color:var(--text-accent)}.calculation-help .hint{max-width:760px}.panel>.tabs{margin-bottom:20px}.panel[hidden]{display:none}
 @media(max-width:600px){.period-context{align-items:flex-start;flex-wrap:wrap;gap:14px}.period-context .period-title{font-size:16px}.filter-panel{padding:18px}.panel{padding:20px 14px}.workspace-nav{gap:4px;display:grid;grid-template-columns:repeat(3,minmax(0,1fr))}.workspace-nav button{font-size:13px;padding:10px 6px}.metrics{gap:18px}.metrics strong{font-size:25px}.secondary-summary{display:grid;gap:8px}.secondary-summary>span{display:flex;justify-content:space-between;gap:12px}.presets{gap:8px}}


 .period-context :global(button){min-height:44px}
 @media(max-width:600px){.metrics>div:last-child{grid-column:1/-1}}
@media(min-width:851px){.workspace-nav.external-navigation{display:none}}
.quality-panel{margin:28px 0;border:1px solid var(--border);border-radius:6px;min-width:0}.quality-panel>summary{cursor:pointer;min-height:48px;padding:20px;font-size:15px;font-weight:550}.quality-content{padding:0 24px 24px;min-width:0}.secondary-summary :global(button){min-height:44px;padding-inline:0;color:var(--text-accent)}@media(max-width:600px){.quality-content{padding:0 14px 20px}}
</style>
