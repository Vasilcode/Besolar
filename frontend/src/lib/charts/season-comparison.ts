export type CalendarSeason='spring'|'summer'|'autumn'|'winter';
export function seasonRange(year:number,kind:CalendarSeason):{from:string;to:string}{
 if(!Number.isInteger(year)||year<1001||year>9999||!['spring','summer','autumn','winter'].includes(kind))throw new Error('Izberite veljavno leto od 1001 do 9999 in letni čas.');
 const months={spring:[3,5],summer:[6,8],autumn:[9,11],winter:[12,2]};const [first,last]=months[kind];
 const end=new Date(Date.UTC(year,last,0)).toISOString().slice(0,10);
 return {from:`${kind==='winter'?year-1:year}-${String(first).padStart(2,'0')}-01`,to:end};
}
