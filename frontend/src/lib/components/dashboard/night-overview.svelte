<script lang="ts">
 import DetailDialog from '#lib/components/ui/detail-dialog.svelte';
 const uid=$props.id();
 import {untrack} from 'svelte';
 import {getNightReport} from '#lib/api/client.js';
 import {metricLabel} from '#lib/charts/daily.js';
 import {countLabel} from '#lib/charts/overview.js';
 import {Button} from '#lib/components/ui/button/index.js';
 import type {NightReport,NightResult} from '#lib/types/energy.js';
 import {ChartCore,Svg,Axis,Grid} from 'layerchart/svg';
 import {scaleBand} from 'd3-scale';

 let {meterId,from,to,initialStartHour=22,initialEndHour=6}:{meterId:number;from:string;to:string;initialStartHour?:number;initialEndHour?:number}=$props();
 let report=$state.raw<NightReport|null>(null),loading=$state(false),error=$state(''),retry=$state(0);
 let startHour=$state(untrack(()=>initialStartHour)),endHour=$state(untrack(()=>initialEndHour)),appliedStart=$state(untrack(()=>initialStartHour)),appliedEnd=$state(untrack(()=>initialEndHour));
 let chartMode=$state<'energy'|'power'>('energy'),page=$state(0),allRows=$state(false);
 const pageSize=31;
 const hour=(n:number)=>`${String(n).padStart(2,'0')}:00`;
 const date=(v:string)=>new Intl.DateTimeFormat('sl-SI',{timeZone:'UTC',day:'numeric',month:'numeric',year:'numeric'}).format(new Date(`${v}T12:00:00Z`));
 const shortDate=(v:string)=>new Intl.DateTimeFormat('sl-SI',{timeZone:'UTC',day:'numeric',month:'numeric'}).format(new Date(`${v}T12:00:00Z`));
 const fullTime=(v:string)=>new Intl.DateTimeFormat('sl-SI',{timeZone:'Europe/Ljubljana',day:'numeric',month:'numeric',year:'numeric',hour:'2-digit',minute:'2-digit',timeZoneName:'shortOffset'}).format(new Date(v));
 const complete=(n:NightResult,direction:'import'|'export')=>!n.calendarPartial&&n[direction].expectedIntervals>0&&n[direction].usableIntervals===n[direction].expectedIntervals&&n[direction].invalidReadings===0;
 let dirty=$derived(startHour!==appliedStart||endHour!==appliedEnd);
 let nights=$derived(report?.nights.slice(page*pageSize,(page+1)*pageSize)??[]);
 let rows=$derived(allRows?nights:nights.slice(0,12));
 let pages=$derived(Math.ceil((report?.nights.length??0)/pageSize));
 let data=$derived(nights.map((n,i)=>({x:String(i),night:n,first:chartMode==='energy'?n.import.energyKwh:n.import.averagePowerKw,second:chartMode==='energy'?n.export.energyKwh:n.export.averagePowerKw})));
 let maximum=$derived(Math.max(0,...data.flatMap(d=>[Number(d.first??0),Number(d.second??0)])));
 let ticks=$derived(data.filter((_,i)=>i%Math.max(1,Math.ceil(data.length/5))===0||i===data.length-1).map(d=>d.x));
 let unit=$derived(chartMode==='energy'?'kWh':'kW');
 let annotations=$derived((report?.summary.import.annotatedIntervals??0)+(report?.summary.export.annotatedIntervals??0));

 $effect(()=>{
  const id=meterId,a=from,b=to,start=appliedStart,end=appliedEnd;void retry;
  const controller=new AbortController();report=null;loading=true;error='';page=0;allRows=false;
  void getNightReport(id,a,b,start,end,fetch,controller.signal)
   .then(value=>{if(!controller.signal.aborted)report=value;})
   .catch((e:unknown)=>{if(!controller.signal.aborted)error=e instanceof Error?e.message:'Nočnega pregleda ni mogoče naložiti.';})
   .finally(()=>{if(!controller.signal.aborted)loading=false;});
  return()=>controller.abort();
 });
 function apply(){appliedStart=startHour;appliedEnd=endHour;retry++;}
 function changePage(next:number){page=next;allRows=false;}
