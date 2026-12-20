import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import type {Game} from "./GameSettings";
import {catalog,evaluate,type Hardware,type Spec} from "./fit";

type Page={description?:string;image?:string;minimum?:string;matched?:boolean};
const offline:Record<string,string>={
  "2651280":"Peter Parker and Miles Morales share the spotlight in a single-player adventure across Marvel’s New York. Switch between the two Spider-Men as Kraven’s hunt and the symbiote put their city and friendships under pressure.",
  "2358720":"Play as the Destined One in an action RPG inspired by Journey to the West. Explore mythical landscapes and combine staff techniques, spells and transformations in boss battles."
};
function catalogId(game:Game){
  if(game.source==="Steam")return game.id.match(/^Steam\/(\d+)$/)?.[1];
  if(!["GOG","Epic","Rockstar","Ubisoft"].includes(game.source))return undefined;
  const title=game.name.toLowerCase().replace(/[^a-z0-9]/g,"");
  return Object.keys(catalog).find(id=>catalog[id].name.toLowerCase().replace(/[^a-z0-9]/g,"")===title);
}
function safeImage(value?:string){
  try {const url=new URL(value||"");return url.protocol==="https:" && /\.(steamstatic\.com|gog-statics\.com)$/.test(url.hostname)?url.href:""} catch{return ""}
}
function minimum(html?:string):Spec|undefined{
  if(!html)return;
  const box=document.createElement("template");box.innerHTML=html;
  const keys:Record<string,keyof Spec>={processor:"cpu",memory:"ram",graphics:"gpu",os:"os",storage:"storage","additional notes":"notes"};
  const spec:Spec={};
  for(const item of Array.from(box.content.querySelectorAll("li"))){
    const label=item.querySelector("strong")?.textContent?.trim()??"";
    const value=item.textContent?.trim()??"";
    const key=keys[label.replace(/:$/,"").toLowerCase()];
    if(key)spec[key]=value.slice(label.length).trim();
    else if(value)spec.other=[spec.other,value].filter(Boolean).join(" · ");
  }
  return Object.keys(spec).length?spec:undefined;
}
export function GamePage({game,revision,actions}:{game:Game;revision:number;actions:React.ReactNode}){
  const [local,setLocal]=useState("");
  const [page,setPage]=useState<Page|null>(null);
  const [loading,setLoading]=useState(true);
  const [pc,setPc]=useState<Hardware|null>(null);
  const [reading,setReading]=useState(true);
  const [badImages,setBadImages]=useState<string[]>([]);
  const official=game.source!=="Manual";
  const id=catalogId(game);
  useEffect(()=>{let alive=true;
    invoke<string|null>("artwork",{id:game.id,wide:true}).then(v=>{if(alive)setLocal(v||"")}).catch(()=>{});
    return()=>{alive=false};
  },[game.id,revision]);
  useEffect(()=>{
    let alive=true;
    if(official){
      invoke<Page|null>("store_page",{id:game.id}).then(v=>{if(alive)setPage(v)}).catch(()=>{}).finally(()=>{if(alive)setLoading(false)});
      invoke<Hardware>("hardware",{id:game.id}).then(v=>{if(alive)setPc(v)}).catch(()=>{}).finally(()=>{if(alive)setReading(false)});
    }else{setLoading(false);setReading(false)}
    return()=>{alive=false};
  },[game.id,official]);
  const remote=safeImage(page?.image);
  const art=[local,remote].find(v=>v && !badImages.includes(v));
  const curated=id?catalog[id]?.minimum:undefined;
  const spec=curated??minimum(page?.minimum);
  const rows=spec && pc?evaluate(pc,spec,true,!!curated):[];
  const verdict=!official?"Data unavailable":!spec?(loading?"Checking publisher requirements…":"Data unavailable"):
    !pc?(reading?"Checking your PC…":"Hardware data unavailable"):
    rows.some(r=>r.status==="Below")?"Below minimum requirements":rows.some(r=>r.status==="Review")?"Some components need review":"Core hardware likely meets minimum";
  const custom=localStorage.getItem("game.description."+game.id);
  return <><div className="game-hero">{art && <img src={art} alt="" onError={()=>setBadImages(failed=>[...failed,art])}/>}<div className="hero-caption"><span>{game.source}</span><h1>{game.name}</h1></div></div>
    {actions}
    <section className="fit about-game"><h2>About the game</h2><p>{custom || page?.description || (id && offline[id]) || (loading?"Loading game description…":"Description unavailable. Add one in Settings.")}</p></section>
    <section className="fit"><h2>Will it run on my PC?</h2><p className="verdict">{verdict}</p>
    {spec && <details><summary>Minimum requirements</summary><div className="fit-scroll"><table><thead><tr><th>Component</th><th>Minimum</th><th>Your PC</th><th>Result</th></tr></thead><tbody>{rows.length?rows.map(r=><tr key={r.label}><th>{r.label}</th><td>{r.required}</td><td>{r.actual}</td><td data-status={r.status}>{r.status}</td></tr>):Object.entries(spec).filter(([k])=>!["other","notes"].includes(k)).map(([k,v])=><tr key={k}><th>{k.toUpperCase()}</th><td>{v}</td><td>Unavailable</td><td>Review</td></tr>)}</tbody></table></div></details>}
    {spec && (spec.notes||spec.other) && <p><b>Also check</b> · {[spec.other,spec.notes].filter(Boolean).join(" · ")}</p>}
    {page?.matched && spec && <small>Windows requirements from the matching Steam store title.</small>}
    </section></>
}

