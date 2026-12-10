import assert from 'node:assert/strict';
import {
 getMeters,getMeterAvailability,getDailyMeasurements,getPeriodAnalytics,getMeasurementQuality,
 getNightReport,getDurationCurve,getPatternReport,getInsights,getEnergyReport,getTypicalProfile,
 getSeasonalAnalytics,getEnergyFinance,getPeriodComparison,exportIntervalCsv,exportEnergyReport
} from '../src/lib/api/client.ts';
import type {DailyMeasurement,SeriesAnalysis} from '../src/lib/types/energy.ts';

const base=new URL(process.env.ANALYTICS_BASE_URL??'http://localhost:5180');
assert.ok(['http:','https:'].includes(base.protocol)&&!base.username&&!base.password,'Use a frontend URL without credentials.');
const fetcher:typeof fetch=(path,init)=>{
 const headers=new Headers(init?.headers);
 if(init?.method==='POST')headers.set('Origin',base.origin);
 return fetch(new URL(String(path),base),{...init,headers});
};
const scale=10n**20n;
function fixed(value:string):bigint {
 assert.match(value,/^-?\d+(?:\.\d{1,20})?$/);
 const negative=value.startsWith('-'),[whole,fraction='']=(negative?value.slice(1):value).split('.');
 return (negative?-1n:1n)*(BigInt(whole)*scale+BigInt(fraction.padEnd(20,'0')));
}
function rounded(n:bigint,d:bigint):bigint {
 assert.ok(d>0n);
 const sign=n<0n?-1n:1n,a=n*sign,q=a/d,remainder=a%d;
 return sign*(q+(2n*remainder>d||2n*remainder===d&&q%2n===1n?1n:0n));
}
const average=(sum:bigint,count:number,multiplier=4n)=>rounded(sum*multiplier*10n**12n,scale*BigInt(count))*10n**8n;
const dateShift=(date:string,n:number)=>new Date(Date.parse(date)+n*86400000).toISOString().slice(0,10);
function csv(text:string):string[][] {
 const rows:string[][]=[];let row:string[]=[],value='',quoted=false;
 for(let i=0;i<text.length;i++) {
  const c=text[i];
  if(c==='"') {if(quoted&&text[i+1]==='"'){value+='"';i++;}else quoted=!quoted;}
  else if(!quoted&&c===';'){row.push(value);value='';}
  else if(!quoted&&(c==='\n'||c==='\r')){if(c==='\r'&&text[i+1]==='\n')i++;row.push(value);rows.push(row);row=[];value='';}
  else value+=c;
 }
 assert.equal(quoted,false);
 if(value||row.length){row.push(value);rows.push(row);}
 return rows;
}
function oracle(rows:DailyMeasurement[],start:number,end:number) {
 const expected=(end-start)/900000,usable=new Map<number,DailyMeasurement>();let missing=0,duplicates=0,invalid=0;
 for(const row of rows)if((Date.parse(row.timestamp)-start)%900000!==0||fixed(row.value)<0n)invalid++;
 const grouped=new Map<number,DailyMeasurement[]>();
 for(const row of rows){const t=Date.parse(row.timestamp);const at=grouped.get(t)??[];at.push(row);grouped.set(t,at);}
 for(let t=start+900000;t<=end;t+=900000){const at=grouped.get(t)??[];if(at.length===0)missing++;else if(at.length>1)duplicates++;else if(fixed(at[0].value)>=0n)usable.set(t,at[0]);}
 const values=[...usable.values()],sum=values.reduce((n,r)=>n+fixed(r.value),0n),maximum=values.length?values.reduce((n,r)=>fixed(r.value)>n?fixed(r.value):n,0n):null;
 return {expected,missing,duplicates,invalid,usable,values,sum,maximum,complete:usable.size===expected&&invalid===0};
}
function checkAnalysis(a:SeriesAnalysis,o:ReturnType<typeof oracle>,power=false) {
 const c=a.coverage;
 assert.equal(c.expectedIntervals,o.expected);assert.equal(c.receivedIntervals,o.expected-o.missing);
 assert.equal(c.usableIntervals,o.usable.size);assert.equal(c.missingIntervals,o.missing);assert.equal(c.duplicateIntervals,o.duplicates);assert.equal(c.invalidReadings,o.invalid);
 assert.equal(c.status,o.usable.size===0?'empty':o.complete?'complete':'partial');
 assert.equal(c.annotatedIntervals,o.values.filter(r=>r.hasQualityFlags).length);
 assert.equal(a.available.energyKwh===null,true===power||o.usable.size===0);
 if(o.usable.size){if(!power)assert.equal(fixed(a.available.energyKwh!),o.sum);assert.equal(fixed(a.available.maximumPowerKw!),o.maximum!*(power?1n:4n));assert.equal(fixed(a.available.averagePowerKw!),average(o.sum,o.usable.size,power?1n:4n));}
}
let cases=0;
const meters=await getMeters(fetcher);assert.ok(meters.length>0,'Validation requires existing test measurements.');
for(const meter of meters) {
 const availability=await getMeterAvailability(meter.id,fetcher);if(!availability.firstDate||!availability.lastDate)continue;
 const first=availability.firstDate,last=availability.lastDate;
 const dates=[first,last,...['2026-03-29','2026-10-25'].filter(d=>d>=first&&d<=last)];
 const ranges=[...new Set(dates)].map(d=>[d,d]);
 ranges.push([dateShift(last,-30)<first?first:dateShift(last,-30),last]);
 ranges.push([dateShift(last,2),dateShift(last,3)]);
 for(const [from,to] of ranges) {
  const [period,quality,night,loads,patterns,insights,snapshot,profile,seasons,finance]=await Promise.all([
   getPeriodAnalytics(meter.id,from,to,'hour',fetcher),getMeasurementQuality(meter.id,from,to,fetcher),
   getNightReport(meter.id,from,to,22,6,fetcher),getDurationCurve(meter.id,from,to,'5',fetcher),
   getPatternReport(meter.id,from,to,fetcher),getInsights(meter.id,from,to,'5',22,6,fetcher),
   getEnergyReport(meter.id,from,to,'month',fetcher),getTypicalProfile(meter.id,from,to,fetcher),
   getSeasonalAnalytics(meter.id,from,to,fetcher),getEnergyFinance(meter.id,from,to,'0.15','0.05',true,fetcher)
  ]);
  const raw=csv(await(await exportIntervalCsv(meter.id,from,to,'all',fetcher)).text());
  const headers=raw.shift()!;
  const field=(row:string[],name:string)=>{const index=headers.indexOf(name);assert.ok(index>=0,name);return row[index];};
  const source=(code:string):DailyMeasurement[]=>raw.filter(row=>field(row,'vrsta_meritve')===code).map(row=>({id:field(row,'zapis_id'),timestamp:field(row,'interval_do_utc'),value:field(row,'vrednost'),hasQualityFlags:field(row,'ima_oznake_kakovosti')==='true',readingQualities:JSON.parse(field(row,'oznake_kakovosti'))}));
  const start=Date.parse(period.startUtc),end=Date.parse(period.endUtc);
  const all=period.summary.series.map(s=>oracle(source(s.readingType),start,end));
  for(const [i,s] of period.summary.series.entries())checkAnalysis(s.analysis,all[i],s.quantity==='power');
  assert.deepEqual(finance.summary,period.summary);
  for(const [i,direction] of ['import','export'].entries()) {
   const a=period.summary.series[i].analysis,o=all[i];
   assert.deepEqual(quality.series[i].analysis,a);assert.deepEqual(loads.series[i].analysis,a);assert.deepEqual(insights.series[i].analysis,a);
   assert.equal(quality.series[i].zeroIntervals,o.values.filter(r=>fixed(r.value)===0n).length);
   const s=snapshot.report.summary[direction as 'import'|'export'];assert.equal(s.energyKwh,a.available.energyKwh);assert.equal(s.averagePowerKw,a.available.averagePowerKw);assert.equal(s.maximumPowerKw,a.available.maximumPowerKw);assert.equal(s.complete,o.complete);
   const above=[...o.usable.entries()].filter(([,r])=>fixed(r.value)*4n>5n*scale);assert.equal(loads.series[i].threshold.aboveIntervals,above.length);
   const energy=above.reduce((sum,[,r])=>sum+fixed(r.value),0n);if(o.usable.size)assert.equal(fixed(loads.series[i].threshold.energyKwh!),energy);
   const profileEnergy=profile.groups.flatMap(g=>g.hours.map(h=>h[direction as 'import'|'export'].energyKwh)).filter((v):v is string=>v!==null).reduce((sum,v)=>sum+fixed(v),0n);assert.equal(profileEnergy,o.sum);
   const dailyEnergy=patterns.days.map(d=>d[direction as 'import'|'export'].energyKwh).filter((v):v is string=>v!==null).reduce((sum,v)=>sum+fixed(v),0n);assert.equal(dailyEnergy,o.sum);
   for(const n of night.nights) {
    const values=[...o.usable.entries()].filter(([t])=>t>Date.parse(n.startUtc)&&t<=Date.parse(n.endUtc));
    const v=n[direction as 'import'|'export'];assert.equal(v.usableIntervals,values.length);
    assert.equal(v.coveredSeconds,values.length*900);
    if(values.length){const sum=values.reduce((sum,[,r])=>sum+fixed(r.value),0n);assert.equal(fixed(v.energyKwh!),sum);assert.equal(fixed(v.averagePowerKw!),average(sum,values.length));}else assert.equal(v.energyKwh,null);
   }
  }
  for(const finding of insights.findings){
   const i=finding.direction==='import'?0:1, fact=(key:string)=>finding.evidence.find(e=>e.key===key)?.value;
   if(finding.kind==='thresholdDuration'){assert.equal(fact('aboveIntervals'),String(loads.series[i].threshold.aboveIntervals));assert.equal(fact('aboveEnergyKwh'),loads.series[i].threshold.energyKwh);}
   if(finding.source==='patterns'&&fact('comparableHours')!==undefined)assert.equal(fact('comparableHours'),String(patterns.summary[i===0?'import':'export'].comparableHours));
   if(finding.source==='night'){assert.equal(fact('eligibleNights'),String(night.summary.baseline.eligibleNights));if(finding.kind==='nightBaseline')assert.equal(fact('baselineKw'),night.summary.baseline.estimateKw);}
  }
  const matched=[...all[0].usable].filter(([t])=>all[1].usable.has(t));
  const complete=all[0].complete&&all[1].complete;
  assert.equal(period.summary.energyBalance.matchedIntervals,matched.length);assert.equal(period.summary.energyBalance.complete,complete);
  assert.equal(snapshot.report.summary.netImportKwh!==null,complete);
  if(complete)assert.equal(fixed(snapshot.report.summary.netImportKwh!),all[0].sum-all[1].sum);
  for(const i of [0,1]){
   const value=seasons.seasons.reduce((sum,s)=>{const v=s.summary.series[i].analysis.available.energyKwh;return sum+(v===null?0n:fixed(v));},0n);assert.equal(value,all[i].sum);
  }
  if(complete){const cost=rounded(all[0].sum*15n,scale),revenue=rounded(all[1].sum*5n,scale);assert.equal(BigInt(finance.valuation.importCostEur!.replace('.','')),cost);assert.equal(BigInt(finance.valuation.exportValueEur!.replace('.','')),revenue);assert.equal(BigInt(finance.valuation.balanceEur!.replace('.','')),revenue-cost);}else assert.equal(finance.valuation.balanceEur,null);
  const exported=csv(await(await exportEnergyReport(snapshot,'csv',fetcher)).text());const eh=exported[0],summary=exported[1];assert.equal(summary[eh.indexOf('vrsta_vrstice')],'summary');assert.equal(summary[eh.indexOf('prevzem_kwh')],snapshot.report.summary.import.energyKwh??'');
  if(from===to){const d=await getDailyMeasurements(meter.id,from,fetcher);assert.deepEqual(d.energyBalance,period.summary.energyBalance);for(const s of d.series){const expected=source(s.readingType);assert.deepEqual(s.measurements,expected);}}
  cases++;console.log(`PASS meter ${meter.id}: ${from}–${to}, A–F, raw source, exact quantities and synthetic-price valuation`);
 }
 const historyFrom=dateShift(last,-743)<first?first:dateShift(last,-743);
 const [daily,monthly,report]=await Promise.all([getPeriodAnalytics(meter.id,historyFrom,last,'day',fetcher),getPeriodAnalytics(meter.id,historyFrom,last,'month',fetcher),getEnergyReport(meter.id,historyFrom,last,'year',fetcher)]);
 assert.deepEqual(daily.summary,monthly.summary);
 for(const i of [0,1]){const sum=daily.buckets.reduce((sum,b)=>sum+(b.series[i].analysis.available.energyKwh===null?0n:fixed(b.series[i].analysis.available.energyKwh)),0n);const total=monthly.summary.series[i].analysis.available.energyKwh;if(total!==null)assert.equal(sum,fixed(total));assert.equal(report.report.summary[i===0?'import':'export'].energyKwh,total);}
 const comparison=await getPeriodComparison(meter.id,last,last,first,first,fetcher);
 const [a,b]=await Promise.all([getPeriodAnalytics(meter.id,last,last,'day',fetcher),getPeriodAnalytics(meter.id,first,first,'day',fetcher)]);
 assert.equal(comparison.sameDuration,Date.parse(a.endUtc)-Date.parse(a.startUtc)===Date.parse(b.endUtc)-Date.parse(b.startUtc));
 for (const m of comparison.metrics) {
  if (m.current === null || m.previous === null) continue;
  const change = m.change!;
  if (m.key === 'averagePower') {
   const current = a.summary.series[0].analysis!;
   const previous = b.summary.series[0].analysis!;
   const currentSeconds = BigInt(current.coverage.coveredSeconds);
   const previousSeconds = BigInt(previous.coverage.coveredSeconds);
   const baseline = fixed(previous.available.energyKwh!) * currentSeconds;
   const delta = fixed(current.available.energyKwh!) * previousSeconds - baseline;
   const difference = rounded(delta * 3600n, currentSeconds * previousSeconds * 10n**8n) * 10n**8n;
   assert.equal(fixed(change.difference), difference);
   if (baseline > 0) {
    assert.equal(fixed(change.percentChange!), rounded(delta * 100n * 10n**12n, baseline) * 10n**8n);
   } else {
    assert.equal(change.percentChange, null);
   }
  } else {
   assert.equal(fixed(change.difference), fixed(m.current) - fixed(m.previous));
  }
 }
 console.log(`PASS meter ${meter.id}: historical day/month/year totals and comparison`);
}
assert.ok(cases>0,'No meter contains test measurements.');
console.log(`PASS ${cases} live ranges. Read-only validation completed; prices 0.15/0.05 EUR are explicit control inputs.`);
