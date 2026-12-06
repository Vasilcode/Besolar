import assert from 'node:assert/strict';
import test from 'node:test';
import {getMeasurementQuality,ApiError} from '../src/lib/api/client.ts';
const json=(v:unknown):typeof fetch=>async()=>new Response(JSON.stringify(v));
function fixture(empty=false){
 const group=()=>({intervalCount:0,totalRanges:0,truncated:false,items:[] as {startUtc:string;endUtc:string;intervals:number}[]});
 const values=(power:boolean)=>({intervalCount:empty?0:96,energyKwh:empty||power?null:'0',averagePowerKw:empty?null:'0',maximumPowerKw:empty?null:'0',peakIntervalEndUtc:empty?null:'2026-11-26T23:15:00Z'});
 const analysis=(power:boolean)=>({valueBasis:'availableIntervals',qualityStatus:'unannotated',divisionDecimalPlaces:12,coverage:{expectedIntervals:96,receivedIntervals:empty?0:96,usableIntervals:empty?0:96,missingIntervals:empty?96:0,duplicateIntervals:0,invalidReadings:0,annotatedIntervals:0,unannotatedIntervals:empty?0:96,coveredSeconds:empty?0:86400,receivedPercent:empty?'0':'100',usablePercent:empty?'0':'100',status:empty?'empty':'complete'},available:values(power),unannotated:values(power)});
 return {meter:{id:1,name:'Demo'},from:'2026-11-27',to:'2026-11-27',timezone:'Europe/Ljubljana',intervalMinutes:15,timestampMeaning:'intervalEnd',startUtc:'2026-11-26T23:00:00Z',endUtc:'2026-11-27T23:00:00Z',rangeLimit:100,series:[['energy','import'],['energy','export'],['power','import']].map(([quantity,direction],i)=>({readingType:String(i),label:direction,unit:quantity==='energy'?'kWh':'kW',quantity,direction,analysis:analysis(quantity==='power'),zeroIntervals:empty?0:96,lastReceivedIntervalEndUtc:empty?null:'2026-11-27T23:00:00Z',lastUsableIntervalEndUtc:empty?null:'2026-11-27T23:00:00Z',missing:empty?{intervalCount:96,totalRanges:1,truncated:false,items:[{startUtc:'2026-11-26T23:00:00Z',endUtc:'2026-11-27T23:00:00Z',intervals:96}]}:group(),duplicate:group(),invalid:group(),annotated:group()}))};
}
test('quality preserves real zeros, explicit empty ranges and end-stamped metadata',async()=>{
 for(const empty of [false,true]){const d=fixture(empty);const fetcher:typeof fetch=async path=>{assert.equal(path,'/api/meters/1/quality?from=2026-11-27&to=2026-11-27');return new Response(JSON.stringify(d));};assert.deepEqual(await getMeasurementQuality(1,d.from,d.to,fetcher),d);}
});
test('quality rejects contradictory last readings, source roles, counts and range limits',async()=>{
 for(const change of [(d:ReturnType<typeof fixture>)=>{d.series[0].zeroIntervals=97;},(d:ReturnType<typeof fixture>)=>{d.series[0].lastUsableIntervalEndUtc='2026-11-28T00:00:00Z';},(d:ReturnType<typeof fixture>)=>{d.series[2].direction='export';},(d:ReturnType<typeof fixture>)=>{d.rangeLimit=200;},(d:ReturnType<typeof fixture>)=>{d.series[0].missing.intervalCount=1;}]){const d=fixture();change(d);await assert.rejects(getMeasurementQuality(1,d.from,d.to,json(d)),ApiError);}
});
test('quality rejects off-grid and unmerged adjacent ranges and fabricated readings on empty data',async()=>{
 const changes=[(d:ReturnType<typeof fixture>)=>{d.series[0].missing.items[0].startUtc='2026-11-26T23:01:00Z';},(d:ReturnType<typeof fixture>)=>{d.series[0].lastReceivedIntervalEndUtc=d.endUtc;},(d:ReturnType<typeof fixture>)=>{d.series[0].missing.totalRanges=2;d.series[0].missing.items=[{startUtc:d.startUtc,endUtc:'2026-11-27T11:00:00Z',intervals:48},{startUtc:'2026-11-27T11:00:00Z',endUtc:d.endUtc,intervals:48}];}];
 for(const change of changes){const d=fixture(true);change(d);await assert.rejects(getMeasurementQuality(1,d.from,d.to,json(d)),ApiError);}
 let called=false;await assert.rejects(getMeasurementQuality(1,'2026-02-30','2026-03-01',async()=>{called=true;return new Response();}),ApiError);assert.equal(called,false);
});
