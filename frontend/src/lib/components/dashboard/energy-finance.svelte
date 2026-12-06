<script lang="ts">
 import {onDestroy} from 'svelte';
 import {getEnergyFinance} from '#lib/api/client.js';
 import {decimalLabel,metricLabel} from '#lib/charts/daily.js';
 import type {EnergyFinance} from '#lib/types/energy.js';
 import {Button} from '#lib/components/ui/button/index.js';
 import {ChartCore,Svg,Grid,Axis} from 'layerchart/svg';
 import {scaleBand} from 'd3-scale';
 let {meterId,from,to}:{meterId:number;from:string;to:string}=$props();
 let model=$state(''),importPrice=$state(''),exportPrice=$state(''),confirmed=$state(false);
 let result=$state.raw<EnergyFinance|null>(null),loading=$state(false),error=$state('');
 let controller:AbortController|undefined;
 let appliedImport=$state(''),appliedExport=$state('');
 const price=(v:string)=>v.trim().replace(',','.');
 const euro=(v:string|null)=>v===null?'—':`${decimalLabel(v)} €`;
 let dirty=$derived(result&&(price(importPrice)!==appliedImport||price(exportPrice)!==appliedExport||!confirmed));
 let data=$derived(result?.valuation.status==='ready'?[{label:'Strošek odjema',value:-Number(result.valuation.importCostEur),exact:result.valuation.importCostEur!},{label:'Vrednost oddaje',value:Number(result.valuation.exportValueEur),exact:result.valuation.exportValueEur!},{label:'Saldo energije',value:Number(result.valuation.balanceEur),exact:result.valuation.balanceEur!}]:[]);
 let low=$derived(Math.min(0,...data.map(d=>d.value))),high=$derived(Math.max(0,...data.map(d=>d.value)));
 async function calculate(){
  controller?.abort();const abort=new AbortController();controller=abort;result=null;loading=true;error='';const importRate=price(importPrice),exportRate=price(exportPrice);
  try{const d=await getEnergyFinance(meterId,from,to,importRate,exportRate,confirmed,fetch,abort.signal);if(!abort.signal.aborted){result=d;appliedImport=importRate;appliedExport=exportRate;}}
  catch(e){if(!abort.signal.aborted)error=e instanceof Error?e.message:'Finančnega pregleda ni mogoče izračunati.';}
  finally{if(!abort.signal.aborted)loading=false;}
 }
 $effect(()=>{if(model!=='separateEnergy'){controller?.abort();result=null;loading=false;error='';confirmed=false;}});
 onDestroy(()=>controller?.abort());
