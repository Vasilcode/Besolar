<script lang="ts">
 import { Check, Download } from '@lucide/svelte';
 import DetailDialog from '#lib/components/ui/detail-dialog.svelte';
 import {tick,untrack} from 'svelte';
 import {ApiError,prepareEnergyReport,getMeters,exportEnergyReport,exportIntervalCsv,type ReportFormat} from '#lib/api/client.js';
 import {calendarLabel,countLabel,netDifferenceExplanation,shiftCalendarDay} from '#lib/charts/overview.js';
 import {heatmapWindow} from '#lib/charts/heatmap.js';
 import {metricLabel,localDateTime} from '#lib/charts/daily.js';
 import {Button} from '#lib/components/ui/button/index.js';
 import type {MeterAvailability,Meter,SignedReport,FinanceReportInput,ReportPreparation} from '#lib/types/energy.js';
 const uid=$props.id();
 let {availability,from,to,pro=false,financeInput=null}:{availability:MeterAvailability;from:string;to:string;pro?:boolean;financeInput?:FinanceReportInput|null}=$props();
 let first=$state(''),last=$state(''),grouping=$state<'month'|'year'>('month');
 let snapshot=$state.raw<SignedReport|null>(null),loading=$state(false),error=$state('');
 let optionsOpen = $state(false);
 let requestController:AbortController|undefined,downloadController:AbortController|undefined,compareController:AbortController|undefined,meterController:AbortController|undefined;
 let exporting=$state(false),downloadError=$state(''),downloadStatus=$state(''),expired=$state(false);
 let compareOpen=$state(false),meters=$state.raw<Meter[]>([]),compareId=$state(''),comparison=$state.raw<SignedReport|null>(null),comparing=$state(false),compareError=$state('');
 let rawFrom=$state(''),rawTo=$state(''),rawSeries=$state<'energy'|'import'|'export'|'power'|'all'>('energy');
 let r=$derived(snapshot?.report);
 let threshold=$state('5'),startHour=$state(22),endHour=$state(6),customAnalysis=$state(false),analysisFirst=$state(''),analysisLast=$state(''),detailChoice=$state(''),withComparison=$state(true),previousFirst=$state(''),previousLast=$state(''),useFinance=$state(true),saved=$state(''),compareSeason=$state(true),seasonKind=$state<'spring'|'summer'|'autumn'|'winter'>('winter'),seasonYear=$state(0),seasonPreviousYear=$state(0);
 let analysisRange=$derived(customAnalysis?{from:analysisFirst,to:analysisLast}:first&&last&&first<=last?heatmapWindow(first,last):{from:first,to:last});
 let detailDate=$derived(detailChoice>=analysisRange.from&&detailChoice<=analysisRange.to?detailChoice:analysisRange.to);
 let financeEligible=$derived(pro&&financeInput?.from===first&&financeInput.to===last&&financeInput.pricesConfirmed);
 function preparation():ReportPreparation{return {from:first,to:last,grouping,profile:pro?'pro':'lite',analysisFrom:analysisRange.from,analysisTo:analysisRange.to,detailDate,thresholdKw:threshold.trim().replace(',','.'),startHour,endHour,comparisonFrom:pro&&withComparison?previousFirst:null,comparisonTo:pro&&withComparison?previousLast:null,finance:financeEligible&&useFinance?financeInput:null,seasonComparison:pro&&compareSeason?{kind:seasonKind,currentYear:seasonYear,previousYear:seasonPreviousYear}:null};}
 let dirty=$derived(r&&saved!==JSON.stringify(preparation()));
 let downloadsReady = $derived(Boolean(snapshot) && !loading && !dirty && !expired);
 let canDownload = $derived(downloadsReady && !exporting);
 const timestamp=localDateTime;
 function resetReport() {
  requestController?.abort();
  downloadController?.abort();
  resetComparison();
  snapshot = null;
  saved = '';
  loading = false;
  exporting = false;
  expired = false;
  error = '';
  downloadError = '';
  downloadStatus = '';
 }
 async function load(){
  resetReport();
  loading = true;
  const abort=new AbortController();requestController=abort;
  const input=preparation(),key=JSON.stringify(input);
  try{const data=await prepareEnergyReport(availability.meter.id,input,fetch,abort.signal);if(!abort.signal.aborted){snapshot=data;saved=key;const range=heatmapWindow(data.report.from,data.report.to);rawFrom=range.from;rawTo=range.to;}}
  catch(e){if(!abort.signal.aborted)error=e instanceof Error?e.message:'Poročila ni mogoče pripraviti.';}finally{if(!abort.signal.aborted)loading=false;}
 }
 $effect(()=>{const a=from,b=to,id=availability.meter.id;void id;untrack(()=>{first=a;last=b;customAnalysis=false;seasonYear=Number(b.slice(0,4));seasonPreviousYear=seasonYear-1;const month=Number(b.slice(5,7));seasonKind=month>=3&&month<=5?'spring':month>=6&&month<=8?'summer':month>=9&&month<=11?'autumn':'winter';compareSeason=seasonPreviousYear>=1001&&seasonYear<=9999;detailChoice='';const days=Math.round((Date.parse(b)-Date.parse(a))/86400000)+1;previousLast=shiftCalendarDay(a,-1);previousFirst=shiftCalendarDay(a,-days);resetReport();});return()=>{requestController?.abort();downloadController?.abort();compareController?.abort();meterController?.abort();};});
 async function loadMeters(){
  meterController?.abort();const abort=new AbortController();meterController=abort;compareError='';
  try{const data=await getMeters(fetch,abort.signal);if(!abort.signal.aborted)meters=data.filter(m=>m.id!==availability.meter.id);}catch(e){if(!abort.signal.aborted)compareError=e instanceof Error?e.message:'Merilnih mest ni mogoče prebrati.';}
 }
 function resetComparison(){compareController?.abort();comparing=false;comparison=null;compareError='';}
 $effect(()=>{if(compareOpen)untrack(()=>void loadMeters());else untrack(resetComparison);return()=>{meterController?.abort();compareController?.abort();};});
 async function compare(){
  if(!r||!compareId)return;compareController?.abort();const abort=new AbortController();compareController=abort;comparing=true;compareError='';comparison=null;
  try{const confirmed=JSON.parse(saved) as ReportPreparation;const result=await prepareEnergyReport(Number(compareId),{...confirmed,finance:null},fetch,abort.signal);if(!abort.signal.aborted)comparison=result;}catch(e){if(!abort.signal.aborted)compareError=e instanceof Error?e.message:'Primerjave ni mogoče pripraviti.';}finally{if(!abort.signal.aborted)comparing=false;}
 }
 function save(blob:Blob,name:string){const url=URL.createObjectURL(blob),link=document.createElement('a');link.href=url;link.download=name;link.click();setTimeout(()=>URL.revokeObjectURL(url),1000);}
 async function download(data:SignedReport|null,format:ReportFormat){
  if (!data || !canDownload || (data !== snapshot && (data !== comparison || comparing))) return;
  downloadController?.abort();const abort=new AbortController();downloadController=abort;exporting=true;downloadError='';expired=false;downloadStatus=`Pripravljam ${format.toUpperCase()} za ${data.report.meter.name} …`;
  try{const blob=await exportEnergyReport(data,format,fetch,abort.signal);if(!abort.signal.aborted){save(blob,`elektrarna-${data.report.edition?.profile??'pregled'}-${data.report.meter.id}-${data.report.from}-${data.report.to}.${format}`);downloadStatus='Prenos je pripravljen.';}}catch(e){if(!abort.signal.aborted){downloadError=e instanceof Error?e.message:'Prenos ni uspel.';expired=e instanceof ApiError&&e.status===410;downloadStatus='';}}finally{if(!abort.signal.aborted)exporting=false;}
 }
 async function raw(){
  if(!r)return;downloadController?.abort();const abort=new AbortController();downloadController=abort;exporting=true;downloadError='';expired=false;downloadStatus='Pripravljam CSV posameznih meritev …';
  try{const blob=await exportIntervalCsv(r.meter.id,rawFrom,rawTo,rawSeries,fetch,abort.signal);if(!abort.signal.aborted){save(blob,`elektrarna-${r.meter.id}-${rawFrom}-${rawTo}-meritve.csv`);downloadStatus='Prenos je pripravljen.';}}catch(e){if(!abort.signal.aborted){downloadError=e instanceof Error?e.message:'Prenos ni uspel.';expired=e instanceof ApiError&&e.status===410;downloadStatus='';}}finally{if(!abort.signal.aborted)exporting=false;}
 }
 function cancel(){downloadController?.abort();exporting=false;downloadStatus='Prenos je preklican.';}
 async function showInvalidOption(event: Event) {
  if (optionsOpen || !(event.target instanceof HTMLInputElement)) return;
  const field = event.target;
  event.preventDefault();
  optionsOpen = true;
  await tick();
  field.reportValidity();
 }
