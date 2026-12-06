import assert from 'node:assert/strict';
import test from 'node:test';
import {ApiError,getNightReport} from '../src/lib/api/client.ts';
import type {NightValue} from '../src/lib/types/energy.ts';

const json=(body:unknown):typeof fetch=>async()=>new Response(JSON.stringify(body));
function value(expected:number,empty=false):NightValue{
 return {expectedIntervals:expected,receivedIntervals:empty?0:expected,usableIntervals:empty?0:expected,missingIntervals:empty?expected:0,duplicateIntervals:0,invalidReadings:0,annotatedIntervals:0,coveredSeconds:empty?0:expected*900,coveragePercent:expected===0?null:empty?'0':'100',energyKwh:empty||expected===0?null:'0',averagePowerKw:empty||expected===0?null:'0'};
}
function fixture(empty=false){
 const start=Date.parse('2026-11-19T23:00:00Z'),end=Date.parse('2026-11-23T23:00:00Z');
 const iso=(n:number)=>new Date(n).toISOString().replace('.000Z','Z');
 const nights=Array.from({length:5},(_,i)=>{
  const date=`2026-11-${19+i}`,fs=Date.parse(`${date}T21:00:00Z`),fe=fs+8*3600000,a=Math.max(start,fs),b=Math.min(end,fe),n=(b-a)/900000,partial=a!==fs||b!==fe;
  return {date,fullStartUtc:iso(fs),fullEndUtc:iso(fe),startUtc:iso(a),endUtc:iso(b),calendarPartial:partial,expectedFullIntervals:32,import:value(n,empty),export:value(n,empty),lowerDecileImportPowerKw:!empty&&!partial?'0':null};
 });
 return {meter:{id:1,name:'Demo'},from:'2026-11-20',to:'2026-11-23',timezone:'Europe/Ljubljana',intervalMinutes:15,timestampMeaning:'intervalEnd',valueBasis:'availableNightIntervals',divisionDecimalPlaces:12,startUtc:iso(start),endUtc:iso(end),startHour:22,endHour:6,
  summary:{import:value(128,empty),export:value(128,empty),wholeNights:3,partialNights:2,nonexistentWindows:0,baseline:{method:'medianNightP10NearestRank',minimumNights:3,minimumIntervalsPerNight:12,eligibleNights:empty?0:3,annotatedIntervals:0,estimateKw:empty?null:'0',unavailableReason:empty?'insufficientCompleteNights':null}},nights};
}
test('night report preserves real zeros, partial edges and absence of an estimate on missing data',async()=>{
 for(const empty of [false,true]){const d=fixture(empty);const fetcher:typeof fetch=async path=>{assert.equal(path,'/api/meters/1/night?from=2026-11-20&to=2026-11-23&startHour=22&endHour=6');return new Response(JSON.stringify(d));};assert.deepEqual(await getNightReport(1,d.from,d.to,22,6,fetcher),d);}
});
test('night report rejects inconsistent windows, counts and unsupported baseline claims',async()=>{
 const mutations=[
  (d:ReturnType<typeof fixture>)=>{d.nights[0].calendarPartial=false;},
  (d:ReturnType<typeof fixture>)=>{d.nights[1].startUtc='2026-11-20T21:01:00Z';},
  (d:ReturnType<typeof fixture>)=>{d.nights[0].lowerDecileImportPowerKw='0';},
  (d:ReturnType<typeof fixture>)=>{d.nights[1].import.usableIntervals=33;},
  (d:ReturnType<typeof fixture>)=>{d.summary.import.expectedIntervals=129;},
  (d:ReturnType<typeof fixture>)=>{d.summary.baseline.eligibleNights=4;},
  (d:ReturnType<typeof fixture>)=>{d.summary.baseline.minimumNights=2;},
  (d:ReturnType<typeof fixture>)=>{d.nights.splice(1,1);},
  (d:ReturnType<typeof fixture>)=>{d.nights[0].date='2026-11-18';},
  (d:ReturnType<typeof fixture>)=>{d.endHour=7;},
 ];
 for(const mutate of mutations){const d=fixture();mutate(d);await assert.rejects(getNightReport(1,d.from,d.to,22,6,json(d)),ApiError);}
 const d=fixture(true);d.summary.baseline.estimateKw='0';await assert.rejects(getNightReport(1,d.from,d.to,22,6,json(d)),ApiError);
});
test('night report validates filters before sending a request',async()=>{
 let called=false;const fetcher:typeof fetch=async()=>{called=true;return new Response();};
 for(const [from,to,start,end] of [['2026-02-30','2026-03-01',22,6],['2026-11-20','2026-11-23',6,6],['2026-11-20','2026-11-23',24,6],['2026-11-20','2026-11-23',22,1.5],['2020-01-01','2026-01-01',22,6]] as const)await assert.rejects(getNightReport(1,from,to,start,end,fetcher),ApiError);
 assert.equal(called,false);
});
test('night report keeps a nonexistent spring hour distinct from measured zero',async()=>{
 const d=fixture(true);Object.assign(d,{from:'2026-03-29',to:'2026-03-29',startUtc:'2026-03-28T23:00:00Z',endUtc:'2026-03-29T22:00:00Z',startHour:2,endHour:3});
 d.nights=[{date:'2026-03-29',fullStartUtc:'2026-03-29T01:00:00Z',fullEndUtc:'2026-03-29T01:00:00Z',startUtc:'2026-03-29T01:00:00Z',endUtc:'2026-03-29T01:00:00Z',calendarPartial:false,expectedFullIntervals:0,import:value(0,true),export:value(0,true),lowerDecileImportPowerKw:null}];
 Object.assign(d.summary,{import:value(0,true),export:value(0,true),wholeNights:0,partialNights:0,nonexistentWindows:1});
 assert.deepEqual(await getNightReport(1,d.from,d.to,2,3,json(d)),d);
 d.nights[0].import.energyKwh='0';await assert.rejects(getNightReport(1,d.from,d.to,2,3,json(d)),ApiError);
});
