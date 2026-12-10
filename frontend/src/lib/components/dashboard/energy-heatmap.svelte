<script lang="ts">
 import { getPeriodAnalytics, getPatternReport } from '#lib/api/client.js';
 import { decimalLabel, localTime, utcOffset, metricLabel } from '#lib/charts/daily.js';
 import { heatmapRows, heatmapWindow, heatLevel, shiftDate, type HeatCell } from '#lib/charts/heatmap.js';
 import type { PeriodAnalytics, PatternReport } from '#lib/types/energy.js';
 import { Button } from '#lib/components/ui/button/index.js';
 let { meterId, from, to }: { meterId:number; from:string; to:string } = $props();
 let direction = $state<'import'|'export'>('import');
 let anchor = $state('');
 let retry = $state(0);
 let result = $state.raw<PeriodAnalytics|null>(null);
 let loading = $state(false), error = $state('');
 let selectedKey = $state('');
 let historyEnabled=$state(false),historyLoading=$state(false),historyError=$state(''),historyRetry=$state(0);
 let history=$state.raw<PatternReport|null>(null);
 let historyDays=$derived(new Map(history?.days.map(d=>[d.date,d])??[]));
 const historyLabels={above:'nad primerjalnim razponom',below:'pod primerjalnim razponom',withinRange:'v primerjalnem razponu',incompleteCurrent:'nepopolne meritve',insufficientHistory:'premalo zgodovine',nonexistentHour:'ura ne obstaja',compared:'primerjava je na voljo'};
 const historical=(date:string,hour:number)=>historyDays.get(date)?.hours[hour][direction];
 let window = $derived(heatmapWindow(from,to,anchor||to));
 let rows = $derived(result ? heatmapRows(result,direction) : []);
 let cells = $derived(rows.flatMap(r=>r.hours.flat()));
 let maximum = $derived(Math.max(0,...cells.map(c=>Number(c.value??0))));
 let selected = $derived(cells.find(c=>c.key===selectedKey)??null);
 let activeKey = $derived(selected?.key??cells[0]?.key);
 const hours=Array.from({length:24},(_,i)=>i);
 const label=$derived(direction==='import'?'Odjem':'Oddaja');
 const dayLabel=(date:string)=>new Intl.DateTimeFormat('sl-SI',{day:'numeric',month:'numeric',year:'numeric',timeZone:'UTC'}).format(new Date(`${date}T00:00:00Z`));
 const hourLabel=(cell:HeatCell)=>`${localTime(cell.startUtc,true)} – ${localTime(cell.endUtc,true)}`;
 function description(cell:HeatCell,date:string,hour:number){
  const h=historyEnabled?historical(date,hour):null;
  return `${label}, ${dayLabel(date)}, ${hourLabel(cell)}: ${cell.value===null?'ni uporabnih meritev':decimalLabel(cell.value)+' kWh'}. Uporabni intervali: ${cell.coverage.usableIntervals} od ${cell.coverage.expectedIntervals}. Intervali z oznako kakovosti: ${cell.coverage.annotatedIntervals}.${h?` Zgodovinska primerjava: ${historyLabels[h.status]}.`:``}`;
 }
 function move(event:KeyboardEvent,cell:HeatCell){
  const index=cells.findIndex(c=>c.key===cell.key);
  let target:HeatCell|undefined;
  if(event.key==='ArrowRight')target=cells[index+1];
  else if(event.key==='ArrowLeft')target=cells[index-1];
  else if(event.key==='Home')target=cells[0];
  else if(event.key==='End')target=cells.at(-1);
  else if(event.key==='ArrowUp'||event.key==='ArrowDown'){
   const row=rows.findIndex(r=>r.hours.some(h=>h.some(c=>c.key===cell.key)));
   const hour=rows[row].hours.findIndex(h=>h.some(c=>c.key===cell.key));
   const offset=event.key==='ArrowUp'?-1:1;
   for(let r=row+offset;r>=0&&r<rows.length;r+=offset){
    const candidates=rows[r].hours[hour];
    target=candidates.find(c=>utcOffset(Date.parse(c.startUtc))===utcOffset(Date.parse(cell.startUtc)))??candidates[0];
    if(target)break;
   }
  }else return;
  event.preventDefault();
  if(target){selectedKey=target.key;document.getElementById(`heat-${target.key}`)?.focus();}
 }
 $effect(()=>{
  const id=meterId,first=window.from,last=window.to;void retry;
  const controller=new AbortController();result=null;selectedKey='';loading=true;error='';
  void getPeriodAnalytics(id,first,last,'hour',fetch,controller.signal).then(data=>{
   if(!controller.signal.aborted)result=data;
  }).catch((e:unknown)=>{
   if(!controller.signal.aborted)error=e instanceof Error?e.message:'Urnih meritev ni mogoče naložiti.';
  }).finally(()=>{if(!controller.signal.aborted)loading=false;});
  return ()=>controller.abort();
 });
 $effect(()=>{
  const id=meterId,a=window.from,b=window.to,enabled=historyEnabled;void historyRetry;
  const controller=new AbortController();history=null;historyError='';historyLoading=enabled;
  if(enabled)void getPatternReport(id,a,b,fetch,controller.signal).then(data=>{if(!controller.signal.aborted)history=data;}).catch((e:unknown)=>{if(!controller.signal.aborted)historyError=e instanceof Error?e.message:'Zgodovinske primerjave ni mogoče naložiti.';}).finally(()=>{if(!controller.signal.aborted)historyLoading=false;});
  return()=>controller.abort();
 });
 let selectedContext=$derived.by(()=>{for(const row of rows)for(let hour=0;hour<24;hour++)if(row.hours[hour].some(c=>c.key===selectedKey))return {date:row.date,hour,repeated:row.hours[hour].length>1};return null;});
 let selectedHistory=$derived(historyEnabled&&selectedContext?historical(selectedContext.date,selectedContext.hour):null);