</script>

<div class="night-overview">
 <p class="hint">Prevzem iz omrežja in oddaja v omrežje v izbranih nočnih urah. Obdobje: {date(from)}–{date(to)} · Europe/Ljubljana.</p>
 <form class="night-settings" onsubmit={e=>{e.preventDefault();apply();}}>
  <label><span id={`${uid}-night-start-label`}>Začetek nočnega okna</span><select aria-labelledby={`${uid}-night-start-label`} bind:value={startHour}>{#each Array.from({length:24},(_,i)=>i) as h}<option value={h}>{hour(h)}</option>{/each}</select></label>
  <label><span id={`${uid}-night-end-label`}>Konec nočnega okna</span><select aria-labelledby={`${uid}-night-end-label`} bind:value={endHour}>{#each Array.from({length:24},(_,i)=>i) as h}<option value={h}>{hour(h)}</option>{/each}</select></label>
  <Button type="submit" disabled={loading||startHour===endHour}>Uporabi uri</Button>
 </form>
 {#if startHour===endHour}<p class="hint" role="alert">Začetek in konec morata biti različna.</p>{:else if dirty}<p class="hint">Izberite »Uporabi uri«, da osvežite pregled. Trenutno so prikazane meritve za čas {hour(appliedStart)}–{hour(appliedEnd)}.</p>{/if}
 <div aria-live="polite">{#if loading}<p class="note">Pripravljam nočni pregled …</p>{:else if error}<div class="note" role="alert"><p>{error}</p><Button variant="outline" onclick={()=>retry++}>Poskusi znova</Button></div>{/if}</div>
 {#if report}
  {@const summary=report.summary}
  <p class="scope">Izbrane ure: <strong>{hour(report.startHour)}–{hour(report.endHour)}</strong>{report.startHour>report.endHour?' naslednjega dne':''}. Upoštevamo samo del okna znotraj izbranih datumov.</p>
  <div class="night-metrics">
   <div><span>Nočni odjem</span><strong title={summary.import.energyKwh??''}>{metricLabel(summary.import.energyKwh)} <small>kWh</small></strong><p>Uporabni intervali: {summary.import.usableIntervals} / {summary.import.expectedIntervals} · {metricLabel(summary.import.coveragePercent,2)} %</p></div>
   <div><span>Nočna oddaja</span><strong title={summary.export.energyKwh??''}>{metricLabel(summary.export.energyKwh)} <small>kWh</small></strong><p>Uporabni intervali: {summary.export.usableIntervals} / {summary.export.expectedIntervals} · {metricLabel(summary.export.coveragePercent,2)} %</p></div>
   <div><span>Povprečna moč nočnega odjema</span><strong title={summary.import.averagePowerKw??''}>{metricLabel(summary.import.averagePowerKw)} <small>kW</small></strong><p>Za {metricLabel(String(summary.import.coveredSeconds/3600),2)} h uporabnih meritev</p></div>
  </div>
  {#if summary.import.usableIntervals<summary.import.expectedIntervals||summary.export.usableIntervals<summary.export.expectedIntervals}<p class="note">Nekatere nočne meritve manjkajo ali niso uporabne. Pri seštevkih in povprečni moči upoštevamo samo intervale z uporabnimi odčitki. Za manjkajoče meritve ne privzamemo ničle.</p>{/if}
  <section class="baseline" aria-label="Ocena osnovne omrežne obremenitve">
   <h3>Ocenjena nizka raven nočnega odjema</h3>
   {#if summary.baseline.estimateKw!==null}<strong class="baseline-value" title={summary.baseline.estimateKw}>{metricLabel(summary.baseline.estimateKw)} <small>kW</small></strong><p class="hint">Število noči s popolnimi meritvami, ki smo jih uporabili za oceno: {summary.baseline.eligibleNights}.</p>
   {:else}<p class="unavailable">Za oceno še ni dovolj popolnih noči.</p><p class="hint">Za oceno potrebujemo meritve za več celih noči (najmanj {summary.baseline.minimumNights}). Vsaka mora zajemati vsaj {summary.baseline.minimumIntervalsPerNight/4} h popolnih meritev odjema. Število takih noči v izbranem obdobju: {summary.baseline.eligibleNights}.{#if from===to} Za več noči odprite <a href="/?view=period&amp;section=overview">Pregled obdobja</a>.{:else} Izberite daljše obdobje ali preverite pokritost.{/if}</p>{/if}
   <p class="hint">Ocena pokaže, koliko moči ponoči običajno potrebujete iz omrežja, ko je odjem nizek. Del porabe lahko pokrije sončna elektrarna ali baterija. Za pregled celotne porabe ali porabe posameznih naprav bi potrebovali dodatne meritve.</p>
   <DetailDialog title="Kako je izračunana ocena?">
    <p class="hint">Upoštevamo cele noči, ki trajajo vsaj tri ure in imajo popolne meritve odjema. Za vsak 15-minutni interval delimo energijo v kWh z 0,25 h. Dobljene moči razvrstimo od najmanjše do največje in vzamemo 10. percentil (P10) po metodi najbližjega ranga, na mestu ⌈število intervalov ÷ 10⌉. Ocena je mediana teh vrednosti za vsaj tri noči. Dejanski odjem se lahko tudi znotraj noči spreminja. Veljavne ničle in uporabne odčitke z oznako kakovosti upoštevamo. Noč izpustimo, če jo izbrani datumi zajemajo le deloma ali če so meritve manjkajoče, podvojene ali neveljavne.</p>
    <p class="hint">Povprečno moč dobimo tako, da seštevek energije iz uporabnih intervalov delimo z njihovim skupnim trajanjem. Čas odčitka označuje konec intervala. Jeseni upoštevamo obe ponovitvi ure, spomladi pa preskočeno uro izpustimo. Če se izbrana mejna ura ponovi, uporabimo njen prvi nastop. Če te ure ni, mejo premaknemo na začetek prvega veljavnega 15-minutnega intervala. Samo iz nočnih meritev ne moremo oceniti denarnega prihranka.</p>
   </DetailDialog>
  </section>
  <div class="chart-heading"><h3>Primerjava nočnih oken</h3><label><span id={`${uid}-night-chart-label`}>Prikaz grafa</span><select aria-labelledby={`${uid}-night-chart-label`} bind:value={chartMode}><option value="energy">Energija · kWh</option><option value="power">Povprečna moč · kW</option></select></label></div>
  <div class="legend"><span><i></i>Odjem</span><span><i class="export"></i>Oddaja</span><small>{unit}</small></div>
  {#if data.some(d=>d.first!==null||d.second!==null)}
   <div class="chart" role="img" aria-label={`Nočni odjem in oddaja v ${unit}. Datumi označujejo začetek nočnega okna. Natančne vrednosti in pokritost so v tabeli spodaj.`}>
    <ChartCore {data} x="x" y={(d:{first:string|null})=>d.first===null?null:Number(d.first)} xScale={scaleBand().padding(0.25)} xDomain={data.map(d=>d.x)} yDomain={[0,maximum>0?maximum*1.08:1]} yNice={false} height={280} motion="none" tooltipContext={false} padding={{top:16,right:14,bottom:40,left:58}}>
     {#snippet children({context})}<Svg>
      <Grid y={{stroke:'var(--border)',strokeWidth:0.6}} />
      {#each data as d (d.x)}{@const width=context.xScale.bandwidth?.()??0}{@const x=context.xScale(d.x)??0}
       {#each [d.first,d.second] as value,j}{#if value!==null}{@const direction=j===0?'import':'export'}
        <rect x={x+j*width/2} y={context.yScale(Number(value))} width={width/2} height={Math.max(Number(value)===0?1:0,context.yScale(0)-context.yScale(Number(value)))} fill={j===0?'var(--data-import)':'var(--data-export)'} opacity={complete(d.night,direction)?1:0.5}><title>{date(d.night.date)} · {j===0?'Odjem':'Oddaja'}: {metricLabel(value,6)} {unit}{complete(d.night,direction)?'':' · delno okno ali nepopolni podatki'}</title></rect>
       {/if}{/each}
      {/each}
      <Axis placement="left" ticks={4} format={n=>new Intl.NumberFormat('sl-SI',{maximumFractionDigits:2}).format(n)} tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:14}} />
      <Axis placement="bottom" {ticks} format={x=>shortDate(data[Number(x)].night.date)} tickOcclusion tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:14}} />
     </Svg>{/snippet}
    </ChartCore>
   </div>
  {:else}<p class="empty">V teh nočnih oknih ni uporabnih meritev. Brez meritev vrednosti odjema ne poznamo.</p>{/if}
  <p class="hint">Datum pod grafom pove, kdaj se je izbrani nočni interval začel. Svetlejši stolpec pomeni, da v izbrano obdobje spada le del noči ali da so meritve nepopolne. Pri primerjavi različno dolgih noči si oglejte tudi povprečno moč.</p>
  {#if pages>1}<nav class="night-pages" aria-label="Strani nočnega pregleda"><Button variant="outline" disabled={page===0} onclick={()=>changePage(page-1)}>Prejšnje noči</Button><span aria-live="polite">{page*pageSize+1}–{Math.min((page+1)*pageSize,report.nights.length)} od {report.nights.length} oken</span><Button variant="outline" disabled={page+1>=pages} onclick={()=>changePage(page+1)}>Naslednje noči</Button></nav>{/if}
  <DetailDialog class="night-table" title="Vrednosti in pokritost po nočeh" wide>
   <p class="hint">Cele noči: {summary.wholeNights}. Noči, ki le deloma spadajo v izbrano obdobje: {summary.partialNights}.{#if summary.nonexistentWindows} Ob premiku ure je izbrani nočni razpon v celoti preskočen. Število takih noči: {summary.nonexistentWindows}.{/if} V tabeli so iste noči kot na trenutno prikazanem delu grafa. Tabelo lahko pomaknete vodoravno.</p>
   <div class="scroll" role="region" aria-label="Tabela nočnega odjema"><table><thead><tr><th>Začetek okna</th><th>Trajanje okna</th><th>Odjem (kWh)</th><th>Oddaja (kWh)</th><th>Povprečni odjem (kW)</th><th>Pokritost odjem / oddaja</th><th>Podlaga za oceno</th></tr></thead><tbody>
    {#each rows as n (n.date)}<tr><th scope="row">{date(n.date)}<small>{n.calendarPartial?'Del noči':n.expectedFullIntervals===0?'Neobstoječa ura':'Celo okno'}</small><small>{fullTime(n.startUtc)}–{fullTime(n.endUtc)}</small></th><td>{metricLabel(String(n.import.expectedIntervals/4),2)} h</td><td title={n.import.energyKwh??''}>{metricLabel(n.import.energyKwh)}</td><td title={n.export.energyKwh??''}>{metricLabel(n.export.energyKwh)}</td><td title={n.import.averagePowerKw??''}>{metricLabel(n.import.averagePowerKw)}</td><td>{n.import.usableIntervals}/{n.import.expectedIntervals} · {metricLabel(n.import.coveragePercent,2)} %<small>{n.export.usableIntervals}/{n.export.expectedIntervals} · {metricLabel(n.export.coveragePercent,2)} %</small></td><td>{n.lowerDecileImportPowerKw===null?'Ni vključeno':`${metricLabel(n.lowerDecileImportPowerKw)} kW`}<small>{n.lowerDecileImportPowerKw===null?'Del noči, prekratko trajanje ali nepopolne meritve':'Spodnja desetina moči (P10)'}</small></td></tr>{/each}
   </tbody></table></div>
   {#if nights.length>12}<Button variant="ghost" onclick={()=>allRows=!allRows}>{allRows?'Prikaži manj':`Prikaži vse v tabeli (${nights.length})`}</Button>{/if}
  </DetailDialog>
  {#if annotations}<p class="hint">V izračun vključujemo tudi uporabne meritve z oznako kakovosti ({countLabel(annotations, 'interval')}). Pomen teh oznak še ni potrjen. Tudi označena meritev je lahko veljavna.</p>{/if}

 {/if}
</div>

<style>
 .night-overview{min-width:0}.night-overview :global(button){min-height:44px}.hint,.scope{font-size:16px;line-height:1.75;color:var(--muted-foreground);margin:12px 0 20px}.scope strong{color:var(--foreground);font-weight:550}.night-settings{display:flex;flex-wrap:wrap;gap:14px;align-items:end;margin:24px 0}label{display:grid;gap:8px;font-size:14px;color:var(--muted-foreground)}select{min-height:44px;background:var(--background);color:var(--foreground);border:1px solid var(--border);border-radius:4px;padding:10px 12px;font-size:16px;max-width:100%}.night-metrics{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:22px;padding-block:22px;margin:24px 0}.night-metrics span{font-size:16px;color:var(--muted-foreground)}.night-metrics strong{display:block;font-size:28px;font-weight:550;font-variant-numeric:tabular-nums;overflow-wrap:anywhere;margin-top:8px}.night-metrics small,.baseline-value small{font-size:16px;font-weight:400;color:var(--muted-foreground)}.night-metrics p{font-size:14px;line-height:1.7;color:var(--muted-foreground);margin-top:7px}.baseline{padding:22px;background:var(--secondary);border-left:3px solid var(--text-accent);margin:24px 0 36px}h3{font-size:16px;font-weight:550}.baseline-value{display:block;font-size:32px;font-weight:550;margin-top:12px;font-variant-numeric:tabular-nums}.baseline .hint:last-child{margin-bottom:0}.unavailable{font-size:16px;margin-top:14px;line-height:1.7}.note{font-size:16px;line-height:1.7;border-left:3px solid var(--text-accent);background:var(--secondary);padding:16px;margin-block:20px}.note p{margin-bottom:12px}.chart-heading{display:flex;gap:16px;flex-wrap:wrap;align-items:center;justify-content:space-between}.legend{display:flex;gap:24px;align-items:center;font-size:16px;margin:24px 0 8px}.legend span{display:flex;gap:8px;align-items:center}.legend i{width:12px;height:4px;background:var(--data-import)}.legend .export{background:var(--data-export)}.legend small{margin-left:auto;color:var(--muted-foreground)}.chart{min-width:0;width:100%}.chart :global(.lc-axis text){fill:var(--muted-foreground);font-family:'Geist Variable',sans-serif;stroke:none;stroke-width:0;font-variant-numeric:tabular-nums}.night-pages{display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap;margin:20px 0}.night-pages span{font-size:14px;color:var(--muted-foreground)}:global(.night-table){margin-top:32px}.scroll{max-width:100%;overflow-x:auto}table{border-collapse:collapse;width:100%;font-size:14px;font-variant-numeric:tabular-nums}th,td{text-align:right;white-space:nowrap;padding:14px 12px;border-bottom:1px solid var(--border)}th{font-weight:500;color:var(--muted-foreground)}th:first-child{text-align:left}td small,th small{display:block;font-size:14px;line-height:1.7;color:var(--muted-foreground)}.empty{font-size:16px;line-height:1.8;padding:24px 0}a{color:var(--text-accent);text-decoration:underline;text-underline-offset:3px}@media(max-width:600px){.night-metrics{grid-template-columns:repeat(2,minmax(0,1fr));gap:20px}.night-metrics>div:last-child{grid-column:1/-1}.night-metrics strong{font-size:25px}.night-settings label{flex:1;min-width:120px}.night-settings :global(button){width:100%}.baseline{padding:16px}.chart-heading label{width:100%}.night-pages{justify-content:center}.night-pages span{order:3;flex-basis:100%;text-align:center}}

</style>
