<script lang="ts">
 import {ChartCore,Svg,Grid,Axis} from 'layerchart/svg';
 import {scaleBand} from 'd3-scale';
 import type {FinancialRow} from '#lib/types/energy.js';
 import {decimalLabel} from '#lib/charts/daily.js';
 let {rows}:{rows:FinancialRow[]}=$props();
 let data=$derived(rows.map((r,index)=>({key:String(index),row:r,value:r.valuation?.balanceEur==null?null:Number(r.valuation.balanceEur)})));
 let values=$derived(data.flatMap(d=>d.value===null?[]:[d.value]));let low=$derived(Math.min(0,...values)),high=$derived(Math.max(0,...values));
</script>
{#if values.length}<div class="scroll"><div class="chart" style:min-width={rows.length>4?`${Math.max(560,rows.length*95)}px`:undefined} role="img" aria-label="Razlika med vrednostjo oddaje in stroškom prevzema po obdobjih, v evrih. Pozitivne zneske prikazuje zelena barva, negativne rdeča. Kjer znesek manjka, je graf prazen. Natančne vrednosti so v tabeli.">
 <ChartCore {data} x="key" y="value" xScale={scaleBand().padding(0.35)} xDomain={data.map(d=>d.key)} yDomain={[low<0?low*1.1:0,high>0?high*1.1:low<0?0:1]} yNice={false} height={300} padding={{top:15,right:22,bottom:75,left:60}} motion="none" tooltipContext={false}>
  {#snippet children({context})}<Svg><Grid y={{stroke:'var(--border)',strokeWidth:0.6}} />
   {#each data as d}{#if d.value!==null}<rect x={context.xScale(d.key)??0} width={context.xScale.bandwidth?.()??0} y={Math.min(context.yScale(0),context.yScale(d.value))} height={Math.max(d.value===0?1:0,Math.abs(context.yScale(d.value)-context.yScale(0)))} fill={d.value>0?'var(--data-positive)':d.value<0?'var(--data-negative)':'var(--muted-foreground)'} opacity={d.row.calendarPartial?0.65:1}><title>{d.row.label}: {decimalLabel(d.row.valuation!.balanceEur!)} € · {d.row.from}–{d.row.to}</title></rect>{/if}{/each}
   <Axis placement="left" ticks={5} format={n=>`${new Intl.NumberFormat('sl-SI',{maximumFractionDigits:0}).format(n)} €`} tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:14}} />
   <Axis placement="bottom" format={x=>(data[Number(x)]?.row.label??'').replace(' ','\n').replace('/','/\n')} tickMultiline tickOcclusion={rows.length>4} tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:14}} />
  </Svg>{/snippet}
 </ChartCore>
</div></div>{#if rows.length>4}<p class="scroll-hint">Za ogled drugih obdobij pomaknite graf levo ali desno.</p>{/if}{/if}
<style>.scroll-hint{font-size:14px;line-height:1.6;color:var(--muted-foreground);margin:8px 0 16px}.scroll{max-width:100%;overflow-x:auto}.chart{width:100%;min-width:0}.chart :global(.lc-axis text){fill:var(--muted-foreground);font-family:'Geist Variable',sans-serif;stroke:none;stroke-width:0;font-variant-numeric:tabular-nums}</style>
