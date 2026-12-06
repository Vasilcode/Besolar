<script lang="ts">
 import { getDurationCurve } from '#lib/api/client.js';
 import { metricLabel } from '#lib/charts/daily.js';
 import type {DurationCurve,DurationPoint} from '#lib/types/energy.js';
 import {ChartCore,Svg,Axis,Grid} from 'layerchart/svg';
 import {Button} from '#lib/components/ui/button/index.js';
 let {meterId,from,to}:{meterId:number;from:string;to:string}=$props();
 let threshold=$state('5'),applied=$state('5'),retry=$state(0),loading=$state(false),error=$state('');
 let result=$state.raw<DurationCurve|null>(null);
 let data=$derived(result?.series.flatMap(s=>s.points.map(p=>({percent:Number(p.percent),power:Number(p.powerKw)})))??[]);
 let maximum=$derived(Math.max(0,...data.map(p=>p.power)));
 function path(points:DurationPoint[],x:(v:number)=>number,y:(v:number)=>number){
  if(!points.length)return '';
  return `M${x(0)},${y(Number(points[0].powerKw))}`+points.map((p,i)=>`${i?'V'+y(Number(p.powerKw)):''}H${x(Number(p.percent))}`).join('');
 }
 $effect(()=>{
  const id=meterId,first=from,last=to,limit=applied;void retry;
  const controller=new AbortController();result=null;loading=true;error='';
  void getDurationCurve(id,first,last,limit,fetch,controller.signal).then(d=>{if(!controller.signal.aborted)result=d;})
   .catch((e:unknown)=>{if(!controller.signal.aborted)error=e instanceof Error?e.message:'Krivulje ni mogoče naložiti.';})
   .finally(()=>{if(!controller.signal.aborted)loading=false;});
  return ()=>controller.abort();
 });
