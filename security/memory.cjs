'use strict';
const fs=require('fs'),vm=require('vm'),path=require('path');
const dir=process.argv[2],files=['core.js','toll-data.js','toll-cost.js','route-selector.js','speed-limit.js','mix-seeds.js','local-planner.js'],sources=files.map(f=>[f,fs.readFileSync(path.join(dir,f),'utf8')]);
if(!global.gc)throw Error('Run with --expose-gc');global.gc();const start=process.memoryUsage(),contexts=[];
for(let i=0;i<16;i++){const c={console,Math,JSON,Date,Number,Array,Map,Set};c.window=c;c.globalThis=c;vm.createContext(c);for(const [f,s] of sources)new vm.Script(s,{filename:f}).runInContext(c);contexts.push(c);}
global.gc();const end=process.memoryUsage();console.log(JSON.stringify({contexts:contexts.length,heapBytesPerContext:(end.heapUsed-start.heapUsed)/16,rssDeltaBytes:end.rss-start.rss,environment:'Node V8 contexts; not Android heap'}));
