<script lang="ts">
 import {metricLabel} from '#lib/charts/daily.js';
 import {balanceExplanation,energyStatus} from '#lib/charts/overview.js';
 import type {EnergyBalance,SeriesAnalysis} from '#lib/types/energy.js';
 let {imported,exported,balance,scope='day',loading=false,onQuality}:{imported:SeriesAnalysis|null|undefined;exported:SeriesAnalysis|null|undefined;balance:EnergyBalance|null|undefined;scope?:'day'|'period';loading?:boolean;onQuality?:()=>void}=$props();
 let status=$derived(energyStatus(imported,exported,scope));
</script>
<section class="energy-summary" aria-label={scope==='day'?'Energetski povzetek':'Povzetek obdobja'} aria-busy={loading}>
 <div class="data-status" class:incomplete={!loading&&!status.complete}>
  <p>{loading?'Pripravljam pregled meritev …':status.headline}</p>
  {#if !loading&&onQuality}<button class="quality-link" onclick={onQuality}>Preveri meritve <span aria-hidden="true">↗</span></button>{/if}
 </div>
 {#if !loading&&!status.complete&&status.details.length}<ul class="data-details">{#each status.details as detail}<li>{detail}</li>{/each}</ul>{/if}
 <div class="energy-values">
  <div><h2><i class="import" aria-hidden="true"></i>Iz omrežja ste prevzeli</h2><p class="amount" title={imported?.available.energyKwh??''}>{metricLabel(imported?.available.energyKwh)} <span>kWh</span></p>{#if imported&&imported.coverage.status!=='complete'}<p class="partial-label">Seštevek razpoložljivih meritev</p>{/if}</div>
  <div><h2><i class="export" aria-hidden="true"></i>V omrežje ste oddali</h2><p class="amount" title={exported?.available.energyKwh??''}>{metricLabel(exported?.available.energyKwh)} <span>kWh</span></p>{#if exported&&exported.coverage.status!=='complete'}<p class="partial-label">Seštevek razpoložljivih meritev</p>{/if}</div>
 </div>
 <p class="balance">{loading?'Razlika se prikaže po nalaganju meritev.':balanceExplanation(balance,scope)}</p>
 <p class="meaning">Prikazujemo izmenjavo z omrežjem. Poraba objekta in proizvodnja elektrarne sta lahko drugačni.</p>
 {#if !loading&&status.annotated}<p class="annotations">Vključene so tudi meritve z oznako kakovosti. Pomen oznak še ni potrjen; oznaka sama ne pomeni napake.</p>{/if}
</section>
<style>
 .energy-summary{background:var(--summary-background);padding:28px 32px;margin:28px 0 48px;min-width:0}.data-status{display:flex;align-items:flex-start;justify-content:space-between;gap:12px 24px;flex-wrap:wrap;font-size:16px;line-height:1.75}.data-status p{max-width:740px}.quality-link{color:var(--text-accent);font-size:15px;min-height:44px;text-decoration:underline;text-underline-offset:4px;cursor:pointer;flex-shrink:0;margin-top:-7px}.quality-link span{margin-left:6px}.data-status.incomplete p{font-weight:550}.data-details{display:grid;gap:8px;margin:12px 0 0;padding-left:20px;font-size:16px;line-height:1.75;color:var(--muted-foreground)}.energy-values{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:28px 48px;margin:28px 0 24px}.energy-values>div{min-width:0}h2{display:flex;align-items:center;gap:10px;font-size:16px;font-weight:450;line-height:1.6}i{display:inline-block;width:10px;height:10px;background:var(--data-import);flex-shrink:0}.export{background:var(--data-export)}.amount{font-size:clamp(34px,4.2vw,56px);font-weight:550;letter-spacing:-1.6px;line-height:1.2;font-variant-numeric:tabular-nums;margin-top:12px;overflow-wrap:anywhere}.amount span{font-size:18px;font-weight:400;letter-spacing:0;color:var(--muted-foreground);white-space:nowrap}.balance{font-size:18px;line-height:1.7;max-width:850px}.meaning,.annotations,.partial-label{font-size:16px;line-height:1.75;color:var(--muted-foreground);margin-top:12px}.annotations{margin-top:16px}.partial-label{font-size:14px}@media(max-width:600px){.energy-summary{padding:24px 20px;margin-block:24px 36px}.energy-values{gap:28px;grid-template-columns:minmax(0,1fr)}.amount{font-size:44px}.balance{font-size:17px}.quality-link{margin:0}.data-status{gap:8px}}
</style>
