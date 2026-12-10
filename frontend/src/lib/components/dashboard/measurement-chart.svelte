<script lang="ts">
 import {ChartCore,Svg,Axis,Grid} from 'layerchart/svg';
 import {scaleUtc} from 'd3-scale';
 import type {DailyMeasurement} from '#lib/types/energy.js';
 import {dailyIntervals,intervalClock,metricLabel,decimalLabel,type IntervalPoint} from '#lib/charts/daily.js';
 let {measurements,startUtc,endUtc,intervalMinutes,label,unit,quantity='energy',comparison,color='var(--data-import)',total=null,complete=false}:{
  measurements:DailyMeasurement[];startUtc:string;endUtc:string;intervalMinutes:number;label:string;unit:string|null;
  quantity?:'energy'|'power'|'unknown';comparison?:{measurements:DailyMeasurement[];label:string;total?:string|null;complete?:boolean};color?:string;total?:string|null;complete?:boolean;
 }=$props();
 let primary=$derived(dailyIntervals(measurements,startUtc,endUtc,intervalMinutes));
 let secondary=$derived(comparison?dailyIntervals(comparison.measurements,startUtc,endUtc,intervalMinutes):null);
 let clock=$derived(intervalClock(primary,endUtc));
 let selected=$state<number|null>(null);
 let active=$derived(selected===null?null:primary[Math.min(selected,primary.length-1)]??null);
 let other=$derived(selected===null?null:secondary?.[Math.min(selected,primary.length-1)]??null);
 let maximum=$derived(Math.max(0,...primary.map(p=>p.value??0),...(secondary?.map(p=>p.value??0)??[])));
 let ceiling=$derived(maximum>0?maximum*1.08:1);
 let start=$derived(Date.parse(startUtc)),end=$derived(Date.parse(endUtc));
 let padding=$derived({top:18,right:24,bottom:56,left:54});
 let data=$derived(primary.map(p=>({time:p.time,value:p.value})));
 let axisUnit=$derived(quantity==='energy'?`${unit??'kWh'} na ${intervalMinutes} minut`:unit??'Enota ni določena');
 const reason={missing:'Ni meritve',duplicate:'Podvojeni interval — izločen',invalid:'Neveljavna vrednost — izločena',usable:''};
 const valueText=(p:IntervalPoint|null)=>p?.row&&p.reason==='usable'?`${decimalLabel(p.row.value)} ${unit??''}`:p?reason[p.reason]:'Izberite interval';
 let spoken=$derived(active?`${clock.intervalLabel(active)}. ${label}: ${valueText(active)}.${comparison?` ${comparison.label}: ${valueText(other)}.`:''}`:'Izberite interval za natančne vrednosti.');
 $effect(()=>{void startUtc;void endUtc;void label;void measurements;selected=null;});
 function pointAt(event:PointerEvent){
  const bounds=event.currentTarget instanceof HTMLElement?event.currentTarget.getBoundingClientRect():null;
  if(!bounds||bounds.width<=padding.left+padding.right||!primary.length)return;
  const fraction=(event.clientX-bounds.left-padding.left)/(bounds.width-padding.left-padding.right);
  if(fraction<0||fraction>1)return;
  selected=Math.min(primary.length-1,Math.floor(fraction*primary.length));
 }
 function stepPath(points:IntervalPoint[],x:(n:number)=>number,y:(n:number)=>number){
  let path='',previous:IntervalPoint|null=null;
  for(const p of points){if(p.value===null){previous=null;continue;}path+=previous?`V${y(p.value)}H${x(p.end)}`:`M${x(p.time)},${y(p.value)}H${x(p.end)}`;previous=p;}
  return path;
 }
</script>

