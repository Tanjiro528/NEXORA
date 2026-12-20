import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import ts from "typescript";

const source = readFileSync(new URL("../src/fit.ts", import.meta.url), "utf8");
const js = ts.transpileModule(source, {compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext}}).outputText;
const {catalog,evaluate} = await import("data:text/javascript;base64,"+Buffer.from(js).toString("base64"));
const pc={cpu:"AMD Ryzen 7 7445HS w/ Radeon 740M Graphics",gpu:"NVIDIA GeForce RTX 4050 Laptop GPU",ram:16,vram:6,build:22631,x64:true,drive:"C:",free:90};
const min=catalog["2651280"].minimum;
const results=(machine,spec,installed=true)=>Object.fromEntries(evaluate(machine,spec,installed,true).map(r=>[r.label,r.status]));
assert.deepEqual(results(pc,min),{Processor:"Likely meets",Graphics:"Likely meets",Memory:"Meets",Windows:"Meets",Storage:"Installed"});
assert.equal(results(pc,min,false).Storage,"Below");
assert.equal(results({...pc,ram:8},min).Memory,"Below");
assert.equal(results({...pc,ram:null},min).Memory,"Review");
assert.equal(results({...pc,gpu:"GTX 1060 3GB"},catalog["2358720"].minimum).Graphics,"Review");
assert.equal(results({...pc,gpu:"GTX 1650 SUPER"},min).Graphics,"Review");
assert.equal(results({...pc,build:17763},min).Windows,"Below");
console.log("Compatibility checks passed.");

