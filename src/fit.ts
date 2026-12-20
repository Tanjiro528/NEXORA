export type Hardware = {cpu:string|null;gpu:string|null;ram:number|null;vram:number|null;build:number|null;x64:boolean;drive:string|null;free:number|null};
export type Spec = {cpu?:string;gpu?:string;ram?:string;os?:string;storage?:string;notes?:string;other?:string};
export type Listing = {name:string;minimum:Spec;recommended:Spec|null};
const spider = {os:"64-bit Windows 10 (1909) or 11",ram:"16 GB",storage:"140 GB",notes:"SSD required."};
const wukong = {os:"Windows 10 64-bit",ram:"16 GB",storage:"130 GB"};
export const catalog:Record<string,Listing>={
  "2651280":{name:"Marvel’s Spider-Man 2",minimum:{...spider,cpu:"Intel Core i3-8100 or AMD Ryzen 3 3100",gpu:"GTX 1650 or RX 5500 XT"},recommended:{...spider,cpu:"Intel Core i5-8400 or AMD Ryzen 5 3600",gpu:"RTX 3060 or RX 5700"}},
  "2358720":{name:"Black Myth: Wukong",minimum:{...wukong,cpu:"Intel Core i5-8400 or AMD Ryzen 5 1600",gpu:"GTX 1060 6 GB or RX 580 8 GB",other:"DirectX 11 and Windows-compatible audio",notes:"HDD supported. SSD recommended. Publisher testing used upscaling."},recommended:{...wukong,cpu:"Intel Core i7-9700 or AMD Ryzen 5 5500",gpu:"RTX 2060 or RX 5700 XT or Arc A750",other:"DirectX 12 and Windows-compatible audio",notes:"SSD required. Publisher testing used upscaling."}}
};
export type Verdict = "Meets"|"Likely meets"|"Below"|"Review"|"Installed";
export type Row={label:string;required:string;actual:string;status:Verdict};
const cpuScores:Record<string,number>={"ryzen 7 7445hs":18408,"ryzen 3 3100":11505,"ryzen 5 3600":17647,"i5-8400":9236,"ryzen 5 1600":12239};
const gpuScores:Record<string,number>={"rtx 4050 laptop gpu":14191,"gtx 1650":7860,"gtx 1060":10009,"rtx 2060":14067,"rx 580":8781,"rx 5700 xt":16014,"rtx 3060":16693};
function normalize(text:string){
  return text.toLowerCase().replace(/\(r\)|\(tm\)/g,"").replace(/\b(?:amd|intel|core|nvidia|geforce|radeon)\b/g," ").replace(/\s+/g," ").trim();
}
function score(model:string, scores:Record<string,number>){
  const key=normalize(model).replace(/\s+(?:w\/|with |@|\d+-core processor).*$/,"").trim();
  return scores[key];
}
function modelEstimate(actual:string|null,required:string,kind:"gpu"|"cpu",vram:number|null,curated:boolean):Verdict{
  if(!actual)return "Review";
  const scores=kind==="gpu"?gpuScores:cpuScores;
  const current=score(actual,scores);
  for(const option of required.split(/\s+(?:or|\/)\s+/i)){
    const mem=option.match(/ (\d+)\s*GB$/i);
    const name=option.replace(/ \d+\s*GB$/i,"");
    if(mem && (vram==null || vram<Number(mem[1])))continue;
    if(normalize(actual)===normalize(name))return "Meets";
    const baseline=score(name,scores);
    if(current && baseline && current>=baseline && (curated || !/[,;()]/.test(option)))return "Likely meets";
  }
  return "Review";
}
function amount(text:string,ram:boolean):number|null{
  const m=text.trim().match(ram?/^(\d+(?:\.\d+)?)\s*GB(?: RAM)?$/i:/^(\d+(?:\.\d+)?)\s*GB(?: available space)?$/i);
  return m?Number(m[1]):null;
}
export function evaluate(pc:Hardware,spec:Spec,installed:boolean,curated:boolean){
  const rows:Row[]=[];
  const add=(label:string,required:string|undefined,actual:string,status:Verdict)=>rows.push({label,required:required||"Unlisted",actual,status:required?status:"Review"});
  add("Processor",spec.cpu,pc.cpu||"Unavailable",modelEstimate(pc.cpu,spec.cpu||"","cpu",null,curated));
  add("Graphics",spec.gpu,[pc.gpu,pc.vram!=null?pc.vram.toFixed(1)+" GB VRAM":""].filter(Boolean).join(" · ")||"Unavailable",modelEstimate(pc.gpu,spec.gpu||"","gpu",pc.vram,curated));
  const ram=amount(spec.ram||"",true);
  add("Memory",spec.ram,pc.ram!=null?pc.ram.toFixed(1)+" GB":"Unavailable",pc.ram==null||ram==null?"Review":pc.ram>=ram?"Meets":"Below");
  const build=spec.os===spider.os?18363:spec.os===wukong.os?10240:null;
  add("Windows",spec.os,pc.build?("Build "+pc.build+(pc.x64?" · 64-bit":" · 32-bit")):"Unavailable",build==null||!pc.build?"Review":pc.build>=build&&pc.x64?"Meets":"Below");
  const disk=amount(spec.storage||"",false);
  add("Storage",spec.storage,pc.free!=null?pc.free+" GiB free on "+pc.drive:"Unavailable",installed?"Installed":pc.free==null||disk==null?"Review":pc.free>=disk?"Meets":"Below");
  return rows;
}

