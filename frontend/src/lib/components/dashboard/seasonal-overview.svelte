<script lang="ts">
 import DetailDialog from '#lib/components/ui/detail-dialog.svelte';
 import {untrack} from 'svelte';
 import { getSeasonalAnalytics } from '#lib/api/client.js';
 import { metricLabel } from '#lib/charts/daily.js';
 import type {SeasonalAnalytics} from '#lib/types/energy.js';
 import {ChartCore,Svg,Grid,Axis} from 'layerchart/svg';
 import {scaleBand} from 'd3-scale';
 import {Button} from '#lib/components/ui/button/index.js';
 let {meterId,from,to}:{meterId:number;from:string;to:string}=$props();
 let result=$state.raw<SeasonalAnalytics|null>(null),loading=$state(false),error=$state(''),retry=$state(0);
 let selectedYear=$state(untrack(()=>to.slice(0,4))),scope=$state<'selected'|'year'>('selected'),appliedYear=$state('');
 let mode=$state<'energy'|'net'|'daily'>('energy');
 const compareModule=()=>import('./season-year-comparison.svelte');
 let comparisonOpen=$state(false);
 let range=$derived(scope==='year'?{from:`${Number(appliedYear)-1}-12-01`,to:`${appliedYear}-11-30`}:{from,to});
 let data=$derived(result?.seasons.map((s,index)=>{
  const i=s.summary.series.find(s=>s.quantity==='energy'&&s.direction==='import')!.analysis.available.energyKwh;
  const e=s.summary.series.find(s=>s.quantity==='energy'&&s.direction==='export')!.analysis.available.energyKwh;
  const a=mode==='energy'?i:mode==='daily'?s.dailyAverage.importKwh:s.summary.energyBalance.available.netImportKwh;
  const b=mode==='energy'?e:mode==='daily'?s.dailyAverage.exportKwh:null;
  return {x:String(index),season:s,first:a===null?null:Number(a),second:b===null?null:Number(b)};
 })??[]);
 let values=$derived(data.flatMap(d=>[d.first,d.second]).filter((v):v is number=>v!==null));
 let minimum=$derived(Math.min(0,...values)),maximum=$derived(Math.max(0,...values));
 function yearView(){const y=Number(selectedYear);if(!/^\d{4}$/.test(selectedYear)||y<1001||y>9999){error='Izberite leto med 1001 in 9999.';return;}appliedYear=selectedYear;scope='year';retry+=1;}
 $effect(()=>{
  const id=meterId,first=range.from,last=range.to;void retry;
  const controller=new AbortController();result=null;error='';loading=true;
  void getSeasonalAnalytics(id,first,last,fetch,controller.signal).then(d=>{if(!controller.signal.aborted)result=d;})
   .catch((e:unknown)=>{if(!controller.signal.aborted)error=e instanceof Error?e.message:'Sezon ni mogoče naložiti.';})
   .finally(()=>{if(!controller.signal.aborted)loading=false;});
  return ()=>controller.abort();
 });
