<script lang="ts">
 import {tick} from 'svelte';
 import {getInsights} from '#lib/api/client.js';
 import {insightDefinitions,insightFacts,insightSources} from '#lib/insights.js';
 import {calendarLabel} from '#lib/charts/overview.js';
 import {heatmapWindow,shiftDate} from '#lib/charts/heatmap.js';
 import {decimalLabel,metricLabel} from '#lib/charts/daily.js';
 import {Button} from '#lib/components/ui/button/index.js';
 import type {InsightFinding,InsightsReport,MeterAvailability} from '#lib/types/energy.js';
 const uid=$props.id();
 let {availability,from,to,pro=false}:{availability:MeterAvailability;from:string;to:string;pro?:boolean}=$props();
 let anchor=$state(''),threshold=$state('5'),start=$state(22),end=$state(6),applied=$state({threshold:'5',start:22,end:6}),retry=$state(0);
 let result=$state.raw<InsightsReport|null>(null),loading=$state(false),error=$state(''),all=$state(false);
 let dialog:HTMLDialogElement,review=$state<InsightFinding|null>(null);
 let window=$derived(heatmapWindow(from,to,anchor||to));
 let visible=$derived(all?result?.findings:result?.findings.slice(0,3));
 let dirty=$derived(threshold.replace(',','.')!==applied.threshold||start!==applied.start||end!==applied.end);
 const sourceModules={quality:()=>import('./measurement-quality.svelte'),night:()=>import('./night-overview.svelte'),patterns:()=>import('./historical-patterns.svelte'),load:()=>import('./duration-curve.svelte')};
 const localDay=(value:string)=>new Intl.DateTimeFormat('sv-SE',{timeZone:'Europe/Ljubljana',year:'numeric',month:'2-digit',day:'2-digit'}).format(new Date(value));
 const fullTime=(value:string)=>new Intl.DateTimeFormat('sl-SI',{timeZone:'Europe/Ljubljana',year:'numeric',month:'numeric',day:'numeric',hour:'2-digit',minute:'2-digit',timeZoneName:'shortOffset',hourCycle:'h23'}).format(new Date(value));
 function primary(f:InsightFinding){
  if(f.priority==='data')return f.evidence.filter(v=>Number(v.value)>0);
  const keys=f.kind==='historicalWithinRange'?['comparableHours']:f.kind==='historyUnavailable'?['insufficientHistoryHours','incompleteHours']:f.kind.startsWith('persistent')?['runDays','affectedHours']:f.kind==='thresholdDuration'?['aboveDurationHours','thresholdKw']:f.kind==='historicalDeviation'?['aboveHours','belowHours']:f.kind==='nightBaseline'?['baselineKw','eligibleNights']:f.evidence.slice(0,2).map(v=>v.key);
  return f.evidence.filter(v=>keys.includes(v.key));
 }
 const value=(key:string,v:string)=>key==='thresholdKw'?decimalLabel(v):metricLabel(v,key.endsWith('Percent')?2:3);
 function closeReview(){dialog?.close();review=null;}
 async function openReview(f:InsightFinding){review=f;await tick();dialog.showModal();}
 $effect(()=>{
  const id=availability.meter.id,a=window.from,b=window.to,settings=applied;void retry;
  closeReview();result=null;loading=true;error='';all=false;
  const abort=new AbortController();
  void getInsights(id,a,b,settings.threshold,settings.start,settings.end,fetch,abort.signal).then(data=>{if(!abort.signal.aborted)result=data;}).catch((e:unknown)=>{if(!abort.signal.aborted)error=e instanceof Error?e.message:'Ugotovitev ni mogoče pripraviti.';}).finally(()=>{if(!abort.signal.aborted)loading=false;});
  return()=>{abort.abort();dialog?.close();};
 });