</script>
<div class="duration-curve">
 <p class="hint">Obdobje: {from}–{to}. Moči so razvrščene od največje do najmanjše. Vodoravna os prikazuje delež pokritega časa posamezne smeri, ne zaporedja datumov. Moč je 15-minutno povprečje, izračunano iz energije.</p>
 <form onsubmit={e=>{e.preventDefault();applied=threshold.replace(',','.');retry+=1;}}><label>Prag moči (kW)<input type="text" inputmode="decimal" required pattern={'[0-9]{1,22}([.,][0-9]{1,20})?'} bind:value={threshold} /></label><Button type="submit" disabled={loading}>Preveri čas nad pragom</Button></form>
 {#if threshold.replace(',','.')!==applied}<p class="hint">Prag je spremenjen. Potrdi ga za nov izračun.</p>{/if}
 <div aria-live="polite">{#if loading}<p class="note">Računam krivuljo trajanja …</p>{:else if error}<div class="note" role="alert"><p>{error}</p><Button variant="outline" onclick={()=>retry+=1}>Poskusi znova</Button></div>{/if}</div>
 {#if result}
  <div class="legend"><span><i></i>Odjem</span><span><i class="export"></i>Oddaja</span><small>kW</small></div>
  {#if result.series.some(s=>s.analysis.coverage.status!=='complete')}<p class="note">Pokritost ni popolna. Krivulja in odstotki veljajo samo za uporabne intervale. Manjkajočih vrednosti ne dopolnjujemo z ničlo; odjem in oddaja lahko pokrivata različen čas.</p>{/if}
  {#if result.series.some(s=>s.analysis.coverage.annotatedIntervals>0)}<p class="hint">Vključene so tudi označene meritve; pomen oznak kakovosti še ni potrjen.</p>{/if}
  {#if data.length}
   <div class="chart" role="img" aria-label="Krivulji trajanja moči odjema in oddaje. Vodoravno: delež pokritega časa v odstotkih. Navpično: moč v kW. Izračun nad pragom je v tabeli spodaj.">
    <ChartCore {data} x="percent" y="power" xDomain={[0,100]} yDomain={[0,maximum>0?maximum*1.08:1]} xNice={false} yNice={false} height={320} padding={{top:15,right:22,bottom:45,left:62}} motion="none" tooltipContext={false}>
     {#snippet children({context})}<Svg>
      <Grid y={{stroke:'var(--border)',strokeWidth:0.6}} />
      {#each result?.series??[] as series}<path d={path(series.points,v=>Number(context.xScale(v)),v=>Number(context.yScale(v)))} stroke={series.direction==='import'?'var(--data-import)':'var(--data-export)'} stroke-dasharray={series.direction==='export'?'5 4':undefined} stroke-width="2" fill="none" />{/each}
      <Axis placement="left" ticks={5} format={n=>new Intl.NumberFormat('sl-SI',{maximumFractionDigits:2}).format(n)} tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:12}} />
      <Axis placement="bottom" ticks={[0,25,50,75,100]} format={n=>`${n} %`} tickOcclusion tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:12}} />
     </Svg>{/snippet}
    </ChartCore>
   </div>
  {:else}<p class="note">V tem obdobju ni uporabnih meritev za krivuljo trajanja.</p>{/if}
  {#if result.series.some(s=>s.sampled)}<p class="hint">Graf je zaradi preglednosti vzorčen na največ 257 točk na smer in je približen. Prikazane točke in izračun časa nad pragom so natančni; prag vedno preverimo na vseh uporabnih intervalih.</p>{/if}
  <h3>Čas strogo nad {metricLabel(result.series[0].threshold.powerKw,6)} kW</h3>
  <div class="scroll"><table><thead><tr><th>Smer</th><th>Nad pragom (h)</th><th>Delež pokritega časa</th><th>Intervali nad pragom</th><th>Pokritost</th><th>Oznake kakovosti</th></tr></thead><tbody>
   {#each result.series as s}<tr><th scope="row">{s.direction==='import'?'Odjem':'Oddaja'}</th><td>{metricLabel(s.threshold.aboveHours)}</td><td>{metricLabel(s.threshold.abovePercent,2)} %</td><td>{s.threshold.aboveIntervals}/{s.analysis.coverage.usableIntervals}</td><td>{s.analysis.coverage.usableIntervals}/{s.analysis.coverage.expectedIntervals} · {metricLabel(s.analysis.coverage.usablePercent,2)} %</td><td>{s.analysis.coverage.annotatedIntervals}</td></tr>{/each}
  </tbody></table></div>
  <p class="hint">Intervali z močjo, enako pragu, ne štejejo kot preseganje. Delež se računa glede na uporabne intervale posamezne smeri. Ničelna moč ostane vključena. Ta pregled ne določa dogovorjene obračunske moči, kazni ali prihranka. Tabelo na manjšem zaslonu pomakni vodoravno.</p>
  <details><summary>Točke krivulje</summary><p class="hint">Za vsako prikazano moč je trajanje izračunano za vse intervale z močjo vsaj te vrednosti (≥). To se razlikuje od strogega praga zgoraj (&gt;).</p><div class="scroll"><table><thead><tr><th>Smer</th><th>Moč vsaj (kW)</th><th>Trajanje (h)</th><th>Delež časa</th></tr></thead><tbody>{#each result.series as s}{#each s.points as p}<tr><th scope="row">{s.direction==='import'?'Odjem':'Oddaja'}</th><td title={p.powerKw}>{metricLabel(p.powerKw,6)}</td><td>{metricLabel(p.hours)}</td><td>{metricLabel(p.percent,2)} %</td></tr>{/each}{/each}</tbody></table></div></details>
 {/if}
</div>
<style>
 .duration-curve{min-width:0}.hint{font-size:13px;line-height:1.7;color:var(--muted-foreground);margin:14px 0}.note{font-size:13px;line-height:1.7;background:var(--secondary);border-left:3px solid var(--text-accent);padding:14px 18px;margin:18px 0}form{display:flex;gap:12px;flex-wrap:wrap;align-items:end}label{display:grid;gap:7px;font-size:13px;color:var(--muted-foreground)}input{max-width:100%;width:180px;min-height:44px;background:var(--background);color:var(--foreground);border:1px solid var(--border);border-radius:var(--radius);padding:9px 12px}form :global(button){min-height:44px}.legend{display:flex;gap:24px;align-items:center;margin:20px 0;font-size:13px}.legend span{display:flex;align-items:center;gap:8px}.legend i{width:18px;height:3px;background:var(--data-import)}.legend .export{background:repeating-linear-gradient(to right,var(--data-export) 0 5px,transparent 5px 8px)}.legend small{margin-left:auto;color:var(--muted-foreground)}.chart{width:100%;min-width:0}.chart :global(.lc-axis text){fill:var(--muted-foreground);font-family:'Geist Variable',sans-serif;font-variant-numeric:tabular-nums;stroke:none;stroke-width:0}h3{font-size:15px;font-weight:550;margin:24px 0 12px}.scroll{max-width:100%;overflow-x:auto}table{width:100%;border-collapse:collapse;font-size:13px;font-variant-numeric:tabular-nums}th,td{text-align:right;white-space:nowrap;padding:12px;border-bottom:1px solid var(--border)}th{font-weight:500}th:first-child{text-align:left}summary{cursor:pointer;min-height:44px;padding:12px 0;font-size:14px}
</style>
