import type {Coverage,EnergyBalance,SeriesAnalysis} from '../types/energy.js';
import {metricLabel} from './daily.ts';

const calendar = new Intl.DateTimeFormat('sl-SI',{timeZone:'UTC',dateStyle:'long'});
const shortCalendar = new Intl.DateTimeFormat('sl-SI',{timeZone:'UTC',day:'numeric',month:'numeric',year:'numeric'});

export function calendarLabel(date:string):string {
 return /^\d{4}-\d{2}-\d{2}$/.test(date)&&Number.isFinite(Date.parse(date))?calendar.format(new Date(`${date}T12:00:00Z`)):'Izberite dan';
}

export function shiftCalendarDay(date:string,days:number):string {
 const next=new Date(`${date}T12:00:00Z`);next.setUTCDate(next.getUTCDate()+days);
 return next.toISOString().slice(0,10);
}

export function shortCalendarLabel(date:string):string {
 return shortCalendar.format(new Date(`${date}T12:00:00Z`));
}

export function balanceExplanation(balance:EnergyBalance|null|undefined,scope:'day'|'period'='day'):string {
 if(!balance?.complete||balance.available.netImportKwh===null)return scope==='day'?'Za razliko celotnega dne potrebujemo vse meritve prevzema in oddaje.':'Za razliko celotnega obdobja potrebujemo vse meritve prevzema in oddaje.';
 return netDifferenceExplanation(balance.available.netImportKwh);
}

export function netDifferenceExplanation(netImportKwh:string):string {
 const direction=/^-?0+(?:\.0+)?$/.test(netImportKwh)?'balanced':netImportKwh.startsWith('-')?'netExport':'netImport';
 if(direction==='balanced')return 'Prevzeli in oddali ste enako količino energije.';
 const amount=metricLabel(netImportKwh.replace(/^-/,''));
 if(amount==='0')return direction==='netExport'?'Oddaja je za manj kot 0,001 kWh večja od prevzema.':'Prevzem je za manj kot 0,001 kWh večji od oddaje.';
 return direction==='netExport'?`Oddali ste ${amount} kWh več, kot ste prevzeli.`:`Prevzeli ste ${amount} kWh več, kot ste oddali.`;
}

function missingLabel(n:number):string {
 const last=n%100;
 return last===1?`Manjka ${n} meritev.`:last===2?`Manjkata ${n} meritvi.`:last===3||last===4?`Manjkajo ${n} meritve.`:`Manjka ${n} meritev.`;
}

function coverageExplanation(c:Coverage|undefined):string {
 if(!c)return 'Meritve še niso na voljo.';
 const parts:string[]=[];
 if(c.missingIntervals)parts.push(missingLabel(c.missingIntervals));
 if(c.duplicateIntervals)parts.push(`Podvojeni intervali: ${c.duplicateIntervals}; izločeni iz seštevka.`);
 if(c.invalidReadings)parts.push(`Neveljavni zapisi: ${c.invalidReadings}; izločeni iz seštevka.`);
 if(!parts.length&&c.usableIntervals<c.expectedIntervals)parts.push('Del meritev ni uporaben za seštevek.');
 return parts.join(' ');
}

export function energyStatus(imported:SeriesAnalysis|null|undefined,exported:SeriesAnalysis|null|undefined,scope:'day'|'period'='day') {
 const flows=[{label:'Iz omrežja',value:imported},{label:'V omrežje',value:exported}];
 const complete=flows.every(s=>s.value?.coverage.status==='complete');
 const empty=flows.every(s=>!s.value?.coverage.usableIntervals);
 const noun=scope==='day'?'ta dan':'izbrano obdobje';
 const known=flows.every(s=>s.value);
 return {
  complete,empty,
  headline:!known?'Stanja meritev trenutno ni mogoče potrditi.':complete?`Za ${noun} so na voljo vse pričakovane meritve prevzema in oddaje.`:empty?`Za ${noun} ni uporabnih meritev prevzema ali oddaje.`:scope==='day'?'Dnevni seštevek je nepopoln.':'Seštevek izbranega obdobja je nepopoln.',
  details:complete?[]:flows.filter(s=>s.value?.coverage.status!=='complete').map(s=>`${s.label}: ${coverageExplanation(s.value?.coverage)}`),
  annotated:flows.some(s=>(s.value?.coverage.annotatedIntervals??0)>0)
 };
}
