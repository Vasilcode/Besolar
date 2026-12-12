<script lang="ts">
 import DetailDialog from '#lib/components/ui/detail-dialog.svelte';
 import {untrack} from 'svelte';
 import {getDurationCurve} from '#lib/api/client.js';
 import {metricLabel,decimalLabel,localTime,utcOffset} from '#lib/charts/daily.js';
 import {calendarLabel,countLabel} from '#lib/charts/overview.js';
 import type {DurationCurve} from '#lib/types/energy.js';
 const chartModule=()=>import('./duration-chart.svelte');
 import {Button} from '#lib/components/ui/button/index.js';
 let {meterId,from,to,pro=true,initialThreshold='5',initialDirection='import'}:{meterId:number;from:string;to:string;pro?:boolean;initialThreshold?:string;initialDirection?:'import'|'export'}=$props();
 let threshold=$state(untrack(()=>initialThreshold)),applied=$state(untrack(()=>initialThreshold)),retry=$state(0),loading=$state(false),error=$state('');
 let result=$state.raw<DurationCurve|null>(null),direction=$state<'import'|'export'>(untrack(()=>initialDirection));
 let allPeaks=$state(false),allRuns=$state(false);
 let selected=$derived(result?.series.find(s=>s.direction===direction));
 let peaks=$derived(selected?.peaks.items.slice(0,allPeaks?20:5)??[]);
 let runs=$derived(selected?.threshold.runs.items.slice(0,allRuns?50:10)??[]);
 const date=(time:string)=>new Intl.DateTimeFormat('sl-SI',{timeZone:'Europe/Ljubljana',day:'numeric',month:'numeric',year:'numeric'}).format(new Date(time));
 const timeRange=(start:string,end:string)=>`${localTime(start,true)}–${localTime(end,true)}`;
 $effect(()=>{
  const id=meterId,first=from,last=to,limit=applied;void retry;
  const controller=new AbortController();result=null;loading=true;error='';allPeaks=false;allRuns=false;
  void getDurationCurve(id,first,last,limit,fetch,controller.signal).then(d=>{if(!controller.signal.aborted)result=d;})
   .catch((e:unknown)=>{if(!controller.signal.aborted)error=e instanceof Error?e.message:'Pregleda obremenitev ni mogoče naložiti.';})
   .finally(()=>{if(!controller.signal.aborted)loading=false;});
  return()=>controller.abort();
 });
