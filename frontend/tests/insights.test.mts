import assert from 'node:assert/strict';
import test from 'node:test';
import {getInsights,ApiError} from '../src/lib/api/client.ts';
const json=(v:unknown):typeof fetch=>async()=>new Response(JSON.stringify(v));
function fixture(empty=false){
 const value={intervalCount:empty?0:96,energyKwh:empty?null:'0',averagePowerKw:empty?null:'0',maximumPowerKw:empty?null:'0',peakIntervalEndUtc:empty?null:'2026-11-26T23:15:00Z'};
 const analysis={valueBasis:'availableIntervals',qualityStatus:'unannotated',divisionDecimalPlaces:12,coverage:{expectedIntervals:96,receivedIntervals:empty?0:96,usableIntervals:empty?0:96,missingIntervals:empty?96:0,duplicateIntervals:0,invalidReadings:0,annotatedIntervals:0,unannotatedIntervals:empty?0:96,coveredSeconds:empty?0:86400,receivedPercent:empty?'0':'100',usablePercent:empty?'0':'100',status:empty?'empty':'complete'},available:value,unannotated:value};
 const evidence=(values:Record<string,string>)=>Object.entries(values).map(([key,value])=>({key,value}));
 const findings=['import','export'].flatMap(direction=>empty?[{id:`noData:${direction}`,kind:'noData',priority:'data',direction,source:'quality',evidence:evidence({missingIntervals:'96',duplicateIntervals:'0',invalidReadings:'0'}),focus:null}]:[
 {id:`historicalWithinRange:${direction}`,kind:'historicalWithinRange',priority:'information',direction,source:'patterns',evidence:evidence({comparableHours:'24',aboveHours:'0',belowHours:'0',insufficientHistoryHours:'0',incompleteHours:'0'}),focus:null},
 {id:`zeroMeasurements:${direction}`,kind:'zeroMeasurements',priority:'information',direction,source:'load',evidence:evidence({maximumPowerKw:'0',maximumOccurrences:'96',thresholdKw:'5'}),focus:{startUtc:'2026-11-26T23:00:00Z',endUtc:'2026-11-26T23:15:00Z'}}]);
 if(!empty)findings.push({id:'nightBaselineUnavailable:import',kind:'nightBaselineUnavailable',priority:'information',direction:'import',source:'night',evidence:evidence({eligibleNights:'0',minimumNights:'3'}),focus:null});
 return {meter:{id:1,name:'Demo'},from:'2026-11-27',to:'2026-11-27',timezone:'Europe/Ljubljana',intervalMinutes:15,timestampMeaning:'intervalEnd',startUtc:'2026-11-26T23:00:00Z',endUtc:'2026-11-27T23:00:00Z',referenceFrom:'2026-10-02',referenceTo:'2026-11-26',method:'evidenceRulesV1',startHour:22,endHour:6,thresholdKw:'5',series:['import','export'].map(direction=>({direction,analysis:structuredClone(analysis)})),findings};
}
test('insights preserve empty data versus measured zero and declared methods/settings',async()=>{
 for(const empty of [false,true]){const d=fixture(empty);assert.deepEqual(await getInsights(1,d.from,d.to,'05.000',22,6,json(d)),d);}
});
test('insights reject unsupported kinds, forged evidence, missing sources and date leakage',async()=>{
 const mutations:Array<(d:ReturnType<typeof fixture>)=>void>=[d=>{d.findings[0].kind='deviceDetected';},d=>{d.findings[0].priority='danger';},d=>{d.findings[0].source='load';},d=>{d.findings.push(d.findings[0]);},d=>{d.findings[0].evidence[0].value='23';},d=>{d.findings[0].evidence[0].key='profitEur';},d=>{d.referenceTo=d.from;},d=>{d.referenceFrom='2026-10-03';},d=>{d.thresholdKw='6';},d=>{d.startHour=21;},d=>{d.findings.pop();},d=>{d.findings[1].focus!.endUtc='2026-11-26T23:30:00Z';},d=>{d.findings[1].evidence[0].value='1';},d=>{d.findings.at(-1)!.evidence[0].value='3';}];
 for(const mutate of mutations){const d=fixture();mutate(d);await assert.rejects(getInsights(1,d.from,d.to,'5',22,6,json(d)),ApiError);}
});
test('insights reject claims on an empty series and incorrect missing counts',async()=>{
 const d=fixture(true);d.findings[0].evidence[0].value='95';await assert.rejects(getInsights(1,d.from,d.to,'5',22,6,json(d)),ApiError);
 const other=fixture(true);other.findings[0]=fixture().findings[1];await assert.rejects(getInsights(1,other.from,other.to,'5',22,6,json(other)),ApiError);
});
test('insight settings and maximum range are validated before making a request',async()=>{
 let called=false;const f:typeof fetch=async()=>{called=true;return new Response();};
 for(const [a,b,t,start,end] of [['2026-01-01','2026-02-01','5',22,6],['2026-02-30','2026-03-01','5',22,6],['2026-11-27','2026-11-27','-1',22,6],['2026-11-27','2026-11-27','5',6,6],['2026-11-27','2026-11-27','5',24,6]] as const)await assert.rejects(getInsights(1,a,b,t,start,end,f),ApiError);
 assert.equal(called,false);
});
function reviewFixture(){
 const d=fixture();for(const key of ['available','unannotated'] as const)d.series[0].analysis[key]={...d.series[0].analysis[key],energyKwh:'192',averagePowerKw:'8',maximumPowerKw:'8'};
 d.findings[0]={...d.findings[0],id:'historicalDeviation:import',kind:'historicalDeviation',priority:'review',evidence:d.findings[0].evidence.map(v=>v.key==='aboveHours'?{...v,value:'3'}:v)};
 d.findings[1]={...d.findings[1],id:'thresholdDuration:import',kind:'thresholdDuration',priority:'review',evidence:Object.entries({thresholdKw:'5',aboveIntervals:'96',aboveDurationHours:'24',abovePercent:'100',aboveEnergyKwh:'192',runCount:'1',longestHours:'24'}).map(([key,value])=>({key,value})),focus:{startUtc:d.startUtc,endUtc:d.endUtc}};return d;
}
test('review findings validate duration evidence and reject invented persistent days',async()=>{
 const d=reviewFixture();assert.deepEqual(await getInsights(1,d.from,d.to,'5',22,6,json(d)),d);
 for(const [key,value] of [['longestHours','23.75'],['aboveIntervals','97'],['abovePercent','50'],['thresholdKw','0.5']]){const r=reviewFixture();r.findings[1].evidence.find(v=>v.key===key)!.value=value;await assert.rejects(getInsights(1,r.from,r.to,'5',22,6,json(r)),ApiError);}
 const r=reviewFixture();r.findings[0]={...r.findings[0],id:'persistentAbove:import',kind:'persistentAbove',focus:{startUtc:r.startUtc,endUtc:r.endUtc},evidence:[...r.findings[0].evidence.map(v=>v.key==='aboveHours'?{...v,value:'9'}:v),{key:'runDays',value:'3'},{key:'affectedHours',value:'9'}]};await assert.rejects(getInsights(1,r.from,r.to,'5',22,6,json(r)),ApiError);
});
