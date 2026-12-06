import assert from 'node:assert/strict';
import test from 'node:test';
import {heatmapRows,heatmapWindow,heatLevel,shiftDate} from '../src/lib/charts/heatmap.ts';
import type {PeriodAnalytics,Coverage} from '../src/lib/types/energy.ts';
function fixture(from:string,to:string,start:string,end:string):PeriodAnalytics{
 const coverage={expectedIntervals:4,receivedIntervals:4,usableIntervals:4,missingIntervals:0,duplicateIntervals:0,invalidReadings:0,annotatedIntervals:0,unannotatedIntervals:4,coveredSeconds:3600,receivedPercent:'100',usablePercent:'100',status:'complete'} as Coverage;
 const buckets=[];
 for(let t=Date.parse(start);t<Date.parse(end);t+=3600000)buckets.push({startUtc:new Date(t).toISOString(),endUtc:new Date(t+3600000).toISOString(),series:[{quantity:'energy',direction:'import',analysis:{available:{energyKwh:'9007199254740993.00000000000000000001'},coverage}},{quantity:'energy',direction:'export',analysis:{available:{energyKwh:'0'},coverage}}]});
 return {from,to,resolution:'hour',buckets} as unknown as PeriodAnalytics;
}
test('heatmap assigns interval-start UTC buckets to local days and preserves exact server values',()=>{
 const result=fixture('2026-11-27','2026-11-27','2026-11-26T23:00:00Z','2026-11-27T23:00:00Z');
 const imported=heatmapRows(result,'import');assert.equal(imported.length,1);assert.equal(imported[0].hours[0][0].startUtc,'2026-11-26T23:00:00.000Z');assert.equal(imported[0].hours[23].length,1);assert.equal(imported[0].hours[0][0].value,'9007199254740993.00000000000000000001');
 assert.ok(heatmapRows(result,'export')[0].hours.every(h=>h[0].value==='0'));
});
test('heatmap keeps both repeated autumn hours and leaves spring nonexistent hour separate from missing readings',()=>{
 const autumn=heatmapRows(fixture('2026-10-25','2026-10-25','2026-10-24T22:00:00Z','2026-10-25T23:00:00Z'),'import')[0];
 assert.equal(autumn.hours.flat().length,25);assert.equal(autumn.hours[2].length,2);assert.notEqual(autumn.hours[2][0].key,autumn.hours[2][1].key);
 const spring=heatmapRows(fixture('2026-03-29','2026-03-29','2026-03-28T23:00:00Z','2026-03-29T22:00:00Z'),'import')[0];assert.equal(spring.hours.flat().length,23);assert.equal(spring.hours[2].length,0);
 const empty=fixture('2026-11-27','2026-11-27','2026-11-26T23:00:00Z','2026-11-27T23:00:00Z');empty.buckets[0].series[0].analysis.available.energyKwh=null;
 assert.equal(heatmapRows(empty,'import')[0].hours[0][0].value,null);
});
test('heatmap pages inclusive local dates without overlapping or skipping days and stays within the 800-hour limit',()=>{
 let end='2026-12-31';const windows=[];
 while(true){const w=heatmapWindow('2026-01-01','2026-12-31',end);windows.push(w);assert.ok((Date.parse(w.to)-Date.parse(w.from))/86400000+1<=31);if(w.from==='2026-01-01')break;end=shiftDate(w.from,-1);}
 assert.equal(windows[0].to,'2026-12-31');assert.equal(windows.at(-1)?.from,'2026-01-01');
 for(let i=1;i<windows.length;i++)assert.equal(shiftDate(windows[i].to,1),windows[i-1].from);
 assert.deepEqual(heatmapWindow('2026-11-21','2026-11-27'),{from:'2026-11-21',to:'2026-11-27'});
 assert.equal(heatmapWindow('2026-01-01','2026-12-31','2027-01-01').to,'2026-12-31');
 const autumn=fixture('2026-10-01','2026-10-31','2026-09-30T22:00:00Z','2026-10-31T23:00:00Z');assert.equal(autumn.buckets.length,745);assert.equal(heatmapRows(autumn,'import').length,31);
});
test('heatmap color levels keep zero distinct from missing and are only a visual scale',()=>{
 assert.equal(heatLevel(null,10),null);assert.equal(heatLevel('0',10),0);assert.equal(heatLevel('0.00000000000000000001',10),1);assert.equal(heatLevel('10',10),5);assert.equal(heatLevel('0',0),0);
 const invalid=fixture('2026-11-27','2026-11-27','2026-11-26T23:00:00Z','2026-11-27T23:00:00Z');invalid.resolution='day';assert.throws(()=>heatmapRows(invalid,'import'),/urne/);
});