</script>
<div class="seasonal-overview">
 <p class="hint">Pomlad: marec–maj · Poletje: junij–avgust · Jesen: september–november · Zima: december–februar. To so koledarske sezone, ne astronomske meje.</p>
 <form onsubmit={e=>{e.preventDefault();yearView();}}><label>Štiri sezone leta<input type="text" inputmode="numeric" required pattern={'[0-9]{4}'} bind:value={selectedYear} /></label><Button type="submit" disabled={loading}>Prikaži štiri sezone</Button><Button variant="outline" disabled={loading} onclick={()=>{scope='selected';retry+=1;}}>Uporabi izbrano obdobje</Button></form>
 {#if scope==='year'&&selectedYear!==appliedYear}<p class="hint">Za pregled novega leta izberite »Prikaži štiri sezone«.</p>{/if}
 <p class="hint">Pregled štirih sezon se začne 1. decembra prejšnjega leta in konča 30. novembra izbranega leta.</p>
 <div aria-live="polite">{#if loading}<p class="note">Računam sezonske povzetke …</p>{:else if error}<div class="note" role="alert"><p>{error}</p><Button variant="outline" onclick={()=>retry+=1}>Poskusi znova</Button></div>{/if}</div>
 {#if result}
  <h3>Sezonski pregled: {result.from}–{result.to}</h3>
  {#if result.seasons.some(s=>!s.complete)}<p class="note">Za nekatere letne čase je prikazan le delni seštevek. V tabeli lahko preverite, ali ste izbrali le del sezone ali pa v izbranem obdobju manjkajo meritve.</p>{/if}
  <div class="tabs" role="group" aria-label="Sezonski kazalnik">{#each [{key:'energy',label:'Odjem in oddaja · kWh'},{key:'net',label:'Neto odjem · kWh'},{key:'daily',label:'Na izbrani dan · kWh/dan'}] as tab}<button class:chosen={mode===tab.key} aria-pressed={mode===tab.key} onclick={()=>mode=tab.key as typeof mode}>{tab.label}</button>{/each}</div>
  <div class="legend"><span><i></i>{mode==='net'?'Presežek odjema (+)':'Odjem'}</span><span><i class="export"></i>{mode==='net'?'Presežek oddaje (−)':'Oddaja'}</span><small>{mode==='daily'?'kWh/dan':'kWh'}</small></div>
  <div class="chart-scroll"><div class="chart" style:min-width={data.length>5?`${data.length*115}px`:undefined} role="img" aria-label="Primerjava energije po letnih časih. Delne sezone so svetlejše. Podrobnosti so v tabeli spodaj.">
   <ChartCore {data} x="x" y="first" xScale={scaleBand().padding(0.3)} xDomain={data.map(d=>d.x)} yDomain={[minimum<0?minimum*1.08:0,maximum>0?maximum*1.08:minimum<0?0:1]} yNice={false} height={320} padding={{top:16,right:24,bottom:65,left:70}} motion="none" tooltipContext={false}>
    {#snippet children({context})}<Svg><Grid y={{stroke:'var(--border)',strokeWidth:0.6}} />
     {#each data as d}{@const x=context.xScale(d.x)??0}{@const width=context.xScale.bandwidth?.()??0}
      {#each mode==='net'?[d.first]:[d.first,d.second] as value,j}{#if value!==null}
       <rect x={x+(mode!=='net'?j*width/2:0)} y={Math.min(context.yScale(0),context.yScale(value))} width={mode==='net'?width:width/2} height={Math.max(value===0?1:0,Math.abs(context.yScale(value)-context.yScale(0)))} fill={mode==='net'&&value<0||j===1?'var(--data-export)':'var(--data-import)'} opacity={d.season.complete?1:0.5}><title>{d.season.label} · {d.season.complete?'Celotna sezona':'Delna sezona'} · {new Intl.NumberFormat('sl-SI',{maximumFractionDigits:3}).format(value)} {mode==='daily'?'kWh/dan':'kWh'}</title></rect>
      {/if}{/each}
     {/each}
     <Axis placement="left" ticks={5} format={n=>new Intl.NumberFormat('sl-SI',{maximumFractionDigits:1}).format(n)} tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:14}} />
     <Axis placement="bottom" format={x=>(data[Number(x)]?.season.label??'').replace(' ','\n')} tickMultiline tickOcclusion tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:14}} />
    </Svg>{/snippet}
   </ChartCore>
  </div></div>
  <p class="hint">Svetlejši stolpci označujejo nepopolne sezone, prazno polje pa pomeni, da vrednost ni na voljo. Različno dolge sezone lažje primerjate po dnevnem povprečju. Za vsako smer ga prikažemo, ko so meritve za izbrane dni popolne. Neto odjem je razlika med prevzeto in oddano energijo v kWh. Za finančni rezultat potrebujete še cene. Na manjšem zaslonu lahko graf in tabelo pomaknete levo ali desno.</p>
  <DetailDialog class="season-table" title="Tabela sezonskih podatkov" wide>  <div class="scroll"><table><thead><tr><th>Sezona</th><th>Odjem (kWh)</th><th>Oddaja (kWh)</th><th>Neto (kWh)</th><th>Na dan odjem / oddaja (kWh/dan)</th><th>Pokritost odjem / oddaja</th><th>Stanje</th></tr></thead><tbody>
   {#each result.seasons as s}{@const i=s.summary.series.find(v=>v.quantity==='energy'&&v.direction==='import')!.analysis}{@const e=s.summary.series.find(v=>v.quantity==='energy'&&v.direction==='export')!.analysis}
    <tr><th scope="row">{s.label}<small>Izbrani dnevi: {s.from}–{s.to}</small><small>Celotna sezona: {s.seasonFrom}–{s.seasonTo}</small><small>{s.selectedDays}/{s.seasonDays} koledarskih dni</small></th><td title={i.available.energyKwh??''}>{metricLabel(i.available.energyKwh)}</td><td title={e.available.energyKwh??''}>{metricLabel(e.available.energyKwh)}</td><td title={s.summary.energyBalance.available.netImportKwh??''}>{metricLabel(s.summary.energyBalance.available.netImportKwh)}<small>Na izbrani dan: {metricLabel(s.dailyAverage.netImportKwh)} kWh</small><small>{s.summary.energyBalance.matchedIntervals}/{s.summary.energyBalance.expectedIntervals} skupnih intervalov</small></td><td>{metricLabel(s.dailyAverage.importKwh)} / {metricLabel(s.dailyAverage.exportKwh)}</td><td>{i.coverage.usableIntervals}/{i.coverage.expectedIntervals}<br />{e.coverage.usableIntervals}/{e.coverage.expectedIntervals}<small>Izbrani del · pričakovani intervali za celotno sezono: {s.expectedSeasonIntervals}</small></td><td>{s.complete?'Celotna sezona s popolno pokritostjo':s.calendarPartial?'Izbran del sezone':'Nepopolni podatki'}{#if i.coverage.status!=='complete'||e.coverage.status!=='complete'}<small>Nekateri intervali manjkajo ali niso uporabni</small>{/if}{#if i.coverage.annotatedIntervals>0||e.coverage.annotatedIntervals>0}<small>Oznake kakovosti: {i.coverage.annotatedIntervals} / {e.coverage.annotatedIntervals}</small>{/if}</td></tr>
   {/each}
  </tbody></table></div></DetailDialog>
  <p class="hint">Označene meritve ostajajo vključene; pomen oznak kakovosti še ni potrjen. Popolna pokritost pomeni prisotne uporabne intervale, ne potrjenega obračuna. Finančni pregled po potrjenih cenah in pogodbenem modelu je ločeno na voljo v zavihku Finance.</p>
 {/if}
 <DetailDialog class="year-comparison" bind:open={comparisonOpen} title="Primerjava istega letnega časa med leti" priority={result?.seasons.length?'important':'standard'} wide>{#if comparisonOpen}{#await compareModule()}<p class="hint">Pripravljam primerjavo …</p>{:then {default:SeasonYearComparison}}<SeasonYearComparison {meterId} year={Number(range.to.slice(0,4))}/>{:catch}<p role="alert">Primerjave ni mogoče naložiti. Osvežite stran.</p>{/await}{/if}</DetailDialog>
</div>
<style>
 .seasonal-overview{min-width:0}.hint{font-size:16px;line-height:1.7;color:var(--muted-foreground);margin:14px 0}.note{font-size:16px;line-height:1.7;background:var(--secondary);border-left:3px solid var(--text-accent);padding:14px 18px;margin:18px 0}form{display:flex;flex-wrap:wrap;gap:12px;align-items:end}label{display:grid;gap:7px;font-size:16px;color:var(--muted-foreground)}input{max-width:100%;width:140px;min-height:44px;background:var(--background);color:var(--foreground);border:1px solid var(--border);border-radius:var(--radius);padding:9px 12px}form :global(button){min-height:44px}h3{font-size:16px;font-weight:550;margin:24px 0 16px}.tabs{display:flex;gap:8px;flex-wrap:wrap}.tabs button{font-size:16px;color:var(--muted-foreground);padding:10px 12px;min-height:44px;cursor:pointer;border-bottom:2px solid transparent}.tabs .chosen{border-color:var(--text-accent);color:var(--foreground)}.legend{display:flex;gap:24px;flex-wrap:wrap;margin:20px 0;font-size:16px}.legend span{display:flex;align-items:center;gap:8px}.legend i{width:16px;height:4px;background:var(--data-import)}.legend .export{background:var(--data-export)}.legend small{margin-left:auto;color:var(--muted-foreground)}.chart-scroll,.scroll{max-width:100%;overflow-x:auto}.chart{width:100%;min-width:600px}.chart :global(.lc-axis text){fill:var(--muted-foreground);font-family:'Geist Variable',sans-serif;stroke:none;stroke-width:0;font-variant-numeric:tabular-nums}table{width:100%;border-collapse:collapse;font-size:16px;font-variant-numeric:tabular-nums}th,td{text-align:right;white-space:nowrap;padding:14px 12px;border-bottom:1px solid var(--border)}th{font-weight:500}th:first-child{text-align:left}td small,th small{display:block;color:var(--muted-foreground);font-size:14px;font-weight:400;white-space:normal}
:global(.season-table){margin-top:24px;border-top:1px solid var(--border)}
:global(.year-comparison){margin-top:32px}
</style>
