<script lang="ts">
 import { getTypicalProfile } from '#lib/api/client.js';
 import { metricLabel } from '#lib/charts/daily.js';
 import type {TypicalProfile} from '#lib/types/energy.js';
 import { ChartCore, Svg, Axis, Grid, Spline, Points } from 'layerchart/svg';
 import { Button } from '#lib/components/ui/button/index.js';
 let {meterId,from,to}:{meterId:number;from:string;to:string}=$props();
 let result=$state.raw<TypicalProfile|null>(null),loading=$state(false),error=$state(''),retry=$state(0);
 let maximum=$derived(Math.max(0,...(result?.groups.flatMap(g=>g.hours.flatMap(h=>[Number(h.import.averagePowerKw??0),Number(h.export.averagePowerKw??0)]))??[])));
 let partial=$derived(result?.groups.some(g=>g.hours.some(h=>h.import.usableIntervals<h.expectedIntervals||h.export.usableIntervals<h.expectedIntervals)));
 let annotated=$derived(result?.groups.some(g=>g.hours.some(h=>h.import.annotatedIntervals>0||h.export.annotatedIntervals>0)));
 const names={weekday:'Ponedeljek–petek',weekend:'Sobota–nedelja'};
 const interval=(hour:number)=>`${String(hour).padStart(2,'0')}:00–${String(hour+1).padStart(2,'0')}:00`;
 $effect(()=>{
  const id=meterId,first=from,last=to;void retry;
  const controller=new AbortController();result=null;loading=true;error='';
  void getTypicalProfile(id,first,last,fetch,controller.signal).then(data=>{if(!controller.signal.aborted)result=data;})
   .catch((e:unknown)=>{if(!controller.signal.aborted)error=e instanceof Error?e.message:'Profila ni mogoče naložiti.';})
   .finally(()=>{if(!controller.signal.aborted)loading=false;});
  return ()=>controller.abort();
 });
