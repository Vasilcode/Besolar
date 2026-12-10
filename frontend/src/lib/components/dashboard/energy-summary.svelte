<script lang="ts">
 import {metricLabel} from '#lib/charts/daily.js';
 import {balanceExplanation,energyStatus} from '#lib/charts/overview.js';
 import type {EnergyBalance,SeriesAnalysis} from '#lib/types/energy.js';
 let {imported,exported,balance,scope='day',onQuality}:{imported:SeriesAnalysis|null|undefined;exported:SeriesAnalysis|null|undefined;balance:EnergyBalance|null|undefined;scope?:'day'|'period';onQuality?:()=>void}=$props();
 let status=$derived(energyStatus(imported,exported,scope));
</script>
{#snippet dataStatus()}
 <div class="data-status" class:incomplete={!status.complete}>
  <p>{scope === 'day' && status.complete ? 'Vse meritve so na voljo.' : status.headline}</p>
  {#if onQuality}<button class="quality-link" onclick={onQuality}>Preveri meritve <span aria-hidden="true">↗</span></button>{/if}
 </div>
 {#if status.details.length}<ul class="data-details">{#each status.details as detail}<li>{detail}</li>{/each}</ul>{/if}
{/snippet}
<section class="energy-summary" class:day-summary={scope === 'day'} aria-label={scope==='day'?'Energetski povzetek':'Povzetek obdobja'}>
 {#if scope === 'period'}{@render dataStatus()}{/if}
 <div class="energy-values">
  <div><h2><i class="import" aria-hidden="true"></i>Iz omrežja ste prevzeli</h2><p class="amount" title={imported?.available.energyKwh??''}>{metricLabel(imported?.available.energyKwh)} <span>kWh</span></p>{#if imported&&imported.coverage.status!=='complete'}<p class="partial-label">Seštevek razpoložljivih meritev</p>{/if}</div>
  <div><h2><i class="export" aria-hidden="true"></i>V omrežje ste oddali</h2><p class="amount" title={exported?.available.energyKwh??''}>{metricLabel(exported?.available.energyKwh)} <span>kWh</span></p>{#if exported&&exported.coverage.status!=='complete'}<p class="partial-label">Seštevek razpoložljivih meritev</p>{/if}</div>
 </div>
 <p class="balance">{balanceExplanation(balance,scope)}</p>
 {#if scope === 'day'}{@render dataStatus()}{/if}
 <p class="meaning">Števec beleži energijo, ki jo prevzamete iz omrežja ali vanj oddate. Elektrika, ki jo doma proizvedete in sproti porabite, v teh številkah ni zajeta.</p>
 {#if status.annotated}<p class="annotations">Vključene so tudi meritve z oznako kakovosti. Pomen oznak še ni potrjen. Tudi označena meritev je lahko veljavna.</p>{/if}
</section>
<style>
 .energy-summary{background:var(--summary-background);padding:28px 32px;margin:28px 0 48px;min-width:0}.data-status{display:flex;align-items:flex-start;justify-content:space-between;gap:12px 24px;flex-wrap:wrap;font-size:16px;line-height:1.75}.data-status p{max-width:740px}.quality-link{color:var(--text-accent);font-size:15px;min-height:44px;text-decoration:underline;text-underline-offset:4px;cursor:pointer;flex-shrink:0;margin-top:-7px}.quality-link span{margin-left:6px}.data-status.incomplete p{font-weight:550}.data-details{display:grid;gap:8px;margin:12px 0 0;padding-left:20px;font-size:16px;line-height:1.75;color:var(--muted-foreground)}.energy-values{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:28px 48px;margin:28px 0 24px}.energy-values>div{min-width:0}h2{display:flex;align-items:center;gap:10px;font-size:16px;font-weight:450;line-height:1.6}i{display:inline-block;width:10px;height:10px;background:var(--data-import);flex-shrink:0}.export{background:var(--data-export)}.amount{font-size:clamp(34px,4.2vw,56px);font-weight:550;letter-spacing:-1.6px;line-height:1.2;font-variant-numeric:tabular-nums;margin-top:12px;overflow-wrap:anywhere}.amount span{font-size:18px;font-weight:400;letter-spacing:0;color:var(--muted-foreground);white-space:nowrap}.balance{font-size:18px;line-height:1.7;max-width:850px}.meaning,.annotations,.partial-label{font-size:16px;line-height:1.75;color:var(--muted-foreground);margin-top:12px}.annotations{margin-top:16px}.partial-label{font-size:14px}@media(max-width:600px){.energy-summary{padding:24px 20px;margin-block:24px 36px}.energy-values{gap:28px;grid-template-columns:minmax(0,1fr)}.amount{font-size:44px}.balance{font-size:17px}.quality-link{margin:0}.data-status{gap:8px}}

 .day-summary { margin: 0; padding: 22px 26px; border-radius: 6px; }
 .day-summary .energy-values { margin: 0 0 16px; }
 .day-summary .data-status { align-items: center; gap: 4px 20px; margin-top: 6px; }
 .day-summary .quality-link { margin: 0; }
 .day-summary .meaning { margin-top: 4px; max-width: 760px; }
 @media (max-width: 600px) {
  .day-summary { padding: 16px; }
  .day-summary .energy-values { gap: 14px; }
  .day-summary .energy-values > div {
   display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, auto);
   align-items: baseline; gap: 2px 12px;
  }
  .day-summary .amount { font-size: clamp(26px, 8vw, 36px); margin-top: 0; text-align: right; }
  .day-summary .amount span { font-size: 15px; }
  .day-summary .partial-label { grid-column: 1 / -1; margin-top: 2px; }
  .day-summary .amount { max-width: 46vw; }
 }
</style>
