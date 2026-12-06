import assert from 'node:assert/strict';import test from 'node:test';
import {getEnergyFinance,ApiError} from '../src/lib/api/client.ts';
const json=(v:unknown):typeof fetch=>async()=>new Response(JSON.stringify(v));
function fixture(){
 const value=(energy:string)=>({intervalCount:96,energyKwh:energy,averagePowerKw:'4.166666666667',maximumPowerKw:'8',peakIntervalEndUtc:'2026-11-26T23:15:00Z'});
 const analysis=(energy:string)=>({valueBasis:'availableIntervals',qualityStatus:'unannotated',divisionDecimalPlaces:12,coverage:{expectedIntervals:96,receivedIntervals:96,usableIntervals:96,missingIntervals:0,duplicateIntervals:0,invalidReadings:0,annotatedIntervals:0,unannotatedIntervals:96,coveredSeconds:86400,receivedPercent:'100',usablePercent:'100',status:'complete'},available:value(energy),unannotated:value(energy)});
 const balance={intervalCount:96,importEnergyKwh:'100',exportEnergyKwh:'50',netImportKwh:'50',direction:'netImport'};
 const power=analysis('100');power.available.energyKwh=null as never;power.unannotated.energyKwh=null as never;
 return {meter:{id:1,name:'SE Demo 01'},from:'2026-11-27',to:'2026-11-27',startUtc:'2026-11-26T23:00:00Z',endUtc:'2026-11-27T23:00:00Z',timezone:'Europe/Ljubljana',intervalMinutes:15,model:'separateEnergy',priceBasis:'excludingVat',importPriceEurKwh:'0.15',exportPriceEurKwh:'0.05',summary:{series:[{readingType:'import',label:'Odjem',quantity:'energy',direction:'import',unit:'kWh',analysis:analysis('100')},{readingType:'export',label:'Oddaja',quantity:'energy',direction:'export',unit:'kWh',analysis:analysis('50')},{readingType:'power',label:'Moč',quantity:'power',direction:'import',unit:'kW',analysis:power}],energyBalance:{valueBasis:'matchedIntervals',expectedIntervals:96,matchedIntervals:96,complete:true,annotatedIntervals:0,available:balance,unannotated:balance}},valuation:{status:'ready',currency:'EUR',rounding:'lineItemsHalfEven2',importCostEur:'15.00',exportValueEur:'2.50',balanceEur:'-12.50',direction:'negative'}};
}
test('finance posts explicit decimal prices without query parameters and preserves coherent cents',async()=>{
 const d=fixture();const f:typeof fetch=async(path,init)=>{assert.equal(path,'/api/meters/1/finance');assert.equal(init?.method,'POST');assert.equal((init?.headers as Record<string,string>)['Content-Type'],'application/json');const body=JSON.parse(String(init?.body));assert.equal(body.importPriceEurKwh,'0.150000');assert.equal(body.exportPriceEurKwh,'0.05');assert.equal(body.flatPricesConfirmed,true);assert.equal(body.model,'separateEnergy');return new Response(JSON.stringify(d));};
 assert.deepEqual(await getEnergyFinance(1,d.from,d.to,'0.150000','0.05',true,f),d);
});
test('finance rejects unknown prices, missing acknowledgement, wrong models and inconsistent cent totals',async()=>{
 for(const mutate of [(d:ReturnType<typeof fixture>)=>{d.model='annualNetting';},(d:ReturnType<typeof fixture>)=>{d.importPriceEurKwh='0.16';},(d:ReturnType<typeof fixture>)=>{d.valuation.balanceEur='-12.49';},(d:ReturnType<typeof fixture>)=>{d.valuation.direction='positive';},(d:ReturnType<typeof fixture>)=>{d.valuation.importCostEur='-15.00';},(d:ReturnType<typeof fixture>)=>{d.valuation.status='incomplete';}]){const d=fixture();mutate(d);await assert.rejects(getEnergyFinance(1,d.from,d.to,'0.15','0.05',true,json(d)),ApiError);}
 await assert.rejects(getEnergyFinance(1,'2026-11-27','2026-11-27','','0',true),ApiError);await assert.rejects(getEnergyFinance(1,'2026-11-27','2026-11-27','0','0',false),ApiError);
});
