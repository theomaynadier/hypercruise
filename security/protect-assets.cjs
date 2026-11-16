'use strict';
const fs=require('fs'),path=require('path'),vm=require('vm'),crypto=require('crypto'),terser=require('./node_modules/terser');
const root=path.resolve(__dirname,'..'),src=path.join(root,'app/assets'),variant=process.env.HYPER_JS_VARIANT||'identifiers',out=process.env.HYPER_ASSET_OUTPUT||path.join(root,'evidence/js',variant);
const sensitive=new Set(['core.js','toll-cost.js','toll-rules.js','route-selector.js','local-planner.js']);
const variants=['terser','identifiers','compact','conservative','selective','strings','flattening','dead'];
if(!variants.includes(variant))throw Error('Unknown variant '+variant);
const obfuscator=variant==='terser'?null:require('./node_modules/javascript-obfuscator');
(async()=>{
fs.rmSync(out,{recursive:true,force:true});fs.cpSync(src,out,{recursive:true});const report=[];
for(const file of fs.readdirSync(src).filter(n=>n.endsWith('.js')).sort()){
 const input=fs.readFileSync(path.join(src,file),'utf8'),strong=sensitive.has(file);
 let code=(await terser.minify(input,{compress:strong?(['conservative','selective'].includes(variant)?{defaults:false,dead_code:true,drop_debugger:true,booleans:true,conditionals:true,comparisons:true,evaluate:true,unused:true,passes:1}:{defaults:true,passes:2,unsafe:false,keep_fargs:true}):{defaults:false,dead_code:true,drop_debugger:true},mangle:{toplevel:false},format:{comments:false,beautify:false},ecma:2020})).code;
 if(strong&&obfuscator&&(variant!=='selective'||['toll-cost.js','toll-rules.js','route-selector.js'].includes(file))){code=obfuscator.obfuscate(code,{target:'browser-no-eval',seed:826,compact:true,identifierNamesGenerator:['compact','conservative','selective'].includes(variant)?'mangled-shuffled':'hexadecimal',identifiersPrefix:['compact','conservative','selective'].includes(variant)?'':'hc'+file.split('.')[0].replaceAll('-','')+'_',renameGlobals:false,renameProperties:false,transformObjectKeys:false,simplify:false,unicodeEscapeSequence:true,stringArray:variant==='strings',stringArrayThreshold:.35,stringArrayEncoding:[],stringArrayRotate:false,stringArrayShuffle:true,stringArrayCallsTransform:false,stringArrayIndexShift:false,stringArrayWrappersCount:1,controlFlowFlattening:variant==='flattening',controlFlowFlatteningThreshold:.25,deadCodeInjection:variant==='dead',deadCodeInjectionThreshold:.15,debugProtection:false,selfDefending:false,disableConsoleOutput:false,numbersToExpressions:false,splitStrings:false,sourceMap:false}).getObfuscatedCode();}
 new vm.Script(code,{filename:file});fs.writeFileSync(path.join(out,file+'.protected-tmp'),code+'\n');fs.renameSync(path.join(out,file+'.protected-tmp'),path.join(out,file));report.push({file,sensitive:strong,obfuscatorApplied:!!(strong&&obfuscator&&(variant!=='selective'||['toll-cost.js','toll-rules.js','route-selector.js'].includes(file))),originalBytes:Buffer.byteLength(input),protectedBytes:Buffer.byteLength(code+'\n'),sha256:crypto.createHash('sha256').update(code+'\n').digest('hex')});
}
fs.mkdirSync(path.join(root,'evidence/js'),{recursive:true});fs.writeFileSync(path.join(root,'evidence/js',variant+'-assets.json'),JSON.stringify({variant,report},null,2));console.log('Protected variant '+variant+': '+report.length+' JS files');
})().catch(e=>{console.error(e);process.exit(1)});
