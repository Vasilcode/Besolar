import assert from 'node:assert/strict';import test from 'node:test';
import {getEnergyReport,exportEnergyReport,exportIntervalCsv,ApiError} from '../src/lib/api/client.ts';
const json=(v:unknown):typeof fetch=>async()=>new Response(JSON.stringify(v));
function fixture(empty=false){
 const series=(energy:string)=>({energyKwh:empty?null:energy,averagePowerKw:empty?null:energy==='96'?'4':'1',maximumPowerKw:empty?null:energy==='96'?'4':'1',peakIntervalEndUtc:empty?null:'2026-11-26T23:15:00Z',expectedIntervals:96,receivedIntervals:empty?0:96,usableIntervals:empty?0:96,missingIntervals:empty?96:0,duplicateIntervals:0,invalidReadings:0,annotatedIntervals:0,coveragePercent:empty?'0':'100',complete:!empty});
 const summary={import:series('96'),export:series('24'),matchedIntervals:empty?0:96,netImportKwh:empty?null:'72'};
 return {signature:'ab'.repeat(32),report:{meter:{id:1,name:'Čista hiša'},from:'2026-11-27',to:'2026-11-27',grouping:'month',timezone:'Europe/Ljubljana',intervalMinutes:15,timestampMeaning:'intervalEnd',startUtc:'2026-11-26T23:00:00Z',endUtc:'2026-11-27T23:00:00Z',generatedAtUtc:'2026-12-06T10:00:00Z',expiresAtUtc:'2026-12-06T10:30:00Z',method:'energyReportV1',summary,rows:[{label:'2026-11',from:'2026-11-27',to:'2026-11-27',startUtc:'2026-11-26T23:00:00Z',endUtc:'2026-11-27T23:00:00Z',calendarPartial:true,summary:structuredClone(summary)}]}};
}
test('reports preserve signed decimal snapshots, empty data and calendar grouping',async()=>{
 for(const empty of [false,true]){const d=fixture(empty);assert.deepEqual(await getEnergyReport(1,d.report.from,d.report.to,'month',json(d)),d);}
 const d=fixture();d.report.grouping='year';d.report.rows[0].label='2026';assert.deepEqual(await getEnergyReport(1,d.report.from,d.report.to,'year',json(d)),d);
});
test('reports reject invalid signatures, partial full balances, counters, dates and calendar labels',async()=>{
 const mutations:Array<(d:ReturnType<typeof fixture>)=>void>=[d=>{d.signature='bad';},d=>{d.report.method='fake';},d=>{d.report.expiresAtUtc='2026-12-06T11:00:00Z';},d=>{d.report.summary.import.usableIntervals=95;},d=>{d.report.rows[0].calendarPartial=false;},d=>{d.report.rows[0].label='2026-12';},d=>{d.report.rows[0].from='2026-11-26';},d=>{d.report.rows[0].endUtc='2026-11-27T22:00:00Z';},d=>{d.report.summary.import.peakIntervalEndUtc=d.report.startUtc;},d=>{d.report.rows=[];}];
 for(const mutate of mutations){const d=fixture();mutate(d);await assert.rejects(getEnergyReport(1,d.report.from,d.report.to,'month',json(d)),ApiError);}
 const d=fixture(true);d.report.summary.netImportKwh='0';await assert.rejects(getEnergyReport(1,d.report.from,d.report.to,'month',json(d)),ApiError);
});
test('report and raw-interval range limits are checked before requests',async()=>{
 let called=false;const f:typeof fetch=async()=>{called=true;return new Response();};await assert.rejects(getEnergyReport(1,'2020-01-01','2026-11-27','month',f),ApiError);await assert.rejects(getEnergyReport(1,'2026-02-30','2026-03-01','month',f),ApiError);await assert.rejects(exportIntervalCsv(1,'2026-01-01','2026-02-01','all',f),ApiError);assert.equal(called,false);
});
test('exports post the original signed snapshot without rounding and preserve binary data',async()=>{
 const d=fixture();d.report.summary.import.energyKwh='9007199254740993.00000000000000000001';
 const f:typeof fetch=async(path,init)=>{assert.equal(path,'/api/meters/1/report-export');assert.equal(init?.method,'POST');assert.deepEqual(JSON.parse(String(init?.body)),{snapshot:d,format:'pdf'});return new Response('%PDF-test',{headers:{'content-type':'application/pdf'}});};
 const blob=await exportEnergyReport(d as Parameters<typeof exportEnergyReport>[0],'pdf',f);assert.equal(blob.type,'application/pdf');assert.equal(await blob.text(),'%PDF-test');
});
test('export errors preserve actionable expiry errors and raw downloads declare the selected series',async()=>{
 const d=fixture();await assert.rejects(exportEnergyReport(d as Parameters<typeof exportEnergyReport>[0],'csv',async()=>new Response(JSON.stringify({error:'Poročilo je poteklo.'}),{status:410})),/poteklo/);
 const f:typeof fetch=async(path)=>{assert.equal(path,'/api/meters/1/interval-export?from=2026-11-27&to=2026-11-27&series=energy');return new Response('\uFEFFvalue\r\n0',{headers:{'content-type':'text/csv'}});};assert.match(await(await exportIntervalCsv(1,'2026-11-27','2026-11-27','energy',f)).text(),/0$/);
});

