import assert from 'node:assert/strict';
import test from 'node:test';
import {balanceExplanation,countLabel,energyStatus,shiftCalendarDay} from '../src/lib/charts/overview.ts';
import {dailyIntervals,intervalClock,dailyReadingStates,dailySourceCsv,localDateTime} from '../src/lib/charts/daily.ts';
import type {SeriesAnalysis,EnergyBalance} from '../src/lib/types/energy.ts';

const series=(expected=96):SeriesAnalysis=>({valueBasis:'availableIntervals',qualityStatus:'unannotated',divisionDecimalPlaces:12,coverage:{expectedIntervals:expected,receivedIntervals:expected,usableIntervals:expected,missingIntervals:0,duplicateIntervals:0,invalidReadings:0,annotatedIntervals:0,unannotatedIntervals:expected,coveredSeconds:expected*900,receivedPercent:'100',usablePercent:'100',status:'complete'},available:{intervalCount:expected,energyKwh:'0',averagePowerKw:'0',maximumPowerKw:'0',peakIntervalEndUtc:'2026-11-27T23:00:00Z'},unannotated:{intervalCount:expected,energyKwh:'0',averagePowerKw:'0',maximumPowerKw:'0',peakIntervalEndUtc:'2026-11-27T23:00:00Z'}});
test('Slovenian count labels distinguish singular, dual and plural forms', () => {
 const counts = [0, 1, 2, 3, 4, 5, 11, 12, 21, 101, 102, 103];
 assert.deepEqual(counts.map(count => countLabel(count, 'record')), [
  '0 odčitkov', '1 odčitek', '2 odčitka', '3 odčitki', '4 odčitki', '5 odčitkov',
  '11 odčitkov', '12 odčitkov', '21 odčitkov', '101 odčitek', '102 odčitka', '103 odčitki',
 ]);
 assert.equal(countLabel(2, 'chart'), '2 grafa');
 assert.equal(countLabel(2, 'table'), '2 tabeli');
 assert.equal(countLabel(3, 'day'), '3 dnevi');
 assert.equal(countLabel(4, 'range'), '4 obdobja');
});

test('overview completeness uses both energy directions, actual interval counts and preserves annotations',()=>{
 for(const count of [92,96,100]){const a=series(count),b=series(count);a.coverage.annotatedIntervals=1;const status=energyStatus(a,b);assert.equal(status.complete,true);assert.equal(status.annotated,true);assert.deepEqual(status.details,[]);}
 const a=series(),b=series();Object.assign(b.coverage,{usableIntervals:92,duplicateIntervals:4,status:'partial'});
 const status=energyStatus(a,b);assert.equal(status.complete,false);assert.match(status.details[0],/Podvojeni intervali: 4/);assert.doesNotMatch(status.details[0],/Manjkajo/);
 Object.assign(b.coverage,{receivedIntervals:92,duplicateIntervals:0,missingIntervals:4});assert.match(energyStatus(a,b).details[0],/Manjkajo 4 meritve/);
 Object.assign(b.coverage,{receivedIntervals:96,missingIntervals:0,invalidReadings:4});assert.match(energyStatus(a,b).details[0],/Neveljavni zapisi: 4/);
 assert.equal(energyStatus(null,null).empty,true);assert.equal(energyStatus(series(),null).complete,false);
});

test('balance wording preserves direction and never presents partial overlap as a full-day difference',()=>{
 const balance={complete:true,available:{netImportKwh:'4.3',direction:'netImport'}} as EnergyBalance;
 assert.equal(balanceExplanation(balance),'Prevzeli ste 4,3 kWh več, kot ste oddali.');
 balance.available.netImportKwh='-4.3';balance.available.direction='netExport';assert.equal(balanceExplanation(balance),'Oddali ste 4,3 kWh več, kot ste prevzeli.');
 balance.available.netImportKwh='0';balance.available.direction='balanced';assert.match(balanceExplanation(balance),/enako količino/);
 balance.available.netImportKwh='0.00001';balance.available.direction='netImport';assert.match(balanceExplanation(balance),/manj kot 0,001/);
 balance.complete=false;assert.doesNotMatch(balanceExplanation(balance),/0,001/);assert.match(balanceExplanation(balance,'period'),/celotnega obdobja/);
});

