<script lang="ts">
 import {onDestroy} from 'svelte';
 import {getSeasonalAnalytics,getPeriodComparison} from '#lib/api/client.js';
 import {seasonRange,type CalendarSeason} from '#lib/charts/season-comparison.js';
 import {metricLabel} from '#lib/charts/daily.js';
 import {countLabel} from '#lib/charts/overview.js';
 import {Button} from '#lib/components/ui/button/index.js';
 import type {SeasonalResult,PeriodComparison} from '#lib/types/energy.js';
 let {meterId,year}:{meterId:number;year:number}=$props();
 let currentYear=$state(''),previousYear=$state(''),kind=$state<CalendarSeason>('spring'),loading=$state(false),error=$state('');
 let report=$state.raw<{current:SeasonalResult;previous:SeasonalResult;comparison:PeriodComparison;kind:CalendarSeason;year:string;previousYear:string}|null>(null);
 let controller:AbortController|undefined;
 const names={spring:'Pomlad',summer:'Poletje',autumn:'Jesen',winter:'Zima'};
 let dirty=$derived(report&&(report.kind!==kind||report.year!==currentYear||report.previousYear!==previousYear));
 $effect(()=>{void meterId;const y=year;controller?.abort();report=null;error='';loading=false;currentYear=String(y);previousYear=String(Math.max(1001,y-1));});
 onDestroy(()=>controller?.abort());
 async function compare(){
  controller?.abort();const abort=new AbortController();controller=abort;report=null;error='';
  const a=currentYear,b=previousYear,season=kind;
  try{
   if(!/^\d{4}$/.test(a)||!/^\d{4}$/.test(b)||a===b)throw new Error('Vnesite dve različni leti, vsako s štirimi števkami.');
   const first=seasonRange(Number(a),season),last=seasonRange(Number(b),season);loading=true;
   const [current,previous,comparison]=await Promise.all([getSeasonalAnalytics(meterId,first.from,first.to,fetch,abort.signal),getSeasonalAnalytics(meterId,last.from,last.to,fetch,abort.signal),getPeriodComparison(meterId,first.from,first.to,last.from,last.to,fetch,abort.signal)]);
   if(!abort.signal.aborted)report={current:current.seasons[0],previous:previous.seasons[0],comparison,kind:season,year:a,previousYear:b};
  }catch(e:unknown){if(!abort.signal.aborted)error=e instanceof Error?e.message:'Primerjave sezon ni mogoče naložiti.';}
  finally{if(controller===abort)loading=false;}
 }
</script>
<div class="season-year-comparison">
 <p class="hint">Izberite dve leti in primerjajte isti letni čas. Zimo štejemo k letu, v katerem se konča, zato se začne že decembra prejšnjega leta. Pri različno dolgih obdobjih je smiselno primerjati povprečno dnevno energijo v kWh.</p>
 <form onsubmit={e=>{e.preventDefault();void compare();}}><label><span id="season-year-kind-label">Letni čas</span><select aria-labelledby="season-year-kind-label" bind:value={kind}>{#each Object.entries(names) as [key,label]}<option value={key}>{label}</option>{/each}</select></label><label>Izbrano leto<input type="text" inputmode="numeric" pattern={'[0-9]{4}'} required bind:value={currentYear}/></label><label>Primerjalno leto<input type="text" inputmode="numeric" pattern={'[0-9]{4}'} required bind:value={previousYear}/></label><Button type="submit" disabled={loading}>Primerjaj isti letni čas</Button></form>
 <div aria-live="polite">{#if loading}<p class="hint">Primerjam letna časa …</p>{:else if error}<p class="note" role="alert">{error}</p>{/if}</div>
 {#if dirty}<p class="hint">Za prikaz novega rezultata potrdite primerjavo. Do takrat je prikazan prejšnji rezultat.</p>{/if}
 {#if report}
  <h3>{names[report.kind]} {report.year} in {report.previousYear}</h3>
  <p class="hint">{report.current.from}–{report.current.to} ({countLabel(report.current.selectedDays, 'day')}) in {report.previous.from}–{report.previous.to} ({countLabel(report.previous.selectedDays, 'day')}).{#if !report.comparison.sameDuration} Obdobji imata različno dejansko trajanje; neposredna razlika kWh ni preračunana na enako dolžino.{/if}</p>
  <div class="scroll"><table><thead><tr><th>Podatek</th><th>{report.year}</th><th>{report.previousYear}</th><th>Razlika izbrano − primerjalno</th></tr></thead><tbody>
   {#each [['importEnergy','Prevzem iz omrežja'],['exportEnergy','Oddaja v omrežje']] as [key,label]}{@const m=report.comparison.metrics.find(m=>m.key===key)!}<tr><th scope="row">{label} (kWh)</th><td>{metricLabel(m.current)}{#if !m.currentComplete}<small>Delni seštevek</small>{/if}</td><td>{metricLabel(m.previous)}{#if !m.previousComplete}<small>Delni seštevek</small>{/if}</td><td>{m.currentComplete&&m.previousComplete?metricLabel(m.change?.difference):'Ni popolne primerjave'}</td></tr>{/each}
   <tr><th scope="row">Povprečni prevzem (kWh/dan)</th><td>{metricLabel(report.current.dailyAverage.importKwh)}</td><td>{metricLabel(report.previous.dailyAverage.importKwh)}</td><td>—</td></tr><tr><th scope="row">Povprečna oddaja (kWh/dan)</th><td>{metricLabel(report.current.dailyAverage.exportKwh)}</td><td>{metricLabel(report.previous.dailyAverage.exportKwh)}</td><td>—</td></tr>
  </tbody></table></div>
  {#if !report.current.complete||!report.previous.complete}<p class="note">Vsaj za enega od izbranih letnih časov so meritve nepopolne. Prikazani delni seštevek zajema le uporabne odčitke. Za smer z manjkajočimi meritvami primerjava celotne sezone ni na voljo.</p>{/if}
  <p class="hint">Strežnik v Rustu izračuna količine in razlike po enakih pravilih kot v drugih pregledih. Iz razlike med letoma ne moremo razbrati vpliva vremena, naprav ali cen. Podatek o oddaji zajema samo energijo, ki je šla v omrežje.</p>
 {/if}
</div>
<style>
 .season-year-comparison{min-width:0}.hint{font-size:16px;line-height:1.8;color:var(--muted-foreground);margin:16px 0}form{display:flex;align-items:end;gap:16px;flex-wrap:wrap}label{display:grid;gap:8px;font-size:16px;color:var(--muted-foreground);max-width:100%}input,select{min-height:48px;max-width:100%;min-width:0;font:inherit;color:var(--foreground);background:var(--background);border:1px solid var(--field-border);padding:10px 12px;border-radius:3px}input{width:140px}form :global(button){min-height:48px;height:auto;white-space:normal}.note{font-size:16px;line-height:1.8;padding:16px 20px;margin:20px 0;background:var(--secondary);border-left:3px solid var(--text-accent)}h3{font-size:20px;font-weight:550;margin:28px 0 16px}.scroll{max-width:100%;overflow-x:auto}table{width:100%;border-collapse:collapse;font-size:16px;font-variant-numeric:tabular-nums}th,td{text-align:right;white-space:nowrap;padding:14px 12px;border-bottom:1px solid var(--border)}th{font-weight:500;color:var(--muted-foreground)}th:first-child{text-align:left}td small{display:block;color:var(--muted-foreground);font-size:14px}@media(max-width:500px){form{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:16px 12px}label:first-child,form :global(button){grid-column:1/-1}input{width:100%}}
</style>