<div class="measurement-chart">
 <div class="legend" aria-label="Legenda in seštevki"><span><i style:background={color}></i>{label}{#if quantity==='energy'}<strong>{metricLabel(total)} {unit}</strong>{#if !complete}<small>delni seštevek</small>{/if}{/if}</span>{#if comparison}<span><i class="export"></i>{comparison.label}{#if quantity==='energy'}<strong>{metricLabel(comparison.total)} {unit}</strong>{#if !comparison.complete}<small>delni seštevek</small>{/if}{/if}</span>{/if}</div>
 <p class="axis-unit">{axisUnit}</p>
 <div class="plot" role="img" aria-label={`${label}${comparison?` in ${comparison.label}`:''} skozi dan. ${axisUnit}. Kjer je graf prekinjen, ni uporabne meritve. Posamezne vrednosti si lahko ogledate z drsnikom pod grafom ali v tabeli.`} onpointermove={event=>{if(event.pointerType==='mouse')pointAt(event);}} onpointerdown={pointAt}>
  <ChartCore {data} x="time" y="value" xScale={scaleUtc()} xDomain={[new Date(start),new Date(end)]} yDomain={[0,ceiling]} xNice={false} yNice={false} height={320} {padding} motion="none" tooltipContext={false}>
   {#snippet children({context})}
    {@const x=(n:number)=>context.xScale(new Date(n))}{@const y=(n:number)=>context.yScale(n)}
    <Svg>
     <Grid y={{stroke:'var(--border)',strokeWidth:0.6}}/>
     {#if active}<rect class="selection-band" x={x(active.time)} y={y(ceiling)} width={Math.max(1,x(active.end)-x(active.time))} height={y(0)-y(ceiling)} fill="var(--foreground)" opacity={0.06}/>{/if}
     {#each (secondary?[primary,secondary]:[primary]) as points,direction}
      {@const ink=direction===0?color:'var(--data-export)'}
      {#if quantity==='power'}<path class="power-step" d={stepPath(points,x,y)} fill="none" stroke={ink} stroke-width={2} stroke-dasharray={direction===1?'5 3':undefined}/>
      {:else}{#each points as p,index}{#if p.value!==null}
       {@const width=x(p.end)-x(p.time)}{@const groups=secondary?2:1}
       <rect class="energy-bar" data-interval={index} data-direction={direction} x={x(p.time)+direction*width/groups+0.3} y={y(p.value)} width={Math.max(0.5,width/groups-0.6)} height={Math.max(p.value===0?1:0,y(0)-y(p.value))} fill={ink} opacity={selected===null||selected===index?1:0.72}><title>{clock.intervalLabel(p)} · {direction===0?label:comparison?.label}: {p.row?decimalLabel(p.row.value):'—'} {unit}</title></rect>
      {/if}{/each}{/if}
     {/each}
     {#if active}<line x1={x((active.time+active.end)/2)} x2={x((active.time+active.end)/2)} y1={y(ceiling)} y2={y(0)} stroke="var(--foreground)" stroke-width={1} stroke-dasharray="3 4"/>{#if quantity==='power'}{#each [active,other] as point,j}{#if point?.value!=null}<circle cx={x((point.time+point.end)/2)} cy={y(point.value)} r={4} fill={j===0?color:'var(--data-export)'} stroke="var(--background)" stroke-width={2}/>{/if}{/each}{/if}{/if}
     <Axis placement="left" ticks={4} format={n=>new Intl.NumberFormat('sl-SI',{maximumFractionDigits:2}).format(n)} tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:14}}/>
     <Axis placement="bottom" ticks={clock.ticks.map(t=>new Date(t))} format={t=>clock.tickLabel(Number(t))} tickMultiline tickOcclusion tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:14,lineHeight:'18px'}}/>
    </Svg>
   {/snippet}
  </ChartCore>
 </div>
 <div class="interval-selection">
  <label><span id="interval-picker-label">Izberite {intervalMinutes}-minutni interval</span><input aria-labelledby="interval-picker-label" type="range" min="0" max={Math.max(0,primary.length-1)} step="1" value={selected??0} aria-valuetext={spoken} disabled={!primary.length} onfocus={()=>{if(selected===null)selected=0;}} oninput={event=>selected=Number(event.currentTarget.value)}/></label>
  <p class="instructions">Premaknite drsnik ali se dotaknite grafa. S tipkovnico uporabite puščici levo in desno.</p>
 </div>
 <div class="interval-readout" data-testid="reading-tooltip" aria-label="Vrednosti izbranega intervala">
  <p class="interval-time">{active?clock.intervalLabel(active):'Izberite interval za natančne vrednosti'}</p>
  <dl><div><dt><i style:background={color}></i>{label}</dt><dd>{valueText(active)}{#if active?.reason==='usable'&&active.row?.hasQualityFlags}<small>Prisotna oznaka kakovosti</small>{/if}</dd></div>{#if comparison}<div><dt><i class="export"></i>{comparison.label}</dt><dd>{valueText(other)}{#if other?.reason==='usable'&&other.row?.hasQualityFlags}<small>Prisotna oznaka kakovosti</small>{/if}</dd></div>{/if}</dl>
 </div>
 <p class="hint">Ničla pomeni, da je števec izmeril nič. Prazno mesto pomeni, da ni uporabnega odčitka. Ob ponovitvi ure ali spremembi časovnega zamika je ob uri naveden tudi odmik od GMT.</p>
</div>
<style>
 .measurement-chart{min-width:0}.legend{display:flex;flex-wrap:wrap;gap:16px 36px;margin:12px 0 24px;font-size:16px;line-height:1.75}.legend>span{display:flex;align-items:center;gap:10px;flex-wrap:wrap}.legend strong{font-weight:550;font-variant-numeric:tabular-nums}.legend small{font-size:14px;color:var(--muted-foreground)}i{display:inline-block;width:10px;height:10px;background:var(--data-import);flex-shrink:0}.export{background:var(--data-export)}.axis-unit{font-size:15px;color:var(--muted-foreground);margin-bottom:2px}.plot{min-width:0;width:100%;touch-action:pan-y}.plot :global(.lc-axis text){font-family:'Geist Variable',sans-serif;font-size:14px;fill:var(--muted-foreground);font-variant-numeric:tabular-nums;stroke:none;stroke-width:0;text-shadow:none}.interval-selection{max-width:760px;margin:8px 0 24px}.interval-selection label{display:grid;gap:6px;font-size:16px;line-height:1.75}input{width:100%;min-height:44px;accent-color:var(--text-accent);cursor:pointer}input:focus-visible{outline:2px solid var(--text-accent);outline-offset:3px}.instructions,.hint{font-size:16px;line-height:1.75;color:var(--muted-foreground);margin:8px 0 0}.interval-readout{max-width:850px;margin:20px 0 24px;padding:20px 0;border-block:1px solid var(--border)}.interval-time{font-size:18px;font-weight:550;line-height:1.7;margin-bottom:16px;font-variant-numeric:tabular-nums}dl{display:grid;gap:14px}dl>div{display:flex;align-items:start;justify-content:space-between;gap:20px;line-height:1.7;font-size:16px}dt{display:flex;align-items:center;gap:10px;color:var(--muted-foreground)}dd{text-align:right;font-size:18px;overflow-wrap:anywhere;min-width:0;font-variant-numeric:tabular-nums}dd small{display:block;color:var(--muted-foreground);font-size:14px;margin-top:4px}@media(max-width:600px){.legend{display:grid;gap:12px}.legend>span{gap:8px}.interval-readout dl>div{display:grid;gap:6px}dd{text-align:left;font-size:18px}.interval-time{font-size:17px}}
</style>
