<script lang="ts">
 import { ChartCore, Svg, Axis, Grid, Spline, Points } from 'layerchart/svg';
 import { scaleBand } from 'd3-scale';
 import type { PeriodAnalytics } from '#lib/types/energy.js';
 import { metricLabel, utcOffset } from '#lib/charts/daily.js';
 let { result, mode }: { result:PeriodAnalytics; mode:'energy'|'power'|'net' }=$props();
 let data=$derived(result.buckets.map((bucket,i)=>{
  const a=bucket.series.find(s=>s.quantity==='energy'&&s.direction==='import')?.analysis.available;
  const b=bucket.series.find(s=>s.quantity==='energy'&&s.direction==='export')?.analysis.available;
  const first=mode==='energy'?a?.energyKwh:mode==='power'?a?.averagePowerKw:bucket.energyBalance.available.netImportKwh;
  const second=mode==='energy'?b?.energyKwh:mode==='power'?a?.maximumPowerKw:null;
  return {x:String(i),bucket,first:first==null?null:Number(first),second:second==null?null:Number(second),firstExact:first??null,secondExact:second??null};
 }));
 let values=$derived(data.flatMap(d=>[d.first,d.second]).filter((n):n is number=>n!==null));
 let minimum=$derived(Math.min(0,...values)),maximum=$derived(Math.max(0,...values));
 let domain=$derived([minimum<0?minimum*1.08:0,maximum>0?maximum*1.08:minimum<0?0:1]);
 let firstColor=$derived(mode==='power'?'var(--data-average)':'var(--data-import)');
 let secondColor=$derived(mode==='power'?'var(--data-peak)':'var(--data-export)');
 let unit=$derived(mode==='power'?'kW':'kWh');
 let labels=$derived(mode==='energy'?['Odjem','Oddaja']:mode==='power'?['Povprečna moč','Najvišja 15-minutna moč']:['Neto odjem']);
 let ticks=$derived(data.filter((_,i)=>i%Math.max(1,Math.ceil(data.length/6))===0||i===data.length-1).map(d=>d.x));
 const dateLabel=(utc:string,resolution:string)=>new Intl.DateTimeFormat('sl-SI',{timeZone:'Europe/Ljubljana',...(resolution==='month'?{month:'short',year:'2-digit'}:resolution==='hour'?{day:'numeric',month:'numeric',hour:'2-digit',minute:'2-digit'}:{day:'numeric',month:'numeric'})}).format(new Date(utc));
</script>
<div class="legend"><span><i style:background={firstColor}></i>{mode==='net'?'Presežek odjema (+)':labels[0]}</span>{#if mode!=='net'}<span><i style:background={secondColor}></i>{labels[1]}</span>{:else}<span><i style:background="var(--data-export)"></i>Presežek oddaje (−)</span>{/if}<small>{unit}</small></div>
<div class="chart" role="img" aria-label={`${labels.join(' in ')} po časovnih skupinah v ${unit}. Natančne vrednosti in pokritost so v tabeli pod grafom.`}>
 <ChartCore {data} x="x" y="first" xScale={scaleBand().padding(0.25)} xDomain={data.map(d=>d.x)} yDomain={domain} yNice={false} height={320} motion="none" padding={{top:16,right:24,bottom:68,left:65}} tooltipContext={false}>
  {#snippet children({context})}
   <Svg>
    <Grid y={{stroke:'var(--border)',strokeWidth:0.6}} />
    {#if mode==='power'}
     <Spline y="first" defined={(d:{first:number|null})=>d.first!==null} stroke={firstColor} strokeWidth={2} motion="none" />
     <Spline y="second" defined={(d:{second:number|null})=>d.second!==null} stroke={secondColor} stroke-dasharray="5 4" strokeWidth={2} motion="none" />
     <Points data={data.filter(d=>d.first!==null)} y="first" r={2.5} fill={firstColor} />
     <Points data={data.filter(d=>d.second!==null)} y="second" r={2.5} fill={secondColor} />
    {:else}
     {#each data as d (d.x)}
      {@const x=context.xScale(d.x)??0}{@const width=(context.xScale.bandwidth?.()??0)}
      {#each (mode==='energy'?[d.first,d.second]:[d.first]) as value,j}
       {#if value!==null}
        <rect x={x+(mode==='energy'?j*width/2:0)} y={Math.min(context.yScale(0),context.yScale(value))} width={mode==='energy'?width/2:width} height={Math.max(value===0?1:0,Math.abs(context.yScale(value)-context.yScale(0)))} fill={mode==='net'&&value<0?'var(--data-export)':j===0?firstColor:secondColor} opacity={d.bucket.energyBalance.complete?1:0.55}>
         <title>{d.bucket.label} · {labels[j]}: {metricLabel(j===0?d.firstExact:d.secondExact,6)} {unit}</title>
        </rect>
       {/if}
      {/each}
     {/each}
    {/if}
    <Axis placement="left" ticks={5} format={n=>new Intl.NumberFormat('sl-SI',{maximumFractionDigits:2}).format(n)} tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:12}} />
    <Axis placement="bottom" tickMultiline {ticks} format={x=>dateLabel(data[Number(x)].bucket.startUtc,result.resolution)+(result.resolution==='hour'?'\n'+utcOffset(Date.parse(data[Number(x)].bucket.startUtc)):'')} tickOcclusion tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:12}} />
   </Svg>
  {/snippet}
 </ChartCore>
</div>
<style>
 .chart{min-width:0;width:100%;color:var(--muted-foreground)}
 .chart :global(.lc-axis text){fill:var(--muted-foreground);font-family:'Geist Variable',sans-serif;font-weight:400;font-variant-numeric:tabular-nums;stroke:none;stroke-width:0}
 .legend{display:flex;flex-wrap:wrap;gap:12px 24px;align-items:center;font-size:13px;margin:18px 0 8px}
 .legend span{display:flex;align-items:center;gap:8px}.legend i{width:12px;height:4px;background:var(--chart-line)}.legend small{color:var(--muted-foreground);margin-left:auto}
</style>