</script>
<div class="heatmap">
 <div class="controls">
  <div class="directions" role="group" aria-label="Vsebina toplotnega zemljevida">
   <button class:chosen={direction==='import'} aria-pressed={direction==='import'} onclick={()=>direction='import'}>Odjem · kWh</button>
   <button class:chosen={direction==='export'} aria-pressed={direction==='export'} onclick={()=>direction='export'}>Oddaja · kWh</button>
  </div>
  <div class="paging" role="group" aria-label="Obdobje toplotnega zemljevida">
   <Button variant="outline" disabled={loading||window.from<=from} onclick={()=>anchor=shiftDate(window.from,-1)}>Prejšnji dnevi</Button>
   <Button variant="outline" disabled={loading||window.to>=to} onclick={()=>anchor=shiftDate(window.to,31)}>Naslednji dnevi</Button>
  </div>
 </div>
 <label class="history-toggle"><input type="checkbox" bind:checked={historyEnabled}/><span>Označi odstopanja od preteklih meritev</span></label>
 {#if historyEnabled}<div aria-live="polite">{#if historyLoading}<p class="hint">Preverjam odstopanja glede na osem predhodnih tednov …</p>{:else if historyError}<div class="message" role="alert"><p>{historyError}</p><Button variant="outline" onclick={()=>historyRetry++}>Poskusi primerjavo znova</Button></div>{:else if history}<p class="hint">Puščica ↑ pomeni, da je moč nad primerjalnim razponom, ↓ pa, da je pod njim. Za primerjavo uporabimo iste ure na isti dan v tednu v obdobju {history.referenceFrom}–{history.referenceTo}. Polje je lahko brez puščice tudi takrat, ko za primerjavo ni dovolj podatkov.</p>{/if}</div>{/if}
 <p class="range">{dayLabel(window.from)} – {dayLabel(window.to)}</p>
 <p class="hint">Vsako polje prikazuje energijo v eni uri. Naenkrat vidite največ 31 dni. Za starejše meritve izberite »Prejšnji dnevi«. Modra pomeni manj energije, rumena, oranžna in rdeča pa vse več. Lestvica se prilagodi prikazanim dnem in izbrani smeri.</p>
 <div aria-live="polite">{#if loading}<p class="message">Nalagam urne povzetke …</p>{:else if error}<div class="message" role="alert"><p>{error}</p><Button variant="outline" onclick={()=>retry+=1}>Poskusi znova</Button></div>{/if}</div>
 {#if result}
  <div class="legend" aria-label="Barvna lestvica">
   <span><i class="cell" data-level="0"></i>0 kWh</span>
   {#each [1,2,3,4,5] as level}<span><i class="cell" data-level={level}></i>{level===1?'Manj':level===5?`Več · do ${metricLabel(String(maximum),3)} kWh`:''}</span>{/each}
   <span><i class="cell missing"></i>Ni uporabnih podatkov</span>
   <span><i class="cell partial" data-level="2"></i>Delna pokritost</span>
   <span><i class="quality-dot"></i>Oznaka kakovosti</span>
  </div>
  <p class="hint">Izberite polje, da vidite urno vrednost. S tipko Tab se pomaknete na zemljevid, s puščicami pa med polji. Na manjšem zaslonu lahko zemljevid pomaknete levo ali desno.</p>
  <div class="scroll" role="region" aria-label="Toplotni zemljevid po dnevih in urah">
   <div class="matrix">
    <div class="row heading"><span class="day">Dan / ura</span>{#each hours as hour}<span>{String(hour).padStart(2,'0')}</span>{/each}</div>
    {#each rows as row (row.date)}
     <div class="row"><span class="day">{dayLabel(row.date)}</span>
      {#each row.hours as slot,hour}
       <div class:repeated={slot.length>1} class="slot">
        {#each slot as cell (cell.key)}
         <button id={`heat-${cell.key}`} class="cell" class:missing={cell.value===null} class:partial={cell.coverage.status==='partial'} class:selected={selectedKey===cell.key} data-level={heatLevel(cell.value,maximum)} aria-label={description(cell,row.date,hour)} aria-pressed={selectedKey===cell.key} tabindex={activeKey===cell.key?0:-1} onfocus={()=>selectedKey=cell.key} onclick={()=>selectedKey=cell.key} onkeydown={e=>move(e,cell)}>
          {#if historyEnabled&&['above','below'].includes(historical(row.date,hour)?.status??'')}<b class="pattern-marker" aria-hidden="true">{historical(row.date,hour)?.status==='above'?'↑':'↓'}</b>{/if}
          {#if cell.coverage.annotatedIntervals>0}<i class="quality-dot"></i>{/if}
          {#if slot.length>1}<span>{utcOffset(Date.parse(cell.startUtc))}</span>{/if}
         </button>
        {:else}<span class="not-applicable" title={`${row.date} ${String(hour).padStart(2,'0')}:00: ura ob premiku na poletni čas ne obstaja.`} aria-label={`${row.date} ${hour}:00: ura ne obstaja zaradi premika ure.`}>—</span>{/each}
       </div>
      {/each}
     </div>
    {/each}
   </div>
  </div>
  <div class="detail" aria-live="polite" aria-atomic="true">
   {#if selected}
    <strong>{label} · {rows.find(r=>r.hours.some(h=>h.some(c=>c.key===selected.key)))?.date}</strong>
    <p>{hourLabel(selected)}</p>
    <strong class="value">{selected.value===null?'Ni uporabnih meritev':`${decimalLabel(selected.value)} kWh`}</strong>
    <p>Uporabni intervali: {selected.coverage.usableIntervals}/{selected.coverage.expectedIntervals}. Prejeti intervali: {selected.coverage.receivedIntervals}/{selected.coverage.expectedIntervals}. Oznake kakovosti: {selected.coverage.annotatedIntervals}.</p>
    {#if selectedHistory}<p class="history-detail">Primerjava s preteklimi meritvami: {historyLabels[selectedHistory.status]}. Mediana: {metricLabel(selectedHistory.referencePowerKw)} kW. Razlika: {metricLabel(selectedHistory.differencePowerKw)} kW. Uporabljeni dnevi iz preteklih tednov: {selectedHistory.referenceSampleDays} od 8.{#if selectedContext?.repeated} Primerjava zajema obe ponovitvi te lokalne ure skupaj.{/if}</p>{/if}
    {#if selected.coverage.status==='partial'}<p>Za to uro nimamo vseh uporabnih meritev. Seštevek zajema le intervale z uporabnimi odčitki.</p>{/if}
    {#if selected.coverage.annotatedIntervals>0}<p>Označene meritve so vključene. Pomen oznak kakovosti še ni potrjen.</p>{/if}
   {:else}<p>Izberite uro, da vidite količino energije in število uporabnih meritev.</p>{/if}
  </div>
  <p class="hint">Ure so prikazane po lokalnem času (Europe/Ljubljana). Jeseni ima vsaka ponovitev ure svoje polje s pripadajočim odmikom od GMT. Spomladi pomišljaj označuje preskočeno uro, za katero meritev ne pričakujemo. Urne vsote izračuna strežnik v Rustu iz 15-minutnih meritev.</p>
 {/if}
</div>
<style>
 .heatmap{min-width:0}.controls{display:flex;justify-content:space-between;align-items:center;gap:14px;flex-wrap:wrap}.directions,.paging{display:flex;gap:8px;flex-wrap:wrap}.directions button{padding:10px 14px;min-height:44px;font-size:16px;border-bottom:2px solid transparent;cursor:pointer;color:var(--muted-foreground)}.directions .chosen{border-color:var(--text-accent);color:var(--foreground)}.paging :global(button){min-height:44px}.range{font-weight:550;margin:20px 0 8px;font-variant-numeric:tabular-nums}.hint{font-size:16px;line-height:1.7;color:var(--muted-foreground);margin:12px 0}.message{padding:16px;background:var(--secondary);font-size:16px}.legend{display:flex;gap:10px 14px;align-items:center;flex-wrap:wrap;font-size:14px;color:var(--muted-foreground);margin:20px 0}.legend>span{display:flex;align-items:center;gap:6px}.legend .cell{display:inline-block;width:18px;height:18px;min-height:0}.scroll{max-width:100%;overflow:auto;padding:12px 0}.matrix{min-width:900px}.row{display:grid;grid-template-columns:104px repeat(24,minmax(28px,1fr));gap:4px;align-items:stretch;margin-bottom:4px;min-height:32px}.heading{font-size:14px;color:var(--muted-foreground);text-align:center;min-height:22px;align-items:center}.day{position:sticky;left:0;z-index:1;background:var(--background);font-size:14px;display:flex;align-items:center;padding-right:6px;font-variant-numeric:tabular-nums}.slot{display:flex;gap:2px;min-width:0}.cell{position:relative;min-width:0;width:100%;min-height:32px;border:1px solid var(--border);border-radius:2px;background:var(--background)}button.cell{cursor:pointer}.cell[data-level="1"]{background:var(--heat-1)}.cell[data-level="2"]{background:var(--heat-2)}.cell[data-level="3"]{background:var(--heat-3)}.cell[data-level="4"]{background:var(--heat-4)}.cell[data-level="5"]{background:var(--heat-5)}.cell.missing{background:repeating-linear-gradient(135deg,var(--background),var(--background) 4px,var(--border) 4px,var(--border) 5px)}.cell.partial{border:2px dashed var(--foreground)}.cell.selected{outline:2px solid var(--foreground);outline-offset:1px;z-index:2}.quality-dot{display:block;width:5px;height:5px;background:var(--foreground);border:1px solid var(--background);border-radius:50%}.cell .quality-dot{position:absolute;top:2px;right:2px}.repeated{flex-direction:column}.repeated .cell{min-height:23px}.repeated .cell span{font-size:8px;background:var(--background);color:var(--foreground);padding:0 1px;white-space:nowrap}.not-applicable{display:flex;align-items:center;justify-content:center;flex:1;background:var(--secondary);color:var(--muted-foreground);font-size:14px}.detail{border-left:2px solid var(--border);padding:12px 16px;margin-top:18px;min-height:120px;font-size:16px;line-height:1.7;overflow-wrap:anywhere}.detail p{color:var(--muted-foreground);margin:4px 0}.detail strong{font-weight:550}.detail .value{font-size:18px;font-variant-numeric:tabular-nums}
.history-toggle{display:flex;align-items:center;gap:12px;font-size:16px;line-height:1.75;min-height:44px;margin:20px 0;cursor:pointer}.history-toggle input{width:20px;height:20px;accent-color:var(--text-accent);flex-shrink:0}.cell .pattern-marker{position:absolute;left:1px;bottom:1px;min-width:16px;line-height:18px;font-size:14px;background:var(--background);color:var(--foreground)}
</style>