</script>
<div class="day-profile">
 <p class="hint">Obdobje: {from}–{to}. Povprečna moč v posamezni lokalni uri, izračunana iz energije in dejansko pokritih 15-minutnih intervalov. Prazniki so razvrščeni po dnevu v tednu.</p>
 <div aria-live="polite">{#if loading}<p class="note">Računam tipičen dnevni profil …</p>{:else if error}<div class="note" role="alert"><p>{error}</p><Button variant="outline" onclick={()=>retry+=1}>Poskusi znova</Button></div>{/if}</div>
 {#if result}
  <div class="legend"><span><i></i>Odjem · kW</span><span><i class="export"></i>Oddaja · kW</span></div>
  {#if partial||annotated}<p class="note">{#if partial}Nekateri intervali manjkajo. Povprečja veljajo za razpoložljive uporabne intervale in niso ocena manjkajočih ur. {/if}{#if annotated}Vključene so tudi označene meritve; pomen oznak kakovosti še ni potrjen.{/if}</p>{/if}
  <div class="profiles">
   {#each result.groups as group (group.kind)}
    {@const data=group.hours.map(h=>({time:h.hour+0.5,importPower:h.import.averagePowerKw===null?null:Number(h.import.averagePowerKw),exportPower:h.export.averagePowerKw===null?null:Number(h.export.averagePowerKw)}))}
    <section class="group" aria-label={`${names[group.kind]}: tipičen dnevni profil`}>
     <h3>{names[group.kind]}</h3><p class="hint">{group.dayCount} dni v obdobju · kW</p>
     {#if group.dayCount===0}<p class="empty">V izbranem obdobju ni dni te skupine.</p>{:else}
      <div class="chart" role="img" aria-label={`Povprečna moč odjema in oddaje po urah, ${names[group.kind]}. Vrednosti in pokritost so v tabeli spodaj.`}>
       <ChartCore {data} x="time" y="importPower" xDomain={[0,24]} yDomain={[0,maximum>0?maximum*1.08:1]} xNice={false} yNice={false} height={270} padding={{top:15,right:12,bottom:40,left:52}} motion="none" tooltipContext={false}>
        {#snippet children()}
         <Svg>
          <Grid y={{stroke:'var(--border)',strokeWidth:0.6}} />
          <Spline y="importPower" defined={(d:{importPower:number|null})=>d.importPower!==null} stroke="var(--data-import)" strokeWidth={2} motion="none" />
          <Spline y="exportPower" defined={(d:{exportPower:number|null})=>d.exportPower!==null} stroke="var(--data-export)" stroke-dasharray="5 4" strokeWidth={2} motion="none" />
          <Points data={data.filter(d=>d.importPower!==null)} y="importPower" r={2.5} fill="var(--data-import)" />
          <Points data={data.filter(d=>d.exportPower!==null)} y="exportPower" r={2.5} fill="var(--data-export)" />
          <Axis placement="left" ticks={4} format={n=>new Intl.NumberFormat('sl-SI',{maximumFractionDigits:2}).format(n)} tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:12}} />
          <Axis placement="bottom" ticks={[0,6,12,18,24]} format={n=>`${String(n).padStart(2,'0')}:00`} tickOcclusion tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:12}} />
         </Svg>
        {/snippet}
       </ChartCore>
      </div>
      {#if group.hours.every(h=>h.import.usableIntervals===0&&h.export.usableIntervals===0)}<p class="hint">Za te dni ni uporabnih meritev.</p>{/if}
     {/if}
    </section>
   {/each}
  </div>
  <p class="hint">Oba grafa imata enako merilo. To je povprečen zgodovinski vzorec, ne napoved ali trenutna moč. Prekinitve pomenijo odsotne uporabne podatke. Jesenska ponovljena ura prispeva obe dejanski uri; spomladanska neobstoječa ura ne prispeva intervalov. Vrednosti so prikazane na sredini ure.</p>
  <details><summary>Podatki profila po urah</summary><p class="hint">Pokritost prikazuje uporabne/pričakovane intervale; dnevi povedo, koliko različnih dni je prispevalo vsaj en uporaben interval. Na manjšem zaslonu tabelo pomakni vodoravno.</p>
   <div class="scroll"><table><thead><tr><th>Skupina</th><th>Ura</th><th>Odjem (kW)</th><th>Oddaja (kW)</th><th>Pokritost odjema</th><th>Pokritost oddaje</th><th>Oznake odjem / oddaja</th></tr></thead><tbody>
    {#each result.groups as group}{#each group.hours as h}
     <tr><th scope="row">{names[group.kind]}</th><td>{interval(h.hour)}</td><td title={h.import.averagePowerKw??''}>{metricLabel(h.import.averagePowerKw)}</td><td title={h.export.averagePowerKw??''}>{metricLabel(h.export.averagePowerKw)}</td><td>{h.import.usableIntervals}/{h.expectedIntervals} · {metricLabel(h.import.coveragePercent,2)} %<small>{h.import.contributingDays}/{group.dayCount} dni</small></td><td>{h.export.usableIntervals}/{h.expectedIntervals} · {metricLabel(h.export.coveragePercent,2)} %<small>{h.export.contributingDays}/{group.dayCount} dni</small></td><td>{h.import.annotatedIntervals} / {h.export.annotatedIntervals}</td></tr>
    {/each}{/each}
   </tbody></table></div>
  </details>
 {/if}
</div>
<style>
 .day-profile{min-width:0}.hint{font-size:13px;line-height:1.7;color:var(--muted-foreground);margin:12px 0}.note{border-left:3px solid var(--text-accent);padding:14px 18px;background:var(--secondary);font-size:13px;line-height:1.7;margin:16px 0}.legend{display:flex;gap:24px;flex-wrap:wrap;font-size:13px;margin:20px 0}.legend span{display:flex;align-items:center;gap:8px}.legend i{width:16px;height:3px;background:var(--data-import)}.legend .export{background:repeating-linear-gradient(to right,var(--data-export) 0 5px,transparent 5px 8px)}.profiles{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:26px}.group{min-width:0;border-top:1px solid var(--border);padding-top:18px}h3{font-size:15px;font-weight:550}.chart{width:100%;min-width:0}.chart :global(.lc-axis text){fill:var(--muted-foreground);font-family:'Geist Variable',sans-serif;stroke:none;stroke-width:0;font-variant-numeric:tabular-nums}.empty{font-size:13px;color:var(--muted-foreground);min-height:180px;padding:24px 0}summary{cursor:pointer;font-size:14px;min-height:44px;padding:12px 0}.scroll{overflow-x:auto;max-width:100%}table{width:100%;border-collapse:collapse;font-size:12px;font-variant-numeric:tabular-nums}th,td{text-align:right;white-space:nowrap;padding:12px;border-bottom:1px solid var(--border)}th{font-weight:500}th:first-child{text-align:left}td small{display:block;color:var(--muted-foreground)}@media(max-width:1000px){.profiles{grid-template-columns:minmax(0,1fr)}}
</style>
