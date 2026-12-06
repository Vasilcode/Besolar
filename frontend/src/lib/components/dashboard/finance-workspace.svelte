<script lang="ts">
 import {untrack,onDestroy} from 'svelte';
 import {getFinanceReport} from '#lib/api/client.js';
 import {decimalLabel,metricLabel} from '#lib/charts/daily.js';
 import type {FinanceReport,FinanceReportInput,PricePeriod} from '#lib/types/energy.js';
 import {Button} from '#lib/components/ui/button/index.js';
 import FinancialBalanceChart from './financial-balance-chart.svelte';
 let {meterId,from,to,active=true}:{meterId:number;from:string;to:string;active?:boolean}=$props();
 let model=$state<''|'separateEnergy'|'periodNetting'>('');
 let periods=$state<PricePeriod[]>(untrack(()=>[{from,to,importPriceEurKwh:'',exportPriceEurKwh:''}]));
 let confirmed=$state(false),billingConfirmed=$state(false),loading=$state(false),error=$state('');
 let result=$state.raw<FinanceReport|null>(null),pane=$state<'settings'|'summary'|'months'|'seasons'>('settings'),saved=$state('');
 let controller:AbortController|undefined;
 const normalize=(v:string)=>v.trim().replace(',','.');
 const euro=(v:string|null|undefined)=>v==null?'—':decimalLabel(v)+' €';
 const snapshot=()=>JSON.stringify({model,periods,confirmed,billingConfirmed});
 let dirty=$derived(result&&snapshot()!==saved);
 let rows=$derived(pane==='seasons'?result?.report.seasons:result?.report.months);
 const shift=(v:string,days:number)=>{const d=new Date(`${v}T00:00:00Z`);d.setUTCDate(d.getUTCDate()+days);return d.toISOString().slice(0,10);};
 function addPeriod(){const p=periods.at(-1)!;const days=(Date.parse(p.to)-Date.parse(p.from))/86400000+1;if(!Number.isFinite(days)||days<2||periods.length>=48){error='Za novo ceno mora zadnje obdobje zajemati vsaj dva dneva. Največ 48 cenovnih obdobij.';return;}const end=p.to;const start=shift(p.from,Math.floor(days/2));p.to=shift(start,-1);periods.push({from:start,to:end,importPriceEurKwh:'',exportPriceEurKwh:''});confirmed=false;}
 function removePeriod(){const end=periods.at(-1)!.to;periods.pop();periods.at(-1)!.to=end;confirmed=false;}
 async function calculate(){if(!model)return;controller?.abort();const abort=new AbortController();controller=abort;loading=true;error='';const state=snapshot();
  const input:FinanceReportInput={from,to,model,priceBasis:'excludingVat',pricePeriods:periods.map(p=>({...p,importPriceEurKwh:normalize(p.importPriceEurKwh),exportPriceEurKwh:normalize(p.exportPriceEurKwh)})),pricesConfirmed:confirmed,billingPeriodConfirmed:billingConfirmed};
  try{const d=await getFinanceReport(meterId,input,fetch,abort.signal);if(!abort.signal.aborted){result=d;saved=state;pane='summary';}}
  catch(e){if(!abort.signal.aborted)error=e instanceof Error?e.message:'Finančnega pregleda ni mogoče izračunati.';}
  finally{if(!abort.signal.aborted)loading=false;}
 }
 $effect(()=>{if(!active){controller?.abort();loading=false;}});
 onDestroy(()=>controller?.abort());
