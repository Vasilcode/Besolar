import assert from 'node:assert/strict';import test from 'node:test';import {createHmac} from 'node:crypto';
import {proxyApi} from '../src/lib/server/api-proxy.ts';import {requestDigest,framedDigest} from '../src/lib/server/integrity.ts';
const key='0b'.repeat(32);
function fetcher(body:string,type:string,tamper=false):typeof fetch{return async(target,init)=>{const u=new URL(String(target)),h=new Headers(init?.headers),input=init?.body?Buffer.from(init.body as Uint8Array):Buffer.alloc(0),nonce=h.get('x-besolar-nonce'),time=String(Math.floor(Date.now()/1000));const prefix=`besolar-response-v2\n${init?.method}\n${u.pathname+u.search}\n200\n${nonce}\n${time}\n${requestDigest(input,h)}\n${framedDigest([])}\n`;const signature=createHmac('sha256',Buffer.from(key,'hex')).update(prefix).update(body).digest('hex');return new Response(tamper?body+'changed':body,{headers:{'Content-Type':type,'x-besolar-timestamp':time,'x-besolar-signature':signature}});};}
const req=()=>new Request('http://app.test/api/meters/1/report-export',{method:'POST',headers:{origin:'http://app.test','content-type':'application/json'},body:JSON.stringify({format:'pdf'})});
test('report proxy verifies binary bytes and derives safe download metadata',async()=>{
 const r=await proxyApi(req(),'meters/1/report-export',{key,backendUrl:'http://rust.test',clientIp:'127.0.0.1',fetcher:fetcher('%PDF-example','text/html')});assert.equal(r.status,200);assert.equal(r.headers.get('content-type'),'application/pdf');assert.equal(r.headers.get('x-content-type-options'),'nosniff');assert.match(r.headers.get('content-disposition')??'',/attachment/);assert.equal(await r.text(),'%PDF-example');
 for(const f of [fetcher('not a pdf','application/pdf'),fetcher('%PDF-example','application/pdf',true)]){const r=await proxyApi(req(),'meters/1/report-export',{key,backendUrl:'http://rust.test',clientIp:'127.0.0.1',fetcher:f});assert.equal(r.status,502);}
});
test('interval CSV remains signed and foreign-origin report export is rejected',async()=>{
 const r=await proxyApi(new Request('http://app.test/api/meters/1/interval-export?from=2026-11-27&to=2026-11-27&series=energy'),'meters/1/interval-export',{key,backendUrl:'http://rust.test',clientIp:'127.0.0.1',fetcher:fetcher('\uFEFF"id"\r\n"1"','text/csv')});assert.equal(r.status,200);assert.match(r.headers.get('content-type')??'',/text\/csv/);
 const request=req();request.headers.set('origin','http://other.test');assert.equal((await proxyApi(request,'meters/1/report-export',{key,backendUrl:'http://rust.test',clientIp:'127.0.0.1'})).status,403);
});

test('CSV import forwards the exact file and confirmation without relaxing JSON route limits', async () => {
 const origin = 'http://app.test';
 const path = 'moj-elektro/file-import';
 const body = '\uFEFFMerilno mesto,GSRN MM,Časovna značka,Energija A+\r\n' + 'x'.repeat(65_536);
 const confirmation = `1790000000.${'2a'.repeat(32)}`;
 const fixture = fetcher('{"meterId":1,"readings":1}', 'application/json');
 const backend: typeof fetch = async (target, init) => {
  const headers = new Headers(init?.headers);
  assert.equal(headers.get('content-type'), 'text/csv');
  assert.equal(headers.get('x-elektrarna-file-preview'), confirmation);
  assert.equal(headers.get('cookie'), 'better-auth.session_token=fixture');
  assert.match(headers.get('x-besolar-request-signature') ?? '', /^[a-f0-9]{64}$/);
  assert.deepEqual(Buffer.from(init?.body as Uint8Array), Buffer.from(body));
  return fixture(target, init);
 };
 const options = { key, backendUrl: 'http://rust.test', clientIp: '127.0.0.1', fetcher: backend };
 const upload = (originHeader: string) => new Request(`${origin}/api/${path}`, { method: 'POST', body, headers: {
  origin: originHeader, 'content-type': 'text/csv', cookie: 'better-auth.session_token=fixture',
  'x-elektrarna-file-preview': confirmation
 } });
 assert.equal((await proxyApi(upload(origin), path, options)).status, 200);
 assert.equal((await proxyApi(upload('http://other.test'), path, options)).status, 403);
 const json = new Request(`${origin}/api/moj-elektro/import`, { method: 'POST', body: JSON.stringify({ body }),
  headers: { origin, 'content-type': 'application/json' } });
 assert.equal((await proxyApi(json, 'moj-elektro/import', options)).status, 413);
});