</script>
<div class="duration-curve">
 <p class="hint">Pregled za {calendarLabel(from)}{#if from!==to}–{calendarLabel(to)}{/if}. Iz prevzete oziroma oddane energije v vsakem 15-minutnem intervalu izračunamo povprečno moč. Trenutna konica znotraj intervala je lahko višja.</p>
 <form onsubmit={e=>{e.preventDefault();applied=threshold.replace(',','.');retry+=1;}}><label>Analitični prag moči (kW)<input type="text" inputmode="decimal" required pattern={'[0-9]{1,22}([.,][0-9]{1,20})?'} bind:value={threshold} /></label><Button type="submit" disabled={loading}>Preveri čas nad pragom</Button></form>
 <p class="hint">Vnesite moč, ki vas zanima. Izračun pokaže, koliko časa je bila moč nad to mejo. Dogovorjena obračunska moč je določena ločeno.</p>
 {#if threshold.replace(',','.')!==applied}<p class="hint">Za izračun z novim pragom izberite »Preveri čas nad pragom«. Do takrat je prikazan rezultat za prejšnji prag.</p>{/if}
 <div aria-live="polite">{#if loading}<p class="note">Računam obremenitve in čas nad pragom …</p>{:else if error}<div class="note" role="alert"><p>{error}</p><Button variant="outline" onclick={()=>retry+=1}>Poskusi znova</Button></div>{/if}</div>
 {#if result&&selected}
  <div class="directions" role="group" aria-label="Smer pregleda obremenitev"><button class:chosen={direction==='import'} aria-pressed={direction==='import'} onclick={()=>{direction='import';allPeaks=false;allRuns=false;}}>Iz omrežja</button><button class:chosen={direction==='export'} aria-pressed={direction==='export'} onclick={()=>{direction='export';allPeaks=false;allRuns=false;}}>V omrežje</button></div>
  {#if selected.analysis.coverage.status!=='complete'||selected.analysis.coverage.invalidReadings>0}<p class="note">Uporabni intervali: {selected.analysis.coverage.usableIntervals} od {selected.analysis.coverage.expectedIntervals} ({metricLabel(selected.analysis.coverage.usablePercent,2)} %). Manjkajoč, podvojen ali neveljaven odčitek prekine zaporedje meritev. Največjo obremenitev in čas nad pragom izračunamo samo iz uporabnih intervalov.</p>{/if}
  {#if selected.analysis.coverage.annotatedIntervals>0}<p class="hint">V izračun vključujemo tudi uporabne meritve z oznako kakovosti ({countLabel(selected.analysis.coverage.annotatedIntervals, 'interval')}). Pomen oznak še ni potrjen. Tudi označena meritev je lahko veljavna.</p>{/if}
  <dl class="load-summary">
   <div><dt>Največja 15-minutna povprečna moč</dt><dd>{metricLabel(selected.analysis.available.maximumPowerKw)} kW{#if selected.peaks.items[0]}<small>{date(selected.peaks.items[0].startUtc)} · {timeRange(selected.peaks.items[0].startUtc,selected.peaks.items[0].endUtc)}</small>{/if}</dd></div>
   <div><dt>Čas strogo nad {decimalLabel(selected.threshold.powerKw)} kW</dt><dd>{metricLabel(selected.threshold.aboveHours)} h<small>{countLabel(selected.threshold.aboveIntervals, 'interval')} · {metricLabel(selected.threshold.abovePercent,2)} % pokritega časa</small></dd></div>
   <div><dt>Najdaljše opaženo zaporedje nad pragom</dt><dd>{#if selected.threshold.runs.longest}{metricLabel(selected.threshold.runs.longest.hours)} h<small>{date(selected.threshold.runs.longest.startUtc)} · {timeRange(selected.threshold.runs.longest.startUtc,selected.threshold.runs.longest.endUtc)}{#if date(selected.threshold.runs.longest.startUtc)!==date(selected.threshold.runs.longest.endUtc)} · konec {date(selected.threshold.runs.longest.endUtc)}{/if}</small>{:else if selected.analysis.coverage.usableIntervals>0}Ni intervalov nad pragom{:else}Ni uporabnih meritev{/if}</dd></div>
  </dl>
  {#if selected.peaks.items.length}
   <section class="peak-list"><h3>Največje obremenitve {direction==='import'?'iz omrežja':'pri oddaji v omrežje'}</h3><p class="hint">Vsaka vrstica prikazuje 15 minut. Pri enaki moči je prvi na vrsti najzgodnejši interval. Število intervalov z najvišjo močjo: {selected.peaks.maximumOccurrences}.</p>
    <div class="scroll"><table><thead><tr><th>Datum in interval</th><th>Povprečna moč (kW)</th><th>Energija (kWh)</th><th>Oznaka kakovosti</th></tr></thead><tbody>{#each peaks as p}<tr><th scope="row">{date(p.startUtc)}<small>{timeRange(p.startUtc,p.endUtc)}</small></th><td title={p.powerKw}>{metricLabel(p.powerKw,6)}</td><td title={p.energyKwh}>{metricLabel(p.energyKwh,6)}</td><td>{p.annotated?'Prisotna':'Brez oznake'}</td></tr>{/each}</tbody></table></div>
    {#if selected.peaks.items.length>5}<Button variant="ghost" onclick={()=>allPeaks=!allPeaks}>{allPeaks?'Prikaži prvih 5':'Prikaži do 20 največjih intervalov'}</Button>{/if}
    {#if selected.peaks.truncated}<p class="hint">Na seznamu je največ 20 intervalov z najvišjo močjo. Pri izračunu skupnega časa nad pragom in štetju največjih vrednosti upoštevamo vse uporabne intervale. Skupaj: {countLabel(selected.analysis.coverage.usableIntervals, 'interval')}.</p>{/if}
   </section>
  {:else}<p class="note">V tem obdobju ni uporabnih meritev za pregled največjih obremenitev.</p>{/if}
  <DetailDialog class="threshold-runs" priority={selected.threshold.runs.total>0 && threshold.replace(',','.')===applied?'important':'standard'} title="Zaporedna obdobja nad pragom · {selected.threshold.runs.total}" wide><p class="hint">Zaporedje sestavljajo neposredno sosednji uporabni 15-minutni intervali z močjo strogo nad {decimalLabel(selected.threshold.powerKw)} kW. Zaporedje se konča, ko moč pade na prag ali pod njega oziroma ko manjka meritev. Vidite le del zaporedja znotraj izbranih datumov. Če vmes manjka odčitek, celotnega trajanja ne poznamo.</p>
   <p class="hint">Energija v vseh intervalih nad pragom: <strong>{metricLabel(selected.threshold.energyKwh)} kWh</strong>. To je celotna energija teh intervalov, ne energija nad nastavljeno mejo.</p>
   {#if runs.length}<div class="scroll"><table><thead><tr><th>Začetek</th><th>Konec</th><th>Trajanje (h)</th><th>Intervali</th><th>Največja moč (kW)</th><th>Energija (kWh)</th><th>Intervali z oznako</th></tr></thead><tbody>{#each runs as r}<tr><th scope="row">{date(r.startUtc)}<small>{localTime(r.startUtc,true)}</small></th><td>{date(r.endUtc)}<small>{localTime(r.endUtc,true)}</small></td><td>{metricLabel(r.hours)}</td><td>{r.intervals}</td><td title={r.maximumPowerKw}>{metricLabel(r.maximumPowerKw,6)}</td><td title={r.energyKwh}>{metricLabel(r.energyKwh,6)}</td><td>{r.annotatedIntervals}</td></tr>{/each}</tbody></table></div>{#if selected.threshold.runs.items.length>10}<Button variant="ghost" onclick={()=>allRuns=!allRuns}>{allRuns?'Prikaži prvih 10':'Prikaži do 50 zaporedij'}</Button>{/if}{:else}<p class="hint">{selected.analysis.coverage.usableIntervals?'V uporabnih meritvah ni intervalov strogo nad izbranim pragom.':'Za ugotovitev ni uporabnih meritev.'}</p>{/if}
   {#if selected.threshold.runs.truncated}<p class="note">Seznam prikazuje prvih 50 zaporedij po času. Če želite videti poznejša, izberite krajše obdobje. Najdaljše zaporedje in skupni čas nad pragom izračunamo za celotno obdobje. Skupno število zaporedij: {selected.threshold.runs.total}.</p>{/if}
  </DetailDialog>
  {#if pro}
   <section class="curve-panel"><h3>Krivulja trajanja moči</h3><p class="hint">Moči so razvrščene od največje do najmanjše. Vodoravna os prikazuje delež pokritega časa posamezne smeri, ne zaporedja datumov. Smeri lahko pokrivata različen čas.</p>
    {#await chartModule()}<p class="hint">Pripravljam krivuljo …</p>{:then {default:DurationChart}}<DurationChart {result}/>{:catch}<p role="alert">Krivulje ni mogoče prikazati. Vrednosti ostanejo v tabelah.</p>{/await}
    {#if result.series.some(s=>s.sampled)}<p class="hint">Za vsako smer graf poveže največ 257 točk. Med njimi je krivulja približna. Vrednosti v točkah so natančne, čas nad pragom pa izračunamo iz vseh uporabnih intervalov.</p>{/if}
    <div class="scroll"><table><thead><tr><th>Smer</th><th>Nad pragom (h)</th><th>Delež pokritega časa</th><th>Intervali nad pragom</th><th>Pokritost</th></tr></thead><tbody>{#each result.series as s}<tr><th scope="row">{s.direction==='import'?'Iz omrežja':'V omrežje'}</th><td>{metricLabel(s.threshold.aboveHours)}</td><td>{metricLabel(s.threshold.abovePercent,2)} %</td><td>{s.threshold.aboveIntervals}/{s.analysis.coverage.usableIntervals}</td><td>{s.analysis.coverage.usableIntervals}/{s.analysis.coverage.expectedIntervals}</td></tr>{/each}</tbody></table></div>
    <DetailDialog class="curve-points" title="Točke krivulje" wide><p class="hint">Za vsako prikazano moč je trajanje izračunano za vse intervale z močjo vsaj te vrednosti (≥). Analitični prag uporablja strogo primerjavo (&gt;).</p><div class="scroll"><table><thead><tr><th>Smer</th><th>Moč vsaj (kW)</th><th>Trajanje (h)</th><th>Delež časa</th></tr></thead><tbody>{#each result.series as s}{#each s.points as p}<tr><th scope="row">{s.direction==='import'?'Iz omrežja':'V omrežje'}</th><td title={p.powerKw}>{metricLabel(p.powerKw,6)}</td><td>{metricLabel(p.hours)}</td><td>{metricLabel(p.percent,2)} %</td></tr>{/each}{/each}</tbody></table></div></DetailDialog>
   </section>
  {/if}
  <p class="hint">Časi so lokalni, Europe/Ljubljana. Odmiki od UTC {utcOffset(Date.parse(result.startUtc))}{#if utcOffset(Date.parse(result.startUtc))!==utcOffset(Date.parse(result.endUtc)-1)} / {utcOffset(Date.parse(result.endUtc)-1)}{/if} ločijo ponovljene ure. Trajanje izračunamo iz dejanskih intervalov. Ta pregled ne določa dogovorjene moči, prekoračitev, omrežnine, naprav ali finančnega prihranka.</p>
 {/if}
</div>
<style>
 .duration-curve{min-width:0;overflow-wrap:anywhere}.hint{font-size:16px;line-height:1.8;color:var(--muted-foreground);margin:16px 0}.note{font-size:16px;line-height:1.8;background:var(--secondary);border-left:3px solid var(--text-accent);padding:16px 20px;margin:20px 0}form{display:flex;gap:12px;flex-wrap:wrap;align-items:end}label{display:grid;gap:8px;font-size:16px;color:var(--muted-foreground)}input{max-width:100%;width:210px;min-height:48px;background:var(--background);color:var(--foreground);border:1px solid var(--field-border);border-radius:3px;padding:10px 12px;font:inherit}form :global(button){min-height:48px}.directions{display:flex;gap:24px;margin:28px 0;flex-wrap:wrap}.directions button{padding:10px 0;min-height:44px;font-size:16px;color:var(--muted-foreground);border-bottom:2px solid transparent;cursor:pointer}.directions .chosen{color:var(--foreground);border-color:var(--text-accent)}.load-summary{display:grid;gap:24px;margin:32px 0;max-width:940px}.load-summary>div{display:flex;justify-content:space-between;gap:24px;font-size:16px;line-height:1.7}.load-summary dt{color:var(--muted-foreground)}.load-summary dd{text-align:right;font-size:20px;font-variant-numeric:tabular-nums}.load-summary small{display:block;color:var(--muted-foreground);font-size:14px;max-width:460px}h3{font-size:20px;font-weight:550;margin:32px 0 16px}.scroll{max-width:100%;overflow-x:auto}table{width:100%;border-collapse:collapse;font-size:16px;font-variant-numeric:tabular-nums}th,td{text-align:right;white-space:nowrap;padding:14px 12px;border-bottom:1px solid var(--border)}th{font-weight:500;color:var(--muted-foreground)}th:first-child{text-align:left}th small,td small{display:block;font-size:14px;font-weight:400;color:var(--muted-foreground)}:global(.threshold-runs),.curve-panel,:global(.curve-points){margin-top:32px}@media(max-width:600px){.load-summary>div{flex-wrap:wrap;gap:6px}.load-summary dd{text-align:left}.load-summary small{max-width:100%}form{display:grid;grid-template-columns:minmax(0,1fr)}input{width:100%}form :global(button){width:100%}}
</style>