</script>
<div class="finance-workspace">
 <div class="local-nav" role="group" aria-label="Finančni prikaz">{#each [{key:'settings',label:'Cene in model'},{key:'summary',label:'Rezultat'},{key:'months',label:'Po mesecih'},{key:'seasons',label:'Po letnih časih'}] as item}<button class:chosen={pane===item.key} aria-pressed={pane===item.key} disabled={item.key!=='settings'&&!result} onclick={()=>pane=item.key as typeof pane}>{item.label}</button>{/each}</div>
 <p class="scope">{from}–{to} · Samo energija, brez DDV in drugih postavk računa.</p>
 {#if dirty}<p class="note">Cenik ali potrditve so spremenjeni. Rezultat še velja za zadnji potrjeni izračun.</p>{/if}
 {#if pane==='settings'}
  <h3>Cenovni model</h3><p class="hint">Vnesi podatke iz pogodbe. Izračun je informativen; ne vključuje omrežnine, prispevkov, trošarine, DDV ali drugih stroškov. Cenik ni shranjen v račun.</p>
  <form onsubmit={e=>{e.preventDefault();void calculate();}}>
   <label><span id="report-model-label">Način vrednotenja</span><select aria-labelledby="report-model-label" required bind:value={model} onchange={()=>{confirmed=false;billingConfirmed=false;}}><option value="">Izberi model</option><option value="separateEnergy">Ločen obračun odjema in oddaje</option><option value="periodNetting">Netiranje celotnega obračunskega obdobja</option></select></label>
   {#if model}
    <div class="price-list">{#each periods as p,i}<fieldset><legend>Cenovno obdobje {i+1}</legend><div class="price-grid">
     <label>Od<input type="date" min={from} max={to} required bind:value={p.from} aria-label={`Od – cenovno obdobje ${i+1}`} /></label><label>Do vključno<input type="date" min={from} max={to} required bind:value={p.to} aria-label={`Do – cenovno obdobje ${i+1}`} /></label>
     <label>{model==='periodNetting'?'Cena neto primanjkljaja':'Cena odjema'}<small>€/kWh brez DDV</small><input type="text" inputmode="decimal" required pattern={'[0-9]{1,6}([.,][0-9]{1,6})?'} bind:value={p.importPriceEurKwh} aria-label={`Cena odjema – obdobje ${i+1}`} /></label><label>{model==='periodNetting'?'Cena neto presežka':'Cena oddaje'}<small>€/kWh brez DDV</small><input type="text" inputmode="decimal" required pattern={'[0-9]{1,6}([.,][0-9]{1,6})?'} bind:value={p.exportPriceEurKwh} aria-label={`Cena oddaje – obdobje ${i+1}`} /></label>
    </div></fieldset>{/each}</div>
    <div class="row-actions">{#if model==='separateEnergy'}<Button variant="outline" onclick={addPeriod}>Dodaj spremembo cen</Button>{/if}{#if periods.length>1}<Button variant="ghost" onclick={removePeriod}>Združi zadnji obdobji</Button>{/if}</div>
    {#if model==='periodNetting'}<p class="note">Pri netiranju vrednotimo samo neto primanjkljaj ali neto presežek celotnega obdobja. Mesečnih in sezonskih denarnih rezultatov ne izračunamo samostojno. Za ta model je dovoljeno eno cenovno obdobje.</p><label class="check"><input type="checkbox" required bind:checked={billingConfirmed} /><span>Izbrana datuma sta celotno pogodbeno obračunsko obdobje. Poznam pravilo plačila neto presežka in ustrezni enotni ceni.</span></label>{/if}
    <p class="hint">Cenovna obdobja morajo biti zaporedna, brez vrzeli in prekrivanja. Neznana cena ni ničla: če oddaja oziroma neto presežek ni plačan, izrecno vnesi 0. Več tarif v istem dnevu, negativne in dinamične cene še niso podprte.</p>
    <label class="check"><input type="checkbox" required bind:checked={confirmed} /><span>Potrjujem izbrani model ter veljavnost obeh cen brez DDV za vsako vneseno obdobje.</span></label>
    <Button type="submit" disabled={loading||model==='periodNetting'&&periods.length!==1}>Izračunaj finančni pregled</Button>
   {/if}
  </form>
 {/if}
 <div aria-live="polite">{#if loading}<p class="note">Pripravljam finančni pregled …</p>{:else if error}<p class="note" role="alert">{error}</p>{/if}</div>
 {#if result&&pane!=='settings'}
  <p class="model-label">Potrjeni model: {result.report.model==='separateEnergy'?'ločeno vrednotenje':'netiranje celotnega obdobja'}</p>
  {#if result.report.coverage.importAnnotations||result.report.coverage.exportAnnotations}<p class="hint">Vključene so tudi označene meritve. Pomen oznak kakovosti še ni potrjen; to ni potrjen obračun.</p>{/if}
  {#if pane==='summary'}
   <h3>Saldo energije za celotno izbrano obdobje</h3>
   {#if result.report.valuation.status==='incomplete'}<p class="note">Meritve niso popolne ali vsebujejo neuporabne zapise. Celotnega denarnega rezultata ne prikazujemo. {#if result.report.model==='separateEnergy'}V mesečnem pregledu so lahko na voljo posamezni popolno pokriti meseci.{/if}</p>{/if}
   <div class="totals">{#each [{label:result.report.model==='periodNetting'?'Strošek neto primanjkljaja':'Strošek prevzete energije',value:result.report.valuation.importCostEur},{label:result.report.model==='periodNetting'?'Vrednost neto presežka':'Vrednost oddane energije',value:result.report.valuation.exportValueEur},{label:'Saldo energije',value:result.report.valuation.balanceEur}] as m,i}<div><span>{m.label}</span><strong class:positive={i===2&&result.report.valuation.direction==='positive'} class:negative={i===2&&result.report.valuation.direction==='negative'}>{euro(m.value)}</strong></div>{/each}</div>
   {#if result.report.model==='periodNetting'}<p class="hint">Postavki vrednotita neto primanjkljaj oziroma presežek, ne bruto tokov. Razlika energije na skupnih intervalih je {metricLabel(result.report.energy.netImportKwh)} kWh. Nobena predpostavka o brezplačnem prevzemu ali plačilu presežkov ni dodana samodejno.</p>{:else}<FinancialBalanceChart rows={result.report.months} /><p class="hint">Mesečni saldo: zeleno pozitivno, rdeče negativno. To je razlika vrednosti oddaje in stroška energije, ne donosnost elektrarne. Manjkajoči meseci nimajo stolpca.</p>{/if}
   <dl class="coverage"><dt>Odjem</dt><dd>{metricLabel(result.report.energy.importKwh)} kWh · {result.report.coverage.importIntervals}/{result.report.coverage.expectedIntervals} intervalov</dd><dt>Oddaja</dt><dd>{metricLabel(result.report.energy.exportKwh)} kWh · {result.report.coverage.exportIntervals}/{result.report.coverage.expectedIntervals} intervalov</dd><dt>Skupna bilanca</dt><dd>{result.report.coverage.matchedIntervals}/{result.report.coverage.expectedIntervals} intervalov</dd></dl>
  {:else}
   <h3>{pane==='months'?'Mesečni pregled':'Pregled po letnih časih'}</h3>
   {#if result.report.model==='periodNetting'}<p class="note">Netiranje je vezano na celotno potrjeno obdobje. Spodaj so energijske količine; samostojni mesečni ali sezonski denarni zneski ne bi predstavljali njegovega obračuna.</p>{:else}<FinancialBalanceChart rows={rows??[]} />{/if}
   <p class="hint">Svetlejši stolpci prikazujejo izbran del meseca ali sezone. Natančni datumi in pokritost so v tabeli.</p>
   <details class="report-table" open={result.report.model==='periodNetting'}><summary>{result.report.model==='periodNetting'?'Tabela energijskih količin':'Tabela z natančnimi zneski in pokritostjo'}</summary>
   <div class="scroll"><table><thead><tr><th>Obdobje</th><th>Odjem (kWh)</th><th>Oddaja (kWh)</th>{#if result.report.model==='separateEnergy'}<th>Strošek (€)</th><th>Vrednost oddaje (€)</th><th>Saldo (€)</th>{/if}<th>Pokritost</th></tr></thead><tbody>{#each rows??[] as r}<tr><th scope="row">{r.label}<small>{r.from}–{r.to}</small>{#if r.calendarPartial}<small>Izbran del</small>{/if}</th><td>{metricLabel(r.energy.importKwh)}</td><td>{metricLabel(r.energy.exportKwh)}</td>{#if result.report.model==='separateEnergy'}<td>{euro(r.valuation?.importCostEur)}</td><td>{euro(r.valuation?.exportValueEur)}</td><td>{euro(r.valuation?.balanceEur)}</td>{/if}<td>{r.coverage.importIntervals}/{r.coverage.expectedIntervals} · odjem<br />{r.coverage.exportIntervals}/{r.coverage.expectedIntervals} · oddaja{#if r.coverage.matchedIntervals!==r.coverage.expectedIntervals||r.coverage.invalidReadings>0}<small>Nepopolne ali neuporabne meritve</small>{/if}</td></tr>{/each}</tbody></table></div>
   </details>
  {/if}
  <details><summary>Uporabljene cene in zaokroževanje</summary><div class="scroll"><table><thead><tr><th>Od</th><th>Do vključno</th><th>Cena prevzema / primanjkljaja</th><th>Cena oddaje / presežka</th></tr></thead><tbody>{#each result.report.pricePeriods as p}<tr><td>{p.from}</td><td>{p.to}</td><td>{decimalLabel(p.importPriceEurKwh)} €/kWh</td><td>{decimalLabel(p.exportPriceEurKwh)} €/kWh</td></tr>{/each}</tbody></table></div>
   {#if result.report.model==='separateEnergy'}<p class="hint">Postavki zaokrožimo za vsak mesec, nato ju seštejemo. Sezone in celotni rezultat so vsota istih mesečnih zneskov. Pri polovici centa izberemo najbližji sodi cent. Razlika salda glede na enkratno zaokrožitev celotnega obdobja: {euro(result.report.roundingDifferenceEur)}. To je informativni model; dobavitelj lahko zaokrožuje drugače.</p>{:else}<p class="hint">Postavki neto primanjkljaja in presežka zaokrožimo enkrat za celotno potrjeno obračunsko obdobje, nato odštejemo prikazana zneska. Pri polovici centa izberemo najbližji sodi cent.</p>{/if}
  </details>
 {/if}
</div>
<style>
 .finance-workspace{min-width:0}.local-nav,.row-actions{display:flex;flex-wrap:wrap;gap:8px}.local-nav{border-bottom:1px solid var(--border);margin-bottom:20px}.local-nav button{padding:10px 12px;min-height:44px;font-size:13px;border-bottom:2px solid transparent;color:var(--muted-foreground);cursor:pointer}.local-nav button.chosen{color:var(--foreground);border-color:var(--text-accent)}.local-nav button:disabled{opacity:.45;cursor:default}.scope,.model-label{font-size:13px;color:var(--muted-foreground);margin:14px 0}.hint{font-size:13px;color:var(--muted-foreground);line-height:1.75;margin:14px 0}.note{font-size:13px;line-height:1.7;border-left:3px solid var(--text-accent);background:var(--secondary);padding:14px 18px;margin:18px 0}h3{font-size:18px;font-weight:550;margin:22px 0 14px}form{display:grid;gap:18px;justify-items:start}label{display:grid;gap:6px;max-width:100%;min-width:0;font-size:13px;color:var(--muted-foreground)}label small{font-size:11px}input:not([type=checkbox]),select{min-height:44px;max-width:100%;min-width:0;padding:9px 10px;border:1px solid var(--border);border-radius:var(--radius);background:var(--background);color:var(--foreground)}select{width:380px}.price-list{width:100%}fieldset{border-top:1px solid var(--border);padding-top:16px;margin-top:12px;min-width:0}legend{font-size:13px;color:var(--foreground);padding-right:12px}.price-grid{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:16px;align-items:end}.check{display:flex;align-items:flex-start;gap:12px;line-height:1.8;cursor:pointer;max-width:760px}.check input{width:18px;height:18px;flex-shrink:0;margin-top:3px;accent-color:var(--text-accent)}form :global(button){min-height:44px;white-space:normal}.totals{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));border-block:1px solid var(--border);margin:20px 0}.totals>div{padding:22px 14px;min-width:0}.totals span{font-size:12px;color:var(--muted-foreground)}.totals strong{display:block;font-size:clamp(20px,2.1vw,30px);font-weight:550;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}.positive{color:var(--data-positive)}.negative{color:var(--data-negative)}.coverage{display:grid;grid-template-columns:auto 1fr;gap:10px 25px;font-size:13px;line-height:1.7;margin:24px 0}.coverage dt{color:var(--muted-foreground)}.scroll{max-width:100%;overflow-x:auto}table{width:100%;border-collapse:collapse;font-size:13px;font-variant-numeric:tabular-nums}th,td{text-align:right;white-space:nowrap;padding:14px 12px;border-bottom:1px solid var(--border)}th{font-weight:500}th:first-child{text-align:left}th small,td small{display:block;white-space:normal;color:var(--muted-foreground);font-size:11px;font-weight:400}summary{cursor:pointer;min-height:44px;padding:12px 0;font-size:14px}details{border-top:1px solid var(--border);margin-top:24px}@media(max-width:850px){.price-grid{grid-template-columns:repeat(2,minmax(0,1fr))}}@media(max-width:540px){.price-grid,.totals{grid-template-columns:minmax(0,1fr)}.totals>div{padding-left:0}select{width:100%}.coverage{grid-template-columns:minmax(0,1fr);gap:4px}.coverage dd{margin-bottom:12px}}

 .finance-workspace{max-width:1120px}.local-nav{margin-top:-8px;margin-bottom:24px;gap:12px}.scope{font-size:12px}.totals{gap:28px;border:0;margin:24px 0 32px}.totals>div{padding:18px 0}.totals>div:last-child{border-left:2px solid var(--border);padding-left:24px}.coverage{max-width:720px;padding-top:20px}.report-table>summary{font-weight:500}.price-list fieldset{margin-block:12px 8px;padding:20px;border:1px solid var(--border);border-radius:4px}.price-list legend{padding-inline:8px}.price-grid{row-gap:22px}form{width:100%;max-width:960px}.price-list{display:grid;gap:12px}.model-label{margin-top:24px}h3{margin-top:26px}.finance-workspace>.hint{max-width:760px}
 @media(max-width:540px){.totals{grid-template-columns:repeat(2,minmax(0,1fr));gap:18px}.totals>div:last-child{grid-column:1/-1;border-left:0;border-top:1px solid var(--border);padding:20px 0 0}.local-nav{gap:4px}.local-nav button{padding-inline:10px;font-size:12px}.price-list fieldset{padding:18px 12px}.totals strong{font-size:24px}}
</style>