</script>
<div class="energy-insights">
 <p class="scope">Ugotovitve za {calendarLabel(window.from)}{#if window.to!==window.from}–{calendarLabel(window.to)}{/if}.{#if window.from!==from||window.to!==to}{' '}To je največ 31-dnevni del glavnega obdobja {from}–{to}.{/if} Podatki so zgodovinski; to niso opozorila v živo.</p>
 {#if from!==to}<div class="paging"><Button variant="outline" disabled={loading||window.from<=from} onclick={()=>anchor=shiftDate(window.from,-1)}>Prejšnji dnevi</Button><Button variant="outline" disabled={loading||window.to>=to} onclick={()=>anchor=shiftDate(window.to,31)}>Naslednji dnevi</Button></div>{/if}
 <details class="settings"><summary>Nastavitve teh ugotovitev</summary><form onsubmit={e=>{e.preventDefault();applied={threshold:threshold.replace(',','.'),start,end};retry++;}}><label>Analitični prag za ugotovitve (kW)<input type="text" inputmode="decimal" required pattern={'[0-9]{1,22}([.,][0-9]{1,20})?'} bind:value={threshold}/></label><label><span id={`${uid}-insight-start`}>Nočno okno od</span><select aria-labelledby={`${uid}-insight-start`} bind:value={start}>{#each Array.from({length:24},(_,i)=>i) as h}<option value={h}>{String(h).padStart(2,'0')}:00</option>{/each}</select></label><label><span id={`${uid}-insight-end`}>Nočno okno do</span><select aria-labelledby={`${uid}-insight-end`} bind:value={end}>{#each Array.from({length:24},(_,i)=>i) as h}<option value={h}>{String(h).padStart(2,'0')}:00</option>{/each}</select></label><Button type="submit" disabled={loading||start===end}>Posodobi ugotovitve</Button></form><p class="hint">Privzeti primer je 5 kW in nočno okno 22:00–06:00. To so nastavitve analize, ne dogovorjena moč ali podatki o vaših navadah. Odprta podrobnost uporabi iste potrjene nastavitve.</p>{#if start===end}<p role="alert" class="hint">Začetek in konec nočnega okna morata biti različna.</p>{/if}</details>
 {#if dirty}<p class="hint">Nastavitve so spremenjene. Za nov rezultat izberite »Posodobi ugotovitve«.</p>{/if}
 <div aria-live="polite">{#if loading}<p class="notice">Pripravljam ugotovitve iz vaših meritev …</p>{:else if error}<div class="notice" role="alert"><p>{error}</p><Button variant="outline" onclick={()=>retry++}>Poskusi znova</Button></div>{/if}</div>
 {#if result}
  <p class="hint">Potrjeni prag: <strong>{decimalLabel(result.thresholdKw)} kW</strong> · nočno okno <strong>{String(result.startHour).padStart(2,'0')}:00–{String(result.endHour).padStart(2,'0')}:00</strong>. Vsaka ugotovitev vključuje podlago in naslednji korak.</p>
  <div class="findings">{#each visible??[] as f (f.id)}{@const definition=insightDefinitions[f.kind]}{@const coverage=result.series.find(s=>s.direction===f.direction)!.analysis.coverage}
   <article class:data-limitation={f.priority==='data'} data-kind={f.kind} data-direction={f.direction}>
    <p class="category">{f.priority==='data'?'Najprej podatki':f.priority==='review'?'Za pregled':'Pojasnilo'} · {f.direction==='import'?'Prevzem iz omrežja':'Oddaja v omrežje'}</p><h3>{definition.title}</h3>
    <dl class="primary">{#each primary(f) as fact}<div><dt>{insightFacts[fact.key][0]}</dt><dd>{value(fact.key,fact.value)} {insightFacts[fact.key][1]}</dd></div>{/each}</dl>
    {#if f.focus}<p class="focus">{f.kind==='thresholdDuration'?'Najdaljše opaženo zaporedje':f.kind.startsWith('persistent')?'Označeni niz dni':'Interval največje vrednosti'}: {#if f.kind.startsWith('persistent')}{calendarLabel(localDay(f.focus.startUtc))}–{calendarLabel(localDay(new Date(Date.parse(f.focus.endUtc)-1).toISOString()))}{:else}{fullTime(f.focus.startUtc)}–{fullTime(f.focus.endUtc)}{/if}.</p>{/if}
    <p class="action">{definition.action}</p>
    <details class="evidence"><summary>Podlaga in omejitve</summary><p>{definition.explanation}</p><p>Izbor: {calendarLabel(result.from)}–{calendarLabel(result.to)}. Pokritost izbrane smeri: {coverage.usableIntervals}/{coverage.expectedIntervals} uporabnih intervalov ({metricLabel(coverage.usablePercent,2)} %); {coverage.annotatedIntervals} z oznako. To je pokritost celotnega izbora, ne število primerljivih ur ali primernih noči.</p>{#if f.source==='patterns'}<p>Referenca: {calendarLabel(result.referenceFrom)}–{calendarLabel(result.referenceTo)}, iste ure istih dni tedna. Mediana in kvartilni razpon z 1,5 × IQR; razlika mora biti tudi vsaj 0,25 kW in 25 % mediane. Izbrano obdobje ni del svoje osnove.</p>{/if}<dl>{#each f.evidence as fact}<div><dt>{insightFacts[fact.key][0]}</dt><dd title={fact.value}>{value(fact.key,fact.value)} {insightFacts[fact.key][1]}</dd></div>{/each}</dl><p>Iz meritev ne sklepamo na določeno napravo, okvaro ali finančni prihranek. Prevzem ni celotna poraba hiše; oddaja ni celotna proizvodnja elektrarne.</p></details>
    <Button variant="outline" onclick={()=>void openReview(f)}>Odpri: {insightSources[f.source]}</Button>
   </article>
  {/each}</div>
  {#if result.findings.length>3}<Button variant="ghost" onclick={()=>all=!all}>{all?'Prikaži prve 3 ugotovitve':`Prikaži vseh ${result.findings.length} ugotovitev`}</Button>{/if}
  <p class="hint">Razvrščeno po omejitvah podatkov, nato po vzorcih za pregled in dodatnih pojasnilih. Vrstni red ne pomeni višine prihranka ali stopnje nevarnosti. Pojasnilo brez označenega odstopanja ne pomeni, da so vsi podatki popolni ali da je poraba optimalna.</p>
 {/if}
 <dialog bind:this={dialog} onclose={()=>review=null} aria-labelledby={`${uid}-review-title`}>
  {#if review&&result}<div class="review-header"><div><p class="category">Podrobnost ugotovitve · {review.direction==='import'?'Prevzem':'Oddaja'}</p><h2 id={`${uid}-review-title`}>{insightSources[review.source]}</h2><p>{calendarLabel(result.from)}–{calendarLabel(result.to)} · {availability.meter.name}</p></div><Button variant="outline" onclick={closeReview}>Zapri podrobnosti</Button></div>
   <p class="hint">Ta pregled uporablja obdobje in potrjene nastavitve iz ugotovitve. Nastavitve lahko v podrobnosti dodatno raziščete; ugotovitev se spremeni šele po novi potrditvi v njenem obrazcu.</p>
   {#if review.source==='quality'}{#await sourceModules.quality()}<p>Nalagam podlago …</p>{:then {default:Quality}}<Quality meterId={result.meter.id} from={result.from} to={result.to} {availability} {pro} preferredDirection={review.direction}/>{:catch}<p role="alert">Podrobnosti ni mogoče odpreti.</p>{/await}
   {:else if review.source==='night'}{#await sourceModules.night()}<p>Nalagam podlago …</p>{:then {default:Night}}<Night meterId={result.meter.id} from={result.from} to={result.to} initialStartHour={result.startHour} initialEndHour={result.endHour}/>{:catch}<p role="alert">Podrobnosti ni mogoče odpreti.</p>{/await}
   {:else if review.source==='patterns'}{#await sourceModules.patterns()}<p>Nalagam podlago …</p>{:then {default:Patterns}}<Patterns meterId={result.meter.id} from={result.from} to={result.to} initialDirection={review.direction}/>{:catch}<p role="alert">Podrobnosti ni mogoče odpreti.</p>{/await}
   {:else}{#await sourceModules.load()}<p>Nalagam podlago …</p>{:then {default:Load}}<Load meterId={result.meter.id} from={result.from} to={result.to} {pro} initialThreshold={result.thresholdKw} initialDirection={review.direction}/>{:catch}<p role="alert">Podrobnosti ni mogoče odpreti.</p>{/await}{/if}
  {/if}
 </dialog>
</div>
<style>
 .energy-insights{min-width:0}.scope,.hint{font-size:16px;line-height:1.8;color:var(--muted-foreground);margin:16px 0}.hint strong{color:var(--foreground);font-weight:550}.paging{display:flex;gap:12px;flex-wrap:wrap;margin:20px 0}.notice{font-size:16px;line-height:1.8;padding:16px 20px;background:var(--secondary);border-left:3px solid var(--text-accent);margin:20px 0}.notice p{margin-bottom:16px}summary{cursor:pointer;min-height:48px;padding-block:14px;font-size:16px;line-height:1.7}.settings{margin-block:20px}.settings form{display:flex;gap:16px;flex-wrap:wrap;align-items:end;margin:16px 0}label{display:grid;gap:8px;font-size:16px;min-width:0}input,select{font:inherit;min-height:48px;max-width:100%;min-width:0;background:var(--background);color:var(--foreground);border:1px solid var(--field-border);padding:10px 12px;border-radius:3px}input{width:230px}.findings{display:grid;gap:32px;margin:28px 0}article{min-width:0;padding:24px 0}article.data-limitation{padding:20px;background:var(--secondary);border-left:3px solid var(--text-accent)}.category{font-size:15px;line-height:1.7;color:var(--muted-foreground);margin-bottom:10px}h3{font-size:22px;font-weight:550;line-height:1.5;margin:0 0 20px}dl{display:grid;gap:12px;margin:20px 0;max-width:850px}dl>div{display:flex;justify-content:space-between;gap:24px;font-size:16px;line-height:1.7}dt{color:var(--muted-foreground)}dd{font-variant-numeric:tabular-nums;text-align:right}.primary dd{font-size:22px}.action,.focus,.evidence p{font-size:16px;line-height:1.8;margin:16px 0;max-width:950px}.focus,.evidence p{color:var(--muted-foreground)}.action{max-width:800px}.evidence{margin:16px 0}dialog{color:var(--foreground);background:var(--background);border:1px solid var(--border);width:min(1150px,calc(100vw - 32px));max-width:calc(100vw - 32px);max-height:calc(100dvh - 32px);padding:28px;overflow:auto;margin:auto}dialog::backdrop{background:rgb(0 0 0 / 0.55)}.review-header{display:flex;gap:24px;justify-content:space-between;align-items:start;flex-wrap:wrap}.review-header h2{font-size:24px;font-weight:550;line-height:1.5;margin-bottom:12px}.review-header p{font-size:16px;line-height:1.7}.review-header :global(button){min-height:48px}@media(max-width:600px){.settings form{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:16px 12px}.settings label:first-child,.settings :global(button){grid-column:1/-1}input{width:100%}dl>div{flex-wrap:wrap;gap:4px}dd{text-align:left}dialog{padding:18px;width:calc(100vw - 16px);max-width:calc(100vw - 16px);max-height:calc(100dvh - 16px)}h3{font-size:20px}}
</style>
