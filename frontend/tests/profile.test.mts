import assert from 'node:assert/strict';
import test from 'node:test';
import {getTypicalProfile,ApiError} from '../src/lib/api/client.ts';
const fetchJson=(body:unknown):typeof fetch=>async()=>new Response(JSON.stringify(body));
function fixture(){
 const value=()=>({usableIntervals:4,annotatedIntervals:1,contributingDays:1,energyKwh:'9007199254740993.00000000000000000001',averagePowerKw:'9007199254740993',coveragePercent:'100'});
 const empty=()=>({usableIntervals:0,annotatedIntervals:0,contributingDays:0,energyKwh:null,averagePowerKw:null,coveragePercent:null});
 return {meter:{id:1,name:'SE Demo 01'},from:'2026-11-27',to:'2026-11-27',timezone:'Europe/Ljubljana',intervalMinutes:15,valueBasis:'coveredIntervals',divisionDecimalPlaces:12,
  groups:[{kind:'weekday',dayCount:1,hours:Array.from({length:24},(_,hour)=>({hour,expectedIntervals:4,import:value(),export:value()}))},
   {kind:'weekend',dayCount:0,hours:Array.from({length:24},(_,hour)=>({hour,expectedIntervals:0,import:empty(),export:empty()}))}]};
}
test('typical profile preserves decimal strings, covered intervals, flags and a group with no calendar days',async()=>{
 const body=fixture();assert.deepEqual(await getTypicalProfile(1,body.from,body.to,fetchJson(body)),body);
 const fetcher:typeof fetch=async path=>{assert.equal(path,'/api/meters/1/profile?from=2026-11-27&to=2026-11-27');return new Response(JSON.stringify(body));};
 assert.equal((await getTypicalProfile(1,body.from,body.to,fetcher)).groups[0].hours[0].import.energyKwh,'9007199254740993.00000000000000000001');
});
test('typical profile rejects wrong days, reordered hours, invalid precision and inconsistent coverage',async()=>{
 for(const mutate of [
  (b:ReturnType<typeof fixture>)=>{b.groups[0].dayCount=2;},
  (b:ReturnType<typeof fixture>)=>{b.groups[0].kind='weekend';},
  (b:ReturnType<typeof fixture>)=>{b.groups[0].hours[0].hour=1;},
  (b:ReturnType<typeof fixture>)=>{b.groups[0].hours[0].import.usableIntervals=5;},
  (b:ReturnType<typeof fixture>)=>{b.groups[0].hours[0].import.averagePowerKw='NaN';},
  (b:ReturnType<typeof fixture>)=>{b.groups[1].hours[0].expectedIntervals=4;},
  (b:ReturnType<typeof fixture>)=>{b.groups[1].hours[0].import.averagePowerKw='0';},
  (b:ReturnType<typeof fixture>)=>{b.groups[0].hours[0].import.annotatedIntervals=5;},
 ]){const b=fixture();mutate(b);await assert.rejects(getTypicalProfile(1,'2026-11-27','2026-11-27',fetchJson(b)),ApiError);}
 await assert.rejects(getTypicalProfile(1,'2020-01-01','2026-01-01'),ApiError);
});
