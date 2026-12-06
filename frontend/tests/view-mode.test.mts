import assert from 'node:assert/strict';
import test from 'node:test';
import {readViewMode,submittedViewMode} from '../src/lib/preferences/view-mode.ts';

test('new or malformed preferences always use the basic view',()=>{
 for(const value of [undefined,null,'','admin','PRO','basic','pro;admin','%70ro',{},1])assert.equal(readViewMode(value),'basic');
 assert.equal(readViewMode('pro'),'pro');
});
test('a submitted view accepts only one explicit known choice',()=>{
 for(const value of ['basic','pro'])assert.equal(submittedViewMode(new URLSearchParams({viewMode:value})),value);
 for(const body of ['', 'viewMode=admin','viewMode=','viewMode=pro&viewMode=basic','viewMode=pro&viewMode=pro','viewMode=pro&role=admin','mode=pro','viewMode=PRO'])assert.equal(submittedViewMode(new URLSearchParams(body)),null);
});
