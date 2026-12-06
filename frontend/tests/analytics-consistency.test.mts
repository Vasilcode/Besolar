import assert from 'node:assert/strict';
import test from 'node:test';
import {ApiError, getDailyMeasurements, getPeriodAnalytics} from '../src/lib/api/client.ts';
import {dailyIntervals, dailyReadingStates, dailySourceCsv, intervalClock, metricLabel} from '../src/lib/charts/daily.ts';
import {balanceExplanation, energyStatus, netDifferenceExplanation} from '../src/lib/charts/overview.ts';
const fetchJson=(v:unknown):typeof fetch=>async()=>new Response(JSON.stringify(v));

function fixture(extra=false) {
 const startUtc='2026-11-26T23:00:00Z', endUtc='2026-11-27T23:00:00Z';
 const values=(power=false)=>({intervalCount:96,energyKwh:power?null:'96',averagePowerKw:'4',maximumPowerKw:'4',peakIntervalEndUtc:'2026-11-26T23:15:00Z'});
 const analysis=(invalid=false,power=false)=>({valueBasis:'availableIntervals',qualityStatus:'unannotated',divisionDecimalPlaces:12,coverage:{expectedIntervals:96,receivedIntervals:96,usableIntervals:96,missingIntervals:0,duplicateIntervals:0,invalidReadings:invalid?1:0,annotatedIntervals:0,unannotatedIntervals:96,coveredSeconds:86400,receivedPercent:'100',usablePercent:'100',status:invalid?'partial':'complete'},available:values(power),unannotated:values(power)});
 const series=[['energy','import'],['energy','export'],['power','import']].map(([quantity,direction],i)=>({readingType:String(i),label:direction,unit:quantity==='energy'?'kWh':'kW',quantity,direction,analysis:analysis(extra&&i===0,quantity==='power')}));
 const balanceValue={intervalCount:96,importEnergyKwh:'96',exportEnergyKwh:'96',netImportKwh:'0',direction:'balanced'};
 const energyBalance={valueBasis:'matchedIntervals',expectedIntervals:96,matchedIntervals:96,complete:!extra,annotatedIntervals:0,available:balanceValue,unannotated:balanceValue};
 const summary={series,energyBalance};
 return {meter:{id:1,name:'Kontrola'},from:'2026-11-27',to:'2026-11-27',timezone:'Europe/Ljubljana',intervalMinutes:15,timestampMeaning:'intervalEnd',resolution:'day',startUtc,endUtc,summary,buckets:[{label:'2026-11-27',startUtc,endUtc,calendarPartial:false,...summary}]};
}

test('complete matching coverage still requires valid source series for a complete period balance',async()=>{
 for(const extra of [false,true]) {
  const d=fixture(extra),result=await getPeriodAnalytics(1,d.from,d.to,'day',fetchJson(d));
  assert.equal(energyStatus(result.summary.series[0].analysis,result.summary.series[1].analysis).complete,!extra);
  assert.equal(result.summary.energyBalance.complete,!extra);
  assert.equal(balanceExplanation(result.summary.energyBalance).includes('enako količino'),!extra);
  if(extra) {
   d.summary.energyBalance.complete=true;
   await assert.rejects(getPeriodAnalytics(1,d.from,d.to,'day',fetchJson(d)),ApiError);
  }
 }
});

test('daily source records remain inspectable while invalid and duplicate intervals stay out of chart values',async()=>{
 for(const [date,startUtc,endUtc,count] of [
  ['2026-03-29','2026-03-28T23:00:00Z','2026-03-29T22:00:00Z',92],
  ['2026-10-25','2026-10-24T22:00:00Z','2026-10-25T23:00:00Z',100]
 ] as const) {
  const start=Date.parse(startUtc);
  const row=(id:string,delta:number,value:string)=>({id,timestamp:new Date(start+delta).toISOString(),value,hasQualityFlags:true,readingQualities:[{code:'unclassified'}]});
  const rows=[row('9007199254740993',900000,'0'),row('2',1800000,'1.00000000000000000001'),row('3',1800000,'1'),row('4',2700000,'-1'),row('5',3600001,'99')];
  const raw={meter:{id:1,name:'Kontrola'},date,timezone:'Europe/Ljubljana',intervalMinutes:15,timestampMeaning:'intervalEnd',startUtc,endUtc,energyBalance:null,series:[{readingType:'import',label:'Prevzem',unit:'kWh',quantity:'energy',direction:'import',analysis:null,summary:{count:5,qualityFlagCount:5,maximum:'99'},measurements:rows}]};
  const parsed=await getDailyMeasurements(1,date,fetchJson(raw));
  assert.deepEqual(parsed.series[0].measurements,rows);
  const states=dailyReadingStates(rows,startUtc,endUtc,15);
  assert.deepEqual([...states.values()],['usable','duplicate','duplicate','invalid','offGrid']);
  const points=dailyIntervals(rows,startUtc,endUtc,15);
  assert.equal(points.length,count);
  assert.equal(points[0].value,0);
  assert.equal(points.filter(p=>p.value!==null).length,1);
  assert.equal(points[1].reason,'duplicate');
  assert.equal(points[2].reason,'invalid');
  assert.equal(points[3].reason,'missing');
  assert.equal(intervalClock(points,endUtc).tickLabel(Date.parse(endUtc)),'24:00');
  const reversed=structuredClone(raw);reversed.series[0].measurements.reverse();
  await assert.rejects(getDailyMeasurements(1,date,fetchJson(reversed)),ApiError);
 }
});

test('rendered amounts keep half-even ties, signs, carry and full integer precision consistent with Rust reports',()=>{
 for(const [value,expected] of [['1.2345','1,234'],['1.2355','1,236'],['9.9995','10'],['-0.0005','0'],['-0.0015','-0,002'],['9007199254740993.00000000000000000001','9.007.199.254.740.993'],['0.00000000000000000001','0']])assert.equal(metricLabel(value),expected);
});


test('daily and exported-report wording never claims zero excess for a tiny nonzero difference',()=>{
 assert.match(netDifferenceExplanation('0.00000000000000000001'),/manj kot 0,001/);
 assert.match(netDifferenceExplanation('-0.00000000000000000001'),/Oddaja je za manj kot/);
 assert.match(netDifferenceExplanation('0'),/enako količino/);
});


test('daily CSV preserves exact source values and IDs without inventing off-grid interval starts',()=>{
 const rows=[{id:'18446744073709551615',timestamp:'2026-11-27T00:15:00Z',value:'-0.1234567890123456789',hasQualityFlags:true,readingQualities:[]},{id:'2',timestamp:'2026-11-27T00:16:00Z',value:'0',hasQualityFlags:false,readingQualities:null}];
 const text=dailySourceCsv(rows,{startUtc:'2026-11-26T23:00:00Z',endUtc:'2026-11-27T23:00:00Z',intervalMinutes:15,meter:{id:1,name:'  =HYPERLINK("test")'},readingType:'energy',unit:'kWh'});
 assert.ok(text.startsWith('\uFEFF'));
 assert.match(text,/'  =HYPERLINK/);
 assert.match(text,/-0.1234567890123456789/);
 assert.match(text,/18446744073709551615/);
 assert.match(text,/;"";"2026-11-27T00:16:00Z"/);
 assert.match(text,/"invalid";"false"/);
 assert.match(text,/"offGrid";"false"/);
 assert.ok(text.endsWith('\r\n'));
});
