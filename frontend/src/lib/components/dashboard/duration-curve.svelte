<script lang="ts">
 import {untrack} from 'svelte';
 import {getDurationCurve} from '#lib/api/client.js';
 import {metricLabel,decimalLabel,localTime,utcOffset} from '#lib/charts/daily.js';
 import {calendarLabel} from '#lib/charts/overview.js';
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
 <p class="hint">Pregled za {calendarLabel(from)}{#if from!==to}–{calendarLabel(to)}{/if}. Moč izračunamo iz energije posameznih 15 minut. To je povprečna obremenitev iz omrežja oziroma oddaja v omrežje, ne trenutna konica.</p>
 <form onsubmit={e=>{e.preventDefault();applied=threshold.replace(',','.');retry+=1;}}><label>Analitični prag moči (kW)<input type="text" inputmode="decimal" required pattern={'[0-9]{1,22}([.,][0-9]{1,20})?'} bind:value={threshold} /></label><Button type="submit" disabled={loading}>Preveri čas nad pragom</Button></form>
 <p class="hint">Prag je nastavitev analize. Vnesite vrednost, ki jo želite preveriti. To ni vaša dogovorjena obračunska moč.</p>
 {#if threshold.replace(',','.')!==applied}<p class="hint">Prag je spremenjen. Potrdite ga za nov izračun; spodaj ostaja zadnji potrjeni rezultat.</p>{/if}
 <div aria-live="polite">{#if loading}<p class="note">Računam obremenitve in čas nad pragom …</p>{:else if error}<div class="note" role="alert"><p>{error}</p><Button variant="outline" onclick={()=>retry+=1}>Poskusi znova</Button></div>{/if}</div>
 {#if result&&selected}
  <div class="directions" role="group" aria-label="Smer pregleda obremenitev"><button class:chosen={direction==='import'} aria-pressed={direction==='import'} onclick={()=>{direction='import';allPeaks=false;allRuns=false;}}>Iz omrežja</button><button class:chosen={direction==='export'} aria-pressed={direction==='export'} onclick={()=>{direction='export';allPeaks=false;allRuns=false;}}>V omrežje</button></div>
  {#if selected.analysis.coverage.status!=='complete'||selected.analysis.coverage.invalidReadings>0}<p class="note">Pregled temelji na {selected.analysis.coverage.usableIntervals}/{selected.analysis.coverage.expectedIntervals} uporabnih intervalih ({metricLabel(selected.analysis.coverage.usablePercent,2)} %). Manjkajoče, podvojene in neveljavne meritve niso ničle in ne povezujejo zaporedij. Največja obremenitev in čas nad pragom veljata samo za prejete uporabne meritve.</p>{/if}
  {#if selected.analysis.coverage.annotatedIntervals>0}<p class="hint">Vključenih je {selected.analysis.coverage.annotatedIntervals} uporabnih intervalov z oznako kakovosti. Pomen oznak še ni potrjen; oznaka sama ne pomeni napake.</p>{/if}
  <dl class="load-summary">
   <div><dt>Največja 15-minutna povprečna moč</dt><dd>{metricLabel(selected.analysis.available.maximumPowerKw)} kW{#if selected.peaks.items[0]}<small>{date(selected.peaks.items[0].startUtc)} · {timeRange(selected.peaks.items[0].startUtc,selected.peaks.items[0].endUtc)}</small>{/if}</dd></div>
   <div><dt>Čas strogo nad {decimalLabel(selected.threshold.powerKw)} kW</dt><dd>{metricLabel(selected.threshold.aboveHours)} h<small>{selected.threshold.aboveIntervals} intervalov · {metricLabel(selected.threshold.abovePercent,2)} % pokritega časa</small></dd></div>
   <div><dt>Najdaljše opaženo zaporedje nad pragom</dt><dd>{#if selected.threshold.runs.longest}{metricLabel(selected.threshold.runs.longest.hours)} h<small>{date(selected.threshold.runs.longest.startUtc)} · {timeRange(selected.threshold.runs.longest.startUtc,selected.threshold.runs.longest.endUtc)}{#if date(selected.threshold.runs.longest.startUtc)!==date(selected.threshold.runs.longest.endUtc)} · konec {date(selected.threshold.runs.longest.endUtc)}{/if}</small>{:else if selected.analysis.coverage.usableIntervals>0}Ni intervalov nad pragom{:else}Ni uporabnih meritev{/if}</dd></div>
  </dl>
  {#if selected.peaks.items.length}
   <section class="peak-list"><h3>Največje obremenitve {direction==='import'?'iz omrežja':'pri oddaji v omrežje'}</h3><p class="hint">Vsaka vrstica predstavlja 15 minut. Enake moči razvrstimo po času, od najzgodnejše. Najvišja vrednost se pojavi v {selected.peaks.maximumOccurrences} intervalih.</p>
    <div class="scroll"><table><thead><tr><th>Datum in interval</th><th>Povprečna moč (kW)</th><th>Energija (kWh)</th><th>Oznaka kakovosti</th></tr></thead><tbody>{#each peaks as p}<tr><th scope="row">{date(p.startUtc)}<small>{timeRange(p.startUtc,p.endUtc)}</small></th><td title={p.powerKw}>{metricLabel(p.powerKw,6)}</td><td title={p.energyKwh}>{metricLabel(p.energyKwh,6)}</td><td>{p.annotated?'Prisotna':'Brez oznake'}</td></tr>{/each}</tbody></table></div>
    {#if selected.peaks.items.length>5}<Button variant="ghost" onclick={()=>allPeaks=!allPeaks}>{allPeaks?'Prikaži prvih 5':'Prikaži do 20 največjih intervalov'}</Button>{/if}
    {#if selected.peaks.truncated}<p class="hint">Seznam vsebuje največ 20 od {selected.analysis.coverage.usableIntervals} uporabnih intervalov. Skupni čas nad pragom in število enakih največjih vrednosti upoštevata vse uporabne intervale.</p>{/if}
   </section>
  {:else}<p class="note">V tem obdobju ni uporabnih meritev za pregled največjih obremenitev.</p>{/if}
  <details class="threshold-runs"><summary>Zaporedna obdobja nad pragom · {selected.threshold.runs.total}</summary><p class="hint">Zaporedje sestavljajo neposredno sosednji uporabni 15-minutni intervali z močjo strogo nad {decimalLabel(selected.threshold.powerKw)} kW. Enakost s pragom, nižja moč ali vrzel ga prekine. Na robovih izbranega obdobja je zaporedje odrezano; vrzel ne pove, kako dolgo je obremenitev dejansko trajala.</p>
   <p class="hint">Energija v vseh intervalih nad pragom: <strong>{metricLabel(selected.threshold.energyKwh)} kWh</strong>. To je celotna energija teh intervalov, ne energija nad nastavljeno mejo.</p>
   {#if runs.length}<div class="scroll"><table><thead><tr><th>Začetek</th><th>Konec</th><th>Trajanje (h)</th><th>Intervali</th><th>Največja moč (kW)</th><th>Energija (kWh)</th><th>Intervali z oznako</th></tr></thead><tbody>{#each runs as r}<tr><th scope="row">{date(r.startUtc)}<small>{localTime(r.startUtc,true)}</small></th><td>{date(r.endUtc)}<small>{localTime(r.endUtc,true)}</small></td><td>{metricLabel(r.hours)}</td><td>{r.intervals}</td><td title={r.maximumPowerKw}>{metricLabel(r.maximumPowerKw,6)}</td><td title={r.energyKwh}>{metricLabel(r.energyKwh,6)}</td><td>{r.annotatedIntervals}</td></tr>{/each}</tbody></table></div>{#if selected.threshold.runs.items.length>10}<Button variant="ghost" onclick={()=>allRuns=!allRuns}>{allRuns?'Prikaži prvih 10':'Prikaži do 50 zaporedij'}</Button>{/if}{:else}<p class="hint">{selected.analysis.coverage.usableIntervals?'V uporabnih meritvah ni intervalov strogo nad izbranim pragom.':'Za ugotovitev ni uporabnih meritev.'}</p>{/if}
   {#if selected.threshold.runs.truncated}<p class="note">Prikazanih je prvih 50 od {selected.threshold.runs.total} zaporedij po času. Za poznejša skrajšajte obdobje. Najdaljše zaporedje zgoraj in skupni čas upoštevata celoten izbor.</p>{/if}
  </details>
  {#if pro}
   <section class="curve-panel"><h3>Krivulja trajanja moči</h3><p class="hint">Moči so razvrščene od največje do najmanjše. Vodoravna os prikazuje delež pokritega časa posamezne smeri, ne zaporedja datumov. Smeri lahko pokrivata različen čas.</p>
    {#await chartModule()}<p class="hint">Pripravljam krivuljo …</p>{:then {default:DurationChart}}<DurationChart {result}/>{:catch}<p role="alert">Krivulje ni mogoče prikazati. Vrednosti ostanejo v tabelah.</p>{/await}
    {#if result.series.some(s=>s.sampled)}<p class="hint">Graf je vzorčen na največ 257 točk na smer in je približen. Prikazane točke in izračun časa nad pragom so natančni; prag vedno preverimo na vseh uporabnih intervalih.</p>{/if}
    <div class="scroll"><table><thead><tr><th>Smer</th><th>Nad pragom (h)</th><th>Delež pokritega časa</th><th>Intervali nad pragom</th><th>Pokritost</th></tr></thead><tbody>{#each result.series as s}<tr><th scope="row">{s.direction==='import'?'Iz omrežja':'V omrežje'}</th><td>{metricLabel(s.threshold.aboveHours)}</td><td>{metricLabel(s.threshold.abovePercent,2)} %</td><td>{s.threshold.aboveIntervals}/{s.analysis.coverage.usableIntervals}</td><td>{s.analysis.coverage.usableIntervals}/{s.analysis.coverage.expectedIntervals}</td></tr>{/each}</tbody></table></div>
    <details class="curve-points"><summary>Točke krivulje</summary><p class="hint">Za vsako prikazano moč je trajanje izračunano za vse intervale z močjo vsaj te vrednosti (≥). Analitični prag uporablja strogo primerjavo (&gt;).</p><div class="scroll"><table><thead><tr><th>Smer</th><th>Moč vsaj (kW)</th><th>Trajanje (h)</th><th>Delež časa</th></tr></thead><tbody>{#each result.series as s}{#each s.points as p}<tr><th scope="row">{s.direction==='import'?'Iz omrežja':'V omrežje'}</th><td title={p.powerKw}>{metricLabel(p.powerKw,6)}</td><td>{metricLabel(p.hours)}</td><td>{metricLabel(p.percent,2)} %</td></tr>{/each}{/each}</tbody></table></div></details>
   </section>
  {/if}
  <p class="hint">Časi so lokalni, Europe/Ljubljana. UTC odmiki {utcOffset(Date.parse(result.startUtc))}{#if utcOffset(Date.parse(result.startUtc))!==utcOffset(Date.parse(result.endUtc)-1)} / {utcOffset(Date.parse(result.endUtc)-1)}{/if} ločijo ponovljene ure. Trajanje računa dejanske intervale. Ta pregled ne določa dogovorjene moči, prekoračitev, omrežnine, naprav ali finančnega prihranka.</p>
 {/if}
</div>
<style>
 .duration-curve{min-width:0;overflow-wrap:anywhere}.hint{font-size:16px;line-height:1.8;color:var(--muted-foreground);margin:16px 0}.note{font-size:16px;line-height:1.8;background:var(--secondary);border-left:3px solid var(--text-accent);padding:16px 20px;margin:20px 0}form{display:flex;gap:12px;flex-wrap:wrap;align-items:end}label{display:grid;gap:8px;font-size:16px;color:var(--muted-foreground)}input{max-width:100%;width:210px;min-height:48px;background:var(--background);color:var(--foreground);border:1px solid var(--field-border);border-radius:3px;padding:10px 12px;font:inherit}form :global(button){min-height:48px}.directions{display:flex;gap:24px;margin:28px 0;flex-wrap:wrap}.directions button{padding:10px 0;min-height:44px;font-size:16px;color:var(--muted-foreground);border-bottom:2px solid transparent;cursor:pointer}.directions .chosen{color:var(--foreground);border-color:var(--text-accent)}.load-summary{display:grid;gap:24px;margin:32px 0;max-width:940px}.load-summary>div{display:flex;justify-content:space-between;gap:24px;font-size:16px;line-height:1.7}.load-summary dt{color:var(--muted-foreground)}.load-summary dd{text-align:right;font-size:20px;font-variant-numeric:tabular-nums}.load-summary small{display:block;color:var(--muted-foreground);font-size:14px;max-width:460px}h3{font-size:20px;font-weight:550;margin:32px 0 16px}.scroll{max-width:100%;overflow-x:auto}table{width:100%;border-collapse:collapse;font-size:16px;font-variant-numeric:tabular-nums}th,td{text-align:right;white-space:nowrap;padding:14px 12px;border-bottom:1px solid var(--border)}th{font-weight:500;color:var(--muted-foreground)}th:first-child{text-align:left}th small,td small{display:block;font-size:14px;font-weight:400;color:var(--muted-foreground)}summary{cursor:pointer;min-height:48px;padding:14px 0;font-size:16px;line-height:1.7}.threshold-runs,.curve-panel,.curve-points{margin-top:32px}@media(max-width:600px){.load-summary>div{flex-wrap:wrap;gap:6px}.load-summary dd{text-align:left}.load-summary small{max-width:100%}form{display:grid;grid-template-columns:minmax(0,1fr)}input{width:100%}form :global(button){width:100%}}
</style>