test('view reports send explicit settings and confirmed prices without rounding and validate the edition manifest',async()=>{
 const {prepareEnergyReport}=await import('../src/lib/api/client.ts');const base=fixture();
 const edition={profile:'pro',bundleId:'cd'.repeat(32),analysisFrom:base.report.from,analysisTo:base.report.to,detailDate:base.report.to,settings:['Prag: 5 kW'],sections:[{title:'Dnevni pregled',charts:4,tables:1}]};
 const d={...base,report:{...base.report,edition}};
 const input={from:base.report.from,to:base.report.to,grouping:'month' as const,profile:'pro' as const,analysisFrom:base.report.from,analysisTo:base.report.to,detailDate:base.report.to,thresholdKw:'5.00000000000000000001',startHour:22,endHour:6};
 const fetcher:typeof fetch=async(path,init)=>{assert.equal(path,'/api/meters/1/report-prepare');assert.equal(init?.method,'POST');assert.deepEqual(JSON.parse(String(init?.body)),input);return new Response(JSON.stringify(d));};
 assert.deepEqual(await prepareEnergyReport(1,input,fetcher),d);
 for(const change of [{profile:'lite'},{bundleId:'bad'},{analysisFrom:'2026-11-26'},{sections:[{title:'',charts:1,tables:0}]}]){const bad={...d,report:{...d.report,edition:{...edition,...change}}};await assert.rejects(prepareEnergyReport(1,input,json(bad)),ApiError);}
 let called=false;const never:typeof fetch=async()=>{called=true;return new Response();};
 for(const change of [{analysisFrom:'2026-11-26'},{thresholdKw:'-1'},{startHour:6},{profile:'lite' as const,comparisonFrom:'2026-11-01',comparisonTo:'2026-11-02'},{seasonComparison:{kind:'winter' as const,currentYear:2026,previousYear:2026}}])await assert.rejects(prepareEnergyReport(1,{...input,...change},never),ApiError);
 assert.equal(called,false);
});

test('report finding descriptions and units stay identical to the application',async()=>{
 const {readFile}=await import('node:fs/promises');const {insightDefinitions,insightFacts}=await import('../src/lib/insights.ts');
 const descriptions=JSON.parse(await readFile(new URL('../../backend/assets/report-insights.sl.json',import.meta.url),'utf8'));
 assert.deepEqual(descriptions.definitions,insightDefinitions);assert.deepEqual(descriptions.facts,insightFacts);
});
