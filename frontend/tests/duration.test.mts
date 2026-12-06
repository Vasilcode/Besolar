import assert from 'node:assert/strict';import test from 'node:test';
import {getDurationCurve,ApiError} from '../src/lib/api/client.ts';
const json=(v:unknown):typeof fetch=>async()=>new Response(JSON.stringify(v));
function fixture(){
 const value={intervalCount:1,energyKwh:'1',averagePowerKw:'4',maximumPowerKw:'4',peakIntervalEndUtc:'2026-11-26T23:15:00Z'};
 const analysis={valueBasis:'availableIntervals',qualityStatus:'unannotated',divisionDecimalPlaces:12,coverage:{expectedIntervals:96,receivedIntervals:1,usableIntervals:1,missingIntervals:95,duplicateIntervals:0,invalidReadings:0,annotatedIntervals:0,unannotatedIntervals:1,coveredSeconds:900,receivedPercent:'1.041666666667',usablePercent:'1.041666666667',status:'partial'},available:value,unannotated:value};
 return {meter:{id:1,name:'SE Demo 01'},from:'2026-11-27',to:'2026-11-27',timezone:'Europe/Ljubljana',intervalMinutes:15,startUtc:'2026-11-26T23:00:00Z',endUtc:'2026-11-27T23:00:00Z',valueBasis:'usableIntervals',series:['import','export'].map(direction=>({direction,analysis:structuredClone(analysis),sourceLevelCount:1,sampled:false,points:[{powerKw:'4',atOrAboveIntervals:1,hours:'0.25',percent:'100'}],threshold:{powerKw:'5',aboveIntervals:0,aboveHours:'0',abovePercent:'0'}}))};
}
test('duration preserves exact threshold results and cumulative point semantics',async()=>{const d=fixture();assert.deepEqual(await getDurationCurve(1,d.from,d.to,'05.000',json(d)),d);});
test('duration rejects wrong thresholds, counts, endpoints and sampled claims',async()=>{
 for(const mutate of [(d:ReturnType<typeof fixture>)=>{d.series[0].threshold.powerKw='4';},(d:ReturnType<typeof fixture>)=>{d.series[0].points[0].hours='1';},(d:ReturnType<typeof fixture>)=>{d.series[0].points[0].percent='99';},(d:ReturnType<typeof fixture>)=>{d.series[0].sampled=true;},(d:ReturnType<typeof fixture>)=>{d.series[0].threshold.aboveIntervals=2;},(d:ReturnType<typeof fixture>)=>{d.series[0].sourceLevelCount=2;}]){const d=fixture();mutate(d);await assert.rejects(getDurationCurve(1,d.from,d.to,'5',json(d)),ApiError);}
 await assert.rejects(getDurationCurve(1,'2026-11-27','2026-11-27','-1'),ApiError);await assert.rejects(getDurationCurve(1,'2026-11-27','2026-11-27','1e2'),ApiError);
});
