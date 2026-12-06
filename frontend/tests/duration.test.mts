import assert from 'node:assert/strict';import test from 'node:test';
import {getDurationCurve,ApiError} from '../src/lib/api/client.ts';
const json=(v:unknown):typeof fetch=>async()=>new Response(JSON.stringify(v));
function fixture(){
 const value={intervalCount:1,energyKwh:'1',averagePowerKw:'4',maximumPowerKw:'4',peakIntervalEndUtc:'2026-11-26T23:15:00Z'};
 const analysis={valueBasis:'availableIntervals',qualityStatus:'unannotated',divisionDecimalPlaces:12,coverage:{expectedIntervals:96,receivedIntervals:1,usableIntervals:1,missingIntervals:95,duplicateIntervals:0,invalidReadings:0,annotatedIntervals:0,unannotatedIntervals:1,coveredSeconds:900,receivedPercent:'1.041666666667',usablePercent:'1.041666666667',status:'partial'},available:value,unannotated:value};
 return {meter:{id:1,name:'SE Demo 01'},from:'2026-11-27',to:'2026-11-27',timezone:'Europe/Ljubljana',intervalMinutes:15,timestampMeaning:'intervalEnd',startUtc:'2026-11-26T23:00:00Z',endUtc:'2026-11-27T23:00:00Z',valueBasis:'usableIntervals',series:['import','export'].map(direction=>({direction,analysis:structuredClone(analysis),sourceLevelCount:1,sampled:false,points:[{powerKw:'4',atOrAboveIntervals:1,hours:'0.25',percent:'100'}],threshold:{powerKw:'5',aboveIntervals:0,aboveHours:'0',abovePercent:'0',energyKwh:'0',runs:{limit:50,total:0,truncated:false,longest:null,items:[]}},peaks:{limit:20,truncated:false,maximumOccurrences:1,items:[{startUtc:'2026-11-26T23:00:00Z',endUtc:'2026-11-26T23:15:00Z',energyKwh:'1',powerKw:'4',annotated:false}]}}))};
}
test('duration preserves exact threshold results and cumulative point semantics',async()=>{const d=fixture();assert.deepEqual(await getDurationCurve(1,d.from,d.to,'05.000',json(d)),d);});
test('duration rejects wrong thresholds, counts, endpoints and sampled claims',async()=>{
 for(const mutate of [(d:ReturnType<typeof fixture>)=>{d.series[0].threshold.powerKw='4';},(d:ReturnType<typeof fixture>)=>{d.series[0].points[0].hours='1';},(d:ReturnType<typeof fixture>)=>{d.series[0].points[0].percent='99';},(d:ReturnType<typeof fixture>)=>{d.series[0].sampled=true;},(d:ReturnType<typeof fixture>)=>{d.series[0].threshold.aboveIntervals=2;},(d:ReturnType<typeof fixture>)=>{d.series[0].sourceLevelCount=2;}]){const d=fixture();mutate(d);await assert.rejects(getDurationCurve(1,d.from,d.to,'5',json(d)),ApiError);}
 await assert.rejects(getDurationCurve(1,'2026-11-27','2026-11-27','-1'),ApiError);await assert.rejects(getDurationCurve(1,'2026-11-27','2026-11-27','1e2'),ApiError);
});
function aboveFixture(){
 const d=fixture();return {...d,series:d.series.map(s=>({...s,threshold:{powerKw:'3',aboveIntervals:1,aboveHours:'0.25',abovePercent:'100',energyKwh:'1',runs:{limit:50,total:1,truncated:false,longest:{startUtc:d.startUtc,endUtc:s.analysis.available.peakIntervalEndUtc,intervals:1,hours:'0.25',energyKwh:'1',maximumPowerKw:'4',peakIntervalEndUtc:s.analysis.available.peakIntervalEndUtc,annotatedIntervals:0},items:[{startUtc:d.startUtc,endUtc:s.analysis.available.peakIntervalEndUtc,intervals:1,hours:'0.25',energyKwh:'1',maximumPowerKw:'4',peakIntervalEndUtc:s.analysis.available.peakIntervalEndUtc,annotatedIntervals:0}]}}}))};
}
test('load review preserves peak timestamps and exact observed threshold runs',async()=>{
 const d=aboveFixture();assert.deepEqual(await getDurationCurve(1,d.from,d.to,'3',json(d)),d);
 const longest=d.series[0].threshold.runs.longest;
 d.series[0].threshold.runs.longest=Object.fromEntries(Object.entries(longest).reverse()) as typeof longest;
 assert.deepEqual(await getDurationCurve(1,d.from,d.to,'3',json(d)),d);
});
test('load review rejects impossible peak lists, outside timestamps, run coverage and longest claims',async()=>{
 const mutations:Array<(d:ReturnType<typeof aboveFixture>)=>void>=[
  d=>{d.series[0].peaks.maximumOccurrences=0;},d=>{d.series[0].peaks.items=[];},d=>{d.series[0].peaks.truncated=true;},
  d=>{d.series[0].peaks.items[0].startUtc='2026-11-26T22:45:00Z';},d=>{d.series[0].peaks.items[0].endUtc='2026-11-26T23:30:00Z';},
  d=>{d.series[0].threshold.runs.longest.maximumPowerKw='3';},d=>{d.series[0].threshold.runs.items[0].intervals=2;},d=>{d.series[0].threshold.runs.items[0].annotatedIntervals=2;},
  d=>{d.series[0].threshold.runs.total=2;},d=>{d.series[0].threshold.runs.truncated=true;},d=>{d.series[0].threshold.runs.longest.energyKwh='2';},
  d=>{d.series[0].threshold.runs.longest.peakIntervalEndUtc=d.startUtc;},d=>{d.timestampMeaning='intervalStart';},d=>{d.startUtc='2026-11-27T00:00:00Z';}
 ];
 for(const mutate of mutations){const d=aboveFixture();mutate(d);await assert.rejects(getDurationCurve(1,d.from,d.to,'3',json(d)),ApiError);}
});
test('load review preserves empty coverage and does not invent a zero peak',async()=>{
 const d=fixture();for(const s of d.series){
  const a=s.analysis;a.coverage={...a.coverage,receivedIntervals:0,usableIntervals:0,missingIntervals:96,unannotatedIntervals:0,coveredSeconds:0,receivedPercent:'0',usablePercent:'0',status:'empty'};
  a.available={intervalCount:0,energyKwh:null,averagePowerKw:null,maximumPowerKw:null,peakIntervalEndUtc:null};a.unannotated={...a.available};
  s.sourceLevelCount=0;s.points=[];s.peaks={limit:20,truncated:false,maximumOccurrences:0,items:[]};s.threshold={...s.threshold,aboveHours:null,abovePercent:null,energyKwh:null};
 }
 assert.deepEqual(await getDurationCurve(1,d.from,d.to,'5',json(d)),d);
 d.series[0].peaks.maximumOccurrences=1;await assert.rejects(getDurationCurve(1,d.from,d.to,'5',json(d)),ApiError);
});
test('load review rejects invalid input before fetching',async()=>{
 let called=false;const f:typeof fetch=async()=>{called=true;return new Response();};
 for(const [a,b,t] of [['2026-02-30','2026-03-01','5'],['2026-11-27','2026-11-26','5'],['2020-01-01','2026-11-27','5'],['2026-11-27','2026-11-27','-0.1'],['2026-11-27','2026-11-27','0.000000000000000000001']])await assert.rejects(getDurationCurve(1,a,b,t,f),ApiError);
 assert.equal(called,false);
});
test('load review checks decimal peak ordering beyond floating point precision',async()=>{
 const d=fixture();
 for(const s of d.series){
  const end='2026-11-26T23:45:00Z';s.analysis.coverage={...s.analysis.coverage,receivedIntervals:3,usableIntervals:3,missingIntervals:93,unannotatedIntervals:3,coveredSeconds:2700,receivedPercent:'3.125',usablePercent:'3.125'};
  s.analysis.available={intervalCount:3,energyKwh:'3.00000000000000000006',averagePowerKw:'4.00000000000000000008',maximumPowerKw:'4.00000000000000000012',peakIntervalEndUtc:end};s.analysis.unannotated={...s.analysis.available};
  s.sourceLevelCount=3;
  s.points=[{powerKw:'4.00000000000000000012',atOrAboveIntervals:1,hours:'0.25',percent:'33.333333333333'},{powerKw:'4.00000000000000000008',atOrAboveIntervals:2,hours:'0.5',percent:'66.666666666667'},{powerKw:'4.00000000000000000004',atOrAboveIntervals:3,hours:'0.75',percent:'100'}];
  s.peaks.items=[{startUtc:'2026-11-26T23:30:00Z',endUtc:end,energyKwh:'1.00000000000000000003',powerKw:'4.00000000000000000012',annotated:false},{startUtc:'2026-11-26T23:15:00Z',endUtc:'2026-11-26T23:30:00Z',energyKwh:'1.00000000000000000002',powerKw:'4.00000000000000000008',annotated:false},{startUtc:d.startUtc,endUtc:'2026-11-26T23:15:00Z',energyKwh:'1.00000000000000000001',powerKw:'4.00000000000000000004',annotated:false}];
 }
 assert.deepEqual(await getDurationCurve(1,d.from,d.to,'5',json(d)),d);
 [d.series[0].peaks.items[1],d.series[0].peaks.items[2]]=[d.series[0].peaks.items[2],d.series[0].peaks.items[1]];
 await assert.rejects(getDurationCurve(1,d.from,d.to,'5',json(d)),ApiError);
});