</script>
<div class="energy-finance">
 <p class="hint">Obdobje: {from}–{to}. Informativno vrednotenje samo energije, brez DDV, omrežnine, prispevkov, trošarine in drugih pogodbenih postavk. Ceni vnesi iz pogodbe; izračun ju ne pridobi sam.</p>
 <form onsubmit={e=>{e.preventDefault();if(model==='separateEnergy')void calculate();}}>
  <label><span id="finance-model-label">Način vrednotenja</span><select aria-labelledby="finance-model-label" required bind:value={model}><option value="">Izberi model</option><option value="separateEnergy">Ločen obračun odjema in oddaje</option><option value="netting">Letno netiranje</option><option value="other">Več tarif ali druga pogodba</option></select></label>
  {#if model==='separateEnergy'}
   <div class="prices"><label>Cena odjema (€/kWh brez DDV)<input type="text" inputmode="decimal" required pattern={'[0-9]{1,6}([.,][0-9]{1,6})?'} bind:value={importPrice} /></label><label>Cena oddaje (€/kWh brez DDV)<input type="text" inputmode="decimal" required pattern={'[0-9]{1,6}([.,][0-9]{1,6})?'} bind:value={exportPrice} /></label></div>
   <p class="hint">Cena oddaje mora biti znana. Če za oddano energijo ni plačila, izrecno vnesi 0. Podprti sta nenegativni enotni ceni z največ šestimi decimalnimi mesti.</p>
   <label class="confirm"><input type="checkbox" required bind:checked={confirmed} /><span>Potrjujem, da pogodba ločeno vrednoti prevzeto in oddano energijo ter da vneseni enotni ceni brez DDV veljata za celotno izbrano obdobje.</span></label>
   <Button type="submit" disabled={loading}>Izračunaj vrednost energije</Button>
  {:else if model}<p class="note">Ta model še ni podprt. Letnega netiranja, več tarif, spremenljivih cen in pravil vrednotenja presežkov ne smemo zamenjati z ločenim obračunom. Za takšno pogodbo finančnega rezultata še ne izračunamo.</p>{/if}
 </form>
 <p class="hint">Cene veljajo za ta izračun in se ne shranijo v profil. Izračun je ocena po vnesenih cenah, ne račun dobavitelja ali donosnost naložbe.</p>
 {#if dirty}<p class="note">Cene ali potrditev so spremenjene. Spodnji rezultat velja za prej potrjene vrednosti; za posodobitev ponovno izračunaj.</p>{/if}
 <div aria-live="polite">{#if loading}<p class="note">Vrednotim energijo …</p>{:else if error}<p class="note" role="alert">{error} Preveri vnose in poskusi znova.</p>{/if}</div>
 {#if result}
  <h3>Uporabljeni ceni: odjem {decimalLabel(result.importPriceEurKwh)} €/kWh · oddaja {decimalLabel(result.exportPriceEurKwh)} €/kWh</h3>
  {#if result.summary.series.some(s=>s.quantity==='energy'&&s.analysis.coverage.annotatedIntervals>0)}<p class="note">Vključene so tudi označene meritve. Pomen oznak kakovosti še ni potrjen; vrednotenje ostaja informativno.</p>{/if}
  {#if result.valuation.status==='incomplete'}<p class="note">Za izbrano obdobje ni popolne pokritosti odjema, oddaje in skupnih intervalov. Denarnih zneskov ne prikazujemo, da delnih podatkov ne bi razumel kot rezultat celotnega obdobja.</p>{:else}
   <div class="metrics"><div><span>Strošek prevzete energije</span><strong>{euro(result.valuation.importCostEur)}</strong></div><div><span>Vrednost oddane energije</span><strong>{euro(result.valuation.exportValueEur)}</strong></div><div><span>Saldo energije · oddaja − odjem</span><strong class:positive={result.valuation.direction==='positive'} class:negative={result.valuation.direction==='negative'}>{euro(result.valuation.balanceEur)}</strong></div></div>
   <p class="hint">Pozitivni saldo pomeni, da vrednost oddane energije presega strošek prevzete energije. Negativni pomeni nasprotno. Drugi stroški niso vključeni.</p>
   <div class="chart" role="img" aria-label="Informativni strošek odjema, vrednost oddaje in saldo energije v evrih brez drugih postavk. Negativno je rdeče, pozitivno zeleno. Natančni zneski so v tabeli.">
    <ChartCore {data} x="label" y="value" xScale={scaleBand().padding(0.5)} xDomain={data.map(d=>d.label)} yDomain={[low<0?low*1.12:0,high>0?high*1.12:low<0?0:1]} yNice={false} height={280} padding={{top:16,right:15,bottom:62,left:65}} motion="none" tooltipContext={false}>
     {#snippet children({context})}<Svg><Grid y={{stroke:'var(--border)',strokeWidth:0.6}} />
      {#each data as d}<rect x={context.xScale(d.label)??0} width={context.xScale.bandwidth?.()??0} y={Math.min(context.yScale(0),context.yScale(d.value))} height={Math.max(d.value===0?1:0,Math.abs(context.yScale(d.value)-context.yScale(0)))} fill={d.value>0?'var(--data-positive)':d.value<0?'var(--data-negative)':'var(--muted-foreground)'}><title>{d.label}: {euro(d.exact)}</title></rect>{/each}
      <Axis placement="left" ticks={5} format={n=>`${new Intl.NumberFormat('sl-SI',{maximumFractionDigits:2}).format(n)} €`} tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:12}} />
      <Axis placement="bottom" format={s=>String(s).replace(' ','\n')} tickMultiline tickOcclusion tickMarks={false} tickLabelProps={{stroke:'none',strokeWidth:0,fontSize:12}} />
     </Svg>{/snippet}
    </ChartCore>
   </div>
  {/if}
  <div class="scroll"><table><thead><tr><th>Postavka</th><th>Energija</th><th>Uporabljena cena</th><th>Znesek brez DDV</th><th>Pokritost</th></tr></thead><tbody>
   {#each result.summary.series.filter(s=>s.quantity==='energy') as s}<tr><th scope="row">{s.direction==='import'?'Prevzem iz omrežja':'Oddaja v omrežje'}</th><td title={s.analysis.available.energyKwh??''}>{metricLabel(s.analysis.available.energyKwh)} kWh</td><td>{decimalLabel(s.direction==='import'?result.importPriceEurKwh:result.exportPriceEurKwh)} €/kWh</td><td>{euro(s.direction==='import'?result.valuation.importCostEur:result.valuation.exportValueEur)}</td><td>{s.analysis.coverage.usableIntervals}/{s.analysis.coverage.expectedIntervals}</td></tr>{/each}
   <tr><th scope="row">Saldo energije</th><td colspan="2">Vrednost oddaje − strošek odjema</td><td>{euro(result.valuation.balanceEur)}</td><td>{result.summary.energyBalance.matchedIntervals}/{result.summary.energyBalance.expectedIntervals} skupnih</td></tr>
  </tbody></table></div>
  <p class="hint">Vsako od obeh postavk za izbrano obdobje zaokrožimo na cent po pravilu HalfEven, nato odštejemo prikazana zneska. To pravilo morda ni enako zaokroževanju tvojega dobavitelja. Tabelo na manjšem zaslonu pomakni vodoravno.</p>
 {/if}
 <p class="hint">O drugih sestavinah računa: <a href="https://www.agen-rs.si/-/obrazlozitev-racu-2" target="_blank" rel="noreferrer">Agencija za energijo — obrazložitev računa</a>.</p>
</div>
<style>
 .energy-finance{min-width:0}.hint{font-size:13px;line-height:1.7;color:var(--muted-foreground);margin:14px 0}.hint a{color:var(--text-accent);text-decoration:underline;text-underline-offset:3px}.note{font-size:13px;line-height:1.7;background:var(--secondary);border-left:3px solid var(--text-accent);padding:14px 18px;margin:18px 0}form{display:grid;gap:16px;justify-items:start}label{display:grid;gap:7px;min-width:0;max-width:100%;font-size:13px;color:var(--muted-foreground)}select,input[type=text]{min-height:44px;background:var(--background);color:var(--foreground);border:1px solid var(--border);border-radius:var(--radius);padding:9px 12px;max-width:100%;min-width:0}select{width:360px}.prices{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:18px;width:100%;max-width:650px}.confirm{display:flex;align-items:flex-start;gap:12px;max-width:720px;line-height:1.8;cursor:pointer}.confirm input{accent-color:var(--text-accent);width:18px;height:18px;flex-shrink:0;margin-top:3px}form :global(button){min-height:44px;white-space:normal}.metrics{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));border-block:1px solid var(--border);margin:24px 0}.metrics>div{padding:20px 12px;min-width:0}.metrics span{font-size:12px;color:var(--muted-foreground)}.metrics strong{display:block;font-size:clamp(20px,2.1vw,30px);font-weight:550;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}.positive{color:var(--data-positive)}.negative{color:var(--data-negative)}h3{font-size:14px;font-weight:500;line-height:1.7;margin-top:24px}.chart{min-width:0;width:100%}.chart :global(.lc-axis text){fill:var(--muted-foreground);font-family:'Geist Variable',sans-serif;stroke:none;stroke-width:0;font-variant-numeric:tabular-nums}.scroll{max-width:100%;overflow-x:auto}table{width:100%;border-collapse:collapse;font-size:13px;font-variant-numeric:tabular-nums}th,td{text-align:right;white-space:nowrap;padding:14px 12px;border-bottom:1px solid var(--border)}th{font-weight:500}th:first-child{text-align:left}@media(max-width:600px){.prices,.metrics{grid-template-columns:minmax(0,1fr)}.metrics>div{padding-left:0}select{width:100%}}
</style>