</script>
<div class="energy-reports">
 <div class="report-stage">
  <form id={`${uid}-prepare`} class="report-settings" onsubmit={e=>{e.preventDefault();void load();}}>
   <label>Začetni datum<input type="date" min="1000-01-01" max="9999-12-30" required bind:value={first} /></label>
   <label>Končni datum (vključno)<input type="date" min={first||'1000-01-01'} max="9999-12-30" required bind:value={last} /></label>
   <label><span id={`${uid}-group`}>Razčlenitev poročila</span><select aria-labelledby={`${uid}-group`} bind:value={grouping}><option value="month">Po mesecih</option><option value="year">Po letih</option></select></label>
   <Button type="submit" variant={downloadsReady ? 'outline' : 'default'} disabled={loading}>
    {loading ? 'Pripravljam poročilo …' : 'Pripravi poročilo'}
   </Button>
  </form>

  <div aria-live="polite">
   {#if loading}
    <div class="stage-status">
     <p>Pri daljšem obdobju lahko priprava traja do dve minuti.</p>
     <Button variant="outline" onclick={() => {requestController?.abort();loading=false;error='Priprava poročila je preklicana.';}}>Prekliči pripravo</Button>
    </div>
   {:else if error}
    <div class="stage-status">
     <p role="alert">{error}</p>
     <Button variant="outline" onclick={() => void load()}>Poskusi znova</Button>
    </div>
   {:else if dirty}
    <p class="stage-status">Nastavitve ste spremenili. Za pregled in prenos poročila z novimi nastavitvami izberite »Pripravi poročilo«.</p>
   {:else if downloadsReady}
    <p class="ready-status"><Check size={18} aria-hidden="true" /> Poročilo je pripravljeno.</p>
   {/if}
  </div>

  {#if downloadsReady}
   <div class="downloads report-downloads" role="group" aria-label="Prenos poročila" aria-busy={exporting}>
    <Button disabled={!canDownload} onclick={() => void download(snapshot, 'pdf')}><Download size={18} aria-hidden="true" /> Prenesi PDF</Button>
    <Button variant="outline" disabled={!canDownload} onclick={() => void download(snapshot, 'xlsx')}>Prenesi Excel</Button>
    <Button variant="outline" disabled={!canDownload} onclick={() => void download(snapshot, 'csv')}>Prenesi podatke CSV</Button>
   </div>
  {/if}
  <div class="download-state" aria-live="polite">
   {#if downloadStatus && (!dirty || exporting)}<p>{downloadStatus}</p>{/if}
   {#if downloadError}<p role="alert">{downloadError}</p>{/if}
   {#if expired}<Button variant="outline" onclick={() => void load()}>Pripravi poročilo znova</Button>{/if}
   {#if exporting}<Button variant="outline" onclick={cancel}>Prekliči prenos</Button>{/if}
  </div>
 </div>
 {#if pro && !financeEligible}
  <p class="notice">Za finančni izračun v razdelku Finance potrdite cenik in način obračuna za isto obdobje, nato znova pripravite poročilo. Dokler cena ni znana, je ne moremo upoštevati kot nič.</p>
 {/if}
 <p class="hint">Poročilo {pro?'Elektrarna Pro':'Elektrarna Lite'} vsebuje ugotovitve, grafe in tabele iz izbranega pogleda. Zajema lahko največ 1096 dni.</p>
 <DetailDialog class="report-options" title="Nastavitve vsebine poročila" bind:open={optionsOpen}>
  <div oninvalidcapture={showInvalidOption}>
  <p class="hint">Podrobne analize: {analysisRange.from}–{analysisRange.to}. Za to obdobje pripravimo ugotovitve, nočni pregled, primerjavo s preteklimi meritvami in toplotni zemljevid. Drugi povzetki zajemajo celotno obdobje poročila.</p>
  <label class="report-check"><input type="checkbox" bind:checked={customAnalysis} onchange={event=>{if(event.currentTarget.checked){const range=first&&last&&first<=last?heatmapWindow(first,last):{from:first,to:last};analysisFirst=range.from;analysisLast=range.to;}}}/><span>Izberem drugo obdobje podrobnih analiz (največ 31 dni)</span></label>
  <div class="option-grid">{#if customAnalysis}<label>Analize od<input form={`${uid}-prepare`} type="date" min={first} max={last} required bind:value={analysisFirst}/></label><label>Analize do vključno<input form={`${uid}-prepare`} type="date" min={analysisFirst||first} max={last} required bind:value={analysisLast}/></label>{/if}
   <label>Dan za pregled po urah<input form={`${uid}-prepare`} type="date" min={analysisRange.from} max={analysisRange.to} required value={detailDate} onchange={event=>detailChoice=event.currentTarget.value}/></label>
   <label>Analitični prag (kW)<input form={`${uid}-prepare`} type="text" inputmode="decimal" required pattern={'[0-9]{1,22}([.,][0-9]{1,20})?'} bind:value={threshold}/></label>
   <label>Nočno okno od<select bind:value={startHour}>{#each Array.from({length:24},(_,i)=>i) as h}<option value={h}>{String(h).padStart(2,'0')}:00</option>{/each}</select></label><label>Nočno okno do<select bind:value={endHour}>{#each Array.from({length:24},(_,i)=>i) as h}<option value={h}>{String(h).padStart(2,'0')}:00</option>{/each}</select></label>
  </div><p class="hint">Prag ni dogovorjena obračunska moč. Nočno okno je nastavitev analize.</p>
  {#if pro}<label class="report-check"><input type="checkbox" bind:checked={withComparison}/><span>Vključim primerjavo dveh obdobij</span></label>{#if withComparison}<div class="option-grid"><label>Primerjalno obdobje od<input form={`${uid}-prepare`} type="date" required min="1000-01-01" max="9999-12-30" bind:value={previousFirst}/></label><label>Primerjalno obdobje do<input form={`${uid}-prepare`} type="date" required min={previousFirst||'1000-01-01'} max="9999-12-30" bind:value={previousLast}/></label></div>{/if}
   <label class="report-check"><input type="checkbox" bind:checked={compareSeason}/><span>Vključim primerjavo istega letnega časa med leti</span></label>{#if compareSeason}<div class="option-grid"><label>Letni čas<select bind:value={seasonKind}><option value="winter">Zima</option><option value="spring">Pomlad</option><option value="summer">Poletje</option><option value="autumn">Jesen</option></select></label><label>Prvo leto<input form={`${uid}-prepare`} type="number" min="1001" max="9999" required bind:value={seasonYear}/></label><label>Drugo leto<input form={`${uid}-prepare`} type="number" min="1001" max="9999" required bind:value={seasonPreviousYear}/></label></div>{/if}
   {#if financeEligible}<label class="report-check"><input type="checkbox" bind:checked={useFinance}/><span>Vključim zadnji potrjeni finančni izračun za isto obdobje</span></label><p class="hint">Poročilo upošteva model in cene, ki ste jih nazadnje potrdili. Cene veljajo za ta izračun in se ne shranijo v profil.</p>{:else}<p class="hint">Če želite v poročilo vključiti finančne grafe, v razdelku Finance potrdite cenik za isto obdobje. Sicer bo v poročilu pojasnjeno, zakaj finančni izračun manjka.</p>{/if}
  {/if}
  </div>
 </DetailDialog>
 {#if r&&snapshot}
  <div class="report-heading"><h3>{r.meter.name}</h3><p>{calendarLabel(r.from)}–{calendarLabel(r.to)}</p><p class="hint">Pripravljeno {timestamp(r.generatedAtUtc)}. Poročilo lahko prenesete v 30 minutah po pripravi.</p></div>
  {#if r.edition}<DetailDialog class="report-contents" title="Vsebina poročila {r.edition.profile==='pro'?'Pro':'Lite'}"><p class="hint">Podrobne analize {r.edition.analysisFrom}–{r.edition.analysisTo}. Urni pogled: {r.edition.detailDate}.</p><ul>{#each r.edition.sections as section}<li><span>{section.title}</span><small>{countLabel(section.charts, 'chart')} · {countLabel(section.tables, 'table')}</small></li>{/each}</ul></DetailDialog>{/if}
  <dl class="report-summary"><div><dt>Iz omrežja ste prevzeli</dt><dd>{r.summary.import.energyKwh===null?'Ni podatka':`${metricLabel(r.summary.import.energyKwh)} kWh`}<small>Uporabni intervali: {r.summary.import.usableIntervals} / {r.summary.import.expectedIntervals}{#if !r.summary.import.complete} · nepopoln seštevek{/if}</small></dd></div><div><dt>V omrežje ste oddali</dt><dd>{r.summary.export.energyKwh===null?'Ni podatka':`${metricLabel(r.summary.export.energyKwh)} kWh`}<small>Uporabni intervali: {r.summary.export.usableIntervals} / {r.summary.export.expectedIntervals}{#if !r.summary.export.complete} · nepopoln seštevek{/if}</small></dd></div></dl>
  <p class="balance">{#if r.summary.netImportKwh===null}Za izračun razlike potrebujemo popolne meritve prevzema in oddaje za celotno obdobje.{:else}{netDifferenceExplanation(r.summary.netImportKwh)}{/if}</p>
  <p class="hint">Poročilo kaže, koliko energije ste v tem obdobju prevzeli iz omrežja in koliko ste je oddali. Za pregled celotne porabe hiše in proizvodnje elektrarne bi potrebovali dodatne meritve.</p>
  <p class="hint">V datotekah PDF in Excel najdete grafe, ugotovitve in tabele. V datoteki CSV so podatki grafov in tabel ter pojasnila zapisani po vrsticah. Vse tri datoteke vsebujejo podatke iz istega poročila.</p>
  <h3>{r.grouping==='month'?'Podatki po mesecih':'Podatki po letih'}</h3>
  <div class="scroll"><table class="report-periods"><thead><tr><th>Obdobje</th><th>Prevzem (kWh)</th><th>Oddaja (kWh)</th><th>Razlika (kWh)</th><th>Pokritost prevzema / oddaje</th></tr></thead><tbody>{#each r.rows as row}<tr><th scope="row">{row.label}{#if row.calendarPartial}<small>Del koledarskega {r.grouping==='month'?'meseca':'leta'}</small>{/if}<small>{row.from}–{row.to}</small></th><td title={row.summary.import.energyKwh??''}>{metricLabel(row.summary.import.energyKwh)}{#if !row.summary.import.complete}<small>Nepopoln seštevek</small>{/if}</td><td title={row.summary.export.energyKwh??''}>{metricLabel(row.summary.export.energyKwh)}{#if !row.summary.export.complete}<small>Nepopoln seštevek</small>{/if}</td><td>{metricLabel(row.summary.netImportKwh)}</td><td>{row.summary.import.usableIntervals}/{row.summary.import.expectedIntervals}<br>{row.summary.export.usableIntervals}/{row.summary.export.expectedIntervals}</td></tr>{/each}</tbody></table></div>
  <DetailDialog class="report-details" title="Moč, kakovost in pomen podatkov" wide><div class="scroll"><table><thead><tr><th>Smer</th><th>Povprečna moč (kW)</th><th>Največja 15-minutna moč (kW)</th><th>Manjkajoči intervali</th><th>Podvojeni intervali</th><th>Neveljavni zapisi</th><th>Uporabni z oznako</th></tr></thead><tbody>{#each ['import','export'] as direction}{@const v=r.summary[direction as 'import'|'export']}<tr><th scope="row">{direction==='import'?'Prevzem':'Oddaja'}</th><td>{metricLabel(v.averagePowerKw)}</td><td>{metricLabel(v.maximumPowerKw)}</td><td>{v.missingIntervals}</td><td>{v.duplicateIntervals}</td><td>{v.invalidReadings}</td><td>{v.annotatedIntervals}</td></tr>{/each}</tbody></table></div><p class="hint">Pri povprečni moči upoštevamo samo čas, za katerega imamo uporabne meritve. Največja moč je najvišje 15-minutno povprečje. Manjkajočih odčitkov ne štejemo kot ničle. Tudi uporabne meritve z oznako so vključene, čeprav pomen oznak še ni potrjen. Na zaslonu vrednosti zaokrožimo na tri decimalna mesta, v podatkovnih izvozih pa ohranimo natančne vrednosti.</p><p class="hint">V datoteki CSV so podatki o poročilu, nastavitve, pojasnila, tabele in vrednosti za grafe zapisani ločeno. Ista meritev se lahko pojavi tako v tabeli kot pri grafu. Če seštevate vrstice, uporabite le en prikaz. V Excelu so vrednosti, ki zahtevajo več kot 15 pomembnih števk, zapisane kot besedilo.</p></DetailDialog>
  <DetailDialog class="meter-comparison" bind:open={compareOpen} title="Primerjava z drugim merilnim mestom" wide><p class="hint">Za obe merilni mesti uporabimo iste datume in enako razčlenitev obdobja. Vrednosti prikazujemo ločeno, saj ne vemo, kako sta mesti fizično povezani.</p><form onsubmit={e=>{e.preventDefault();void compare();}}><label><span id={`${uid}-compare-meter`}>Drugo merilno mesto</span><select aria-labelledby={`${uid}-compare-meter`} bind:value={compareId} onchange={resetComparison} required><option value="">Izberite merilno mesto</option>{#each meters as m}<option value={String(m.id)}>{m.name}</option>{/each}</select></label><Button type="submit" disabled={comparing||!compareId}>Pripravi primerjavo</Button></form>{#if compareError}<p class="notice" role="alert">{compareError}</p>{/if}{#if comparing}<p class="hint">Pripravljam drugo poročilo …</p>{/if}{#if comparison}<div class="scroll"><table class="comparison-table"><thead><tr><th>Merilno mesto</th><th>Prevzem (kWh)</th><th>Oddaja (kWh)</th><th>Pokritost prevzema / oddaje</th></tr></thead><tbody>{#each [snapshot.report,comparison.report] as data}<tr><th scope="row">{data.meter.name}</th><td>{metricLabel(data.summary.import.energyKwh)}</td><td>{metricLabel(data.summary.export.energyKwh)}</td><td>{data.summary.import.usableIntervals}/{data.summary.import.expectedIntervals}<br>{data.summary.export.usableIntervals}/{data.summary.export.expectedIntervals}</td></tr>{/each}</tbody></table></div><p class="hint">Poročilo za {comparison.report.meter.name} je bilo pripravljeno {timestamp(comparison.report.generatedAtUtc)}. Podatke za vsako poročilo preberemo posebej. Drugo poročilo lahko zajema tudi meritve, uvožene po pripravi prvega.</p><div class="downloads" role="group" aria-label="Prenos poročila za drugo merilno mesto"><Button variant="outline" disabled={!canDownload || comparing} onclick={() => void download(comparison, 'pdf')}>PDF za drugo merilno mesto</Button><Button variant="outline" disabled={!canDownload || comparing} onclick={() => void download(comparison, 'xlsx')}>Excel za drugo merilno mesto</Button></div>{/if}</DetailDialog>
  <DetailDialog class="interval-export" title="Prenos posameznih meritev v CSV" wide><p class="hint">Izberite do 31 dni znotraj obdobja poročila. Ob prenosu znova preberemo izvorne odčitke, zato se lahko razlikujejo od tistih v že pripravljenem poročilu. Vsaka vrstica predstavlja prejeti odčitek. Če meritev manjka, zanjo v datoteki ni vrstice.</p><form onsubmit={e=>{e.preventDefault();void raw();}}><label>Meritve od<input type="date" min={r.from} max={r.to} bind:value={rawFrom} required/></label><label>Meritve do vključno<input type="date" min={rawFrom||r.from} max={r.to} bind:value={rawTo} required/></label><label><span id={`${uid}-raw-series`}>Vrsta meritev za CSV</span><select aria-labelledby={`${uid}-raw-series`} bind:value={rawSeries}><option value="energy">Prevzem in oddaja</option><option value="import">Samo prevzem</option><option value="export">Samo oddaja</option>{#if pro}<option value="power">Izvorna moč prevzema</option><option value="all">Vse tri vrste</option>{/if}</select></label><Button type="submit" disabled={exporting}>Prenesi posamezne meritve</Button></form><p class="hint">CSV vsebuje izvorne vrednosti in identifikatorje, čas v UTC in po lokalnem času z odmikom, merske enote, oznake kakovosti ter podatek o uporabnosti intervala. Pri uvozu v Excel za dolge identifikatorje in natančne decimalne vrednosti izberite obliko »Besedilo«.</p></DetailDialog>
 {/if}
</div>
<style>
 .report-stage {
  margin-block: 12px 20px;
  padding: clamp(14px, 2.5vw, 22px);
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--summary-background);
 }
 .report-stage .report-settings { margin: 0; }
 .stage-status {
  display: flex;
  align-items: center;
  gap: 8px 16px;
  flex-wrap: wrap;
  margin-top: 16px;
  font-size: 16px;
  line-height: 1.65;
 }
 .ready-status {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 20px;
  padding-top: 16px;
  border-top: 1px solid var(--border);
  font-weight: 600;
 }
 .ready-status :global(svg) { color: var(--text-accent); }
 .downloads.report-downloads { margin: 12px 0 0; }
 .energy-reports{min-width:0}:global(.report-options),:global(.report-contents){margin:24px 0}.option-grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:16px;margin:20px 0}.report-check{display:flex;align-items:start;gap:12px;line-height:1.75;margin:20px 0}.report-check input{width:20px;height:20px;min-height:20px;margin-top:4px;flex-shrink:0}:global(.report-contents) ul{list-style:none;padding:0;display:grid;gap:12px;margin:20px 0}:global(.report-contents) li{display:flex;justify-content:space-between;gap:16px;font-size:16px;line-height:1.7}:global(.report-contents) small{color:var(--muted-foreground);white-space:nowrap}form,.downloads{display:flex;gap:14px;align-items:end;flex-wrap:wrap;margin:20px 0}label{display:grid;gap:8px;font-size:16px;min-width:0}input,select{min-height:48px;max-width:100%;min-width:0;padding:10px 12px;font:inherit;color:var(--foreground);background:var(--background);border:1px solid var(--field-border);border-radius:3px}form :global(button),.downloads :global(button){min-height:48px;white-space:normal;height:auto}.hint{font-size:16px;line-height:1.8;color:var(--muted-foreground);margin:16px 0}.notice{font-size:16px;line-height:1.8;padding:16px 20px;margin:20px 0;background:var(--secondary);border-left:3px solid var(--text-accent)}.report-heading{margin:32px 0}.report-heading h3,h3{font-size:22px;font-weight:550;line-height:1.5;margin:28px 0 16px}.report-heading p{font-size:16px;line-height:1.8}.report-summary{display:grid;gap:24px;max-width:850px;margin:28px 0}.report-summary>div{display:flex;justify-content:space-between;gap:24px;font-size:18px;line-height:1.7}.report-summary dt{color:var(--muted-foreground)}.report-summary dd{text-align:right;font-size:26px;font-variant-numeric:tabular-nums}.report-summary small{display:block;color:var(--muted-foreground);font-size:14px}.balance{font-size:18px;line-height:1.8;margin:24px 0}.scroll{max-width:100%;overflow-x:auto}table{width:100%;border-collapse:collapse;font-size:16px;font-variant-numeric:tabular-nums}th,td{text-align:right;white-space:nowrap;padding:14px 12px;border-bottom:1px solid var(--border)}th{font-weight:500;color:var(--muted-foreground)}th:first-child{text-align:left}th small,td small{display:block;font-size:14px;color:var(--muted-foreground);font-weight:400}:global(.report-details),:global(.meter-comparison),:global(.interval-export){margin:28px 0}.download-state p{font-size:16px;line-height:1.8;margin:14px 0;overflow-wrap:anywhere}.download-state [role=alert]{padding:16px;background:var(--secondary)}@media(max-width:600px){.option-grid{grid-template-columns:minmax(0,1fr)}:global(.report-contents) li{display:grid;gap:4px}form{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:16px 12px}form :global(button),form label:last-of-type{grid-column:1/-1}.report-summary>div{display:grid;gap:6px}.report-summary dd{text-align:left}.downloads{gap:12px}.downloads :global(button){flex:1 1 160px}input,select{width:100%}}@media(max-width:380px){form{grid-template-columns:minmax(0,1fr)}}
</style>
