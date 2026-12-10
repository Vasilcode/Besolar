<script lang="ts">
 import type {DurationCurve,DurationPoint} from '#lib/types/energy.js';
 import {ChartCore,Svg,Axis,Grid} from 'layerchart/svg';
 let {result}:{result:DurationCurve}=$props();
 let data=$derived(result.series.flatMap(s=>s.points.map(p=>({percent:Number(p.percent),power:Number(p.powerKw)}))));
 let maximum=$derived(Math.max(0,...data.map(p=>p.power)));
 function path(points:DurationPoint[],x:(v:number)=>number,y:(v:number)=>number){
  if(!points.length)return '';
  return `M${x(0)},${y(Number(points[0].powerKw))}`+points.map((p,i)=>`${i?'V'+y(Number(p.powerKw)):''}H${x(Number(p.percent))}`).join('');
 }
</script>
    <div class="legend"><span><i></i>Iz omrežja</span><span><i class="export"></i>V omrežje</span>{#if Number(result.series[0].threshold.powerKw)<=maximum*1.08}<span><i class="threshold"></i>Analitični prag</span>{/if}<small>kW</small></div>
    {#if data.length}<div class="chart" role="img" aria-label="Krivulji prikazujeta, kolikšen delež časa z meritvami je povprečna moč dosegala ali presegala posamezno vrednost. Na vodoravni osi so odstotki, na navpični kilovati. Natančne vrednosti so v tabeli.">
     <ChartCore {data} x="percent" y="power" xDomain={[0,100]} yDomain={[0,maximum>0?maximum*1.08:1]} xNice={false} yNice={false} height={320} padding={{top:15,right:22,bottom:45,left:62}} motion="none" tooltipContext={false}>
      {#snippet children({context})}<Svg><Grid y={{stroke:'var(--border)',strokeWidth:0.6}}/>
       {#each result?.series??[] as s}<path d={path(s.points,v=>Number(context.xScale(v)),v=>Number(context.yScale(v)))} stroke={s.direction==='import'?'var(--data-import)':'var(--data-export)'} stroke-dasharray={s.direction==='export'?'5 4':undefined} stroke-width="2" fill="none"/>{/each}
       {#if Number(result.series[0].threshold.powerKw)<=maximum*1.08}<line x1={context.xScale(0)} x2={context.xScale(100)} y1={context.yScale(Number(result.series[0].threshold.powerKw))} y2={context.yScale(Number(result.series[0].threshold.powerKw))} stroke="var(--muted-foreground)" stroke-dasharray="3 4"><title>Analitični prag {result.series[0].threshold.powerKw} kW</title></line>{/if}
       <Axis placement="left" ticks={5} format={n=>new Intl.NumberFormat('sl-SI',{maximumFractionDigits:2}).format(n)} tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:14}}/>
       <Axis placement="bottom" ticks={[0,25,50,75,100]} format={n=>`${n} %`} tickOcclusion tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:14}}/>
      </Svg>{/snippet}
     </ChartCore></div>{:else}<p class="note">Ni uporabnih meritev za krivuljo trajanja.</p>{/if}
<style>
 .legend{display:flex;gap:24px;align-items:center;margin:20px 0;font-size:16px;flex-wrap:wrap}.legend span{display:flex;align-items:center;gap:8px}.legend i{width:18px;height:3px;background:var(--data-import)}.legend .export{background:repeating-linear-gradient(to right,var(--data-export) 0 5px,transparent 5px 8px)}.legend .threshold{background:repeating-linear-gradient(to right,var(--muted-foreground) 0 3px,transparent 3px 7px)}.legend small{color:var(--muted-foreground)}.chart{width:100%;min-width:0}.chart :global(.lc-axis text){fill:var(--muted-foreground);font-family:'Geist Variable',sans-serif;font-variant-numeric:tabular-nums;stroke:none;stroke-width:0}.note{font-size:16px;line-height:1.8;background:var(--secondary);border-left:3px solid var(--text-accent);padding:16px 20px;margin:20px 0}
</style>