test('calendar navigation follows local calendar dates across DST, year and leap-day boundaries',()=>{
 assert.equal(shiftCalendarDay('2026-03-29',-1),'2026-03-28');assert.equal(shiftCalendarDay('2026-10-25',1),'2026-10-26');assert.equal(shiftCalendarDay('2024-03-01',-1),'2024-02-29');assert.equal(shiftCalendarDay('2026-12-31',1),'2027-01-01');
});

test('interval rendering separates real zeros, annotations, gaps, negative values and duplicate timestamps',()=>{
 const row=(id:string,timestamp:string,value:string)=>({id,timestamp,value,hasQualityFlags:true,readingQualities:[]});
 const points=dailyIntervals([row('1','2026-11-27T00:15:00Z','0'),row('2','2026-11-27T00:45:00Z','-1'),row('3','2026-11-27T01:00:00Z','1'),row('4','2026-11-27T01:00:00Z','1'),row('5','2026-11-27T00:46:00Z','1000')],'2026-11-27T00:00:00Z','2026-11-27T01:00:00Z',15);
 assert.deepEqual(points.map(p=>p.reason),['usable','missing','invalid','duplicate']);assert.equal(points[0].value,0);assert.equal(points[0].row?.hasQualityFlags,true);assert.equal(points[1].value,null);assert.equal(points[2].value,null);assert.equal(points[3].value,null);
});

test('daily axes follow local four-hour marks and distinguish repeated hours without routine GMT clutter',()=>{
 const normal=dailyIntervals([],'2026-11-26T23:00:00Z','2026-11-27T23:00:00Z',15),n=intervalClock(normal,'2026-11-27T23:00:00Z');
 assert.deepEqual(n.ticks.map(n.tickLabel),['00:00','04:00','08:00','12:00','16:00','20:00','24:00']);assert.equal(n.intervalLabel(normal.at(-1)!),'23:45 – 24:00');
 for(const [a,b,count] of [['2026-03-28T23:00:00Z','2026-03-29T22:00:00Z',92],['2026-10-24T22:00:00Z','2026-10-25T23:00:00Z',100]] as const){
  const points=dailyIntervals([],a,b,15),clock=intervalClock(points,b);assert.equal(points.length,count);assert.ok(clock.ticks.map(clock.tickLabel).includes('04:00'));
  if(count===100){const repeated=clock.ticks.map(clock.tickLabel).filter(s=>s.startsWith('02:00'));assert.equal(repeated.length,2);assert.notEqual(repeated[0],repeated[1]);assert.ok(repeated.every(s=>s.includes('GMT')));}
 }
});

test('unknown measurement kinds remain uninterpreted in source tables and CSV exports',()=>{
 const rows=[{id:'1',timestamp:'2026-11-27T00:15:00Z',value:'-2.125',hasQualityFlags:false,readingQualities:null}];
 assert.equal(dailyReadingStates(rows,'2026-11-27T00:00:00Z','2026-11-27T01:00:00Z',15,'unknown').get('1'),'unsupported');
 const csv=dailySourceCsv(rows,{startUtc:'2026-11-27T00:00:00Z',endUtc:'2026-11-27T01:00:00Z',intervalMinutes:15,meter:{id:1,name:'Hiša'},readingType:'new-kind',unit:null,quantity:'unknown'});
 assert.match(csv,/"-2\.125"/);assert.match(csv,/"unsupported";"false"/);assert.doesNotMatch(csv,/"invalid"/);
});

test('full measurement timestamps distinguish both occurrences of the autumn clock hour',()=>{
 const summer=localDateTime('2026-10-25T00:15:00Z'),winter=localDateTime('2026-10-25T01:15:00Z');
 assert.match(summer,/02:15.*GMT\s*\+2/);assert.match(winter,/02:15.*GMT\s*\+1/);assert.notEqual(summer,winter);
});
