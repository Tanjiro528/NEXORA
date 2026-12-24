import {invoke} from "@tauri-apps/api/core";
import {useEffect,useRef,useState} from "react";
import type {Game} from "./GameSettings";
import "./cleanup.css";

type Mode="off"|"review"|"auto"|"all";
type Rules={mode:Mode;close:string[];keep:string[]};
type Item={key:string;token:string;bytes:number};
export type Plan={unavailable?:boolean;rules:Rules;labels:Record<string,string>;apps:Item[];available:number|null};
export type Review={plan:Plan;game:Game};
export type Selection={mode:Mode;items:Item[]};
const ram=(bytes:number)=>bytes>=1073741824?(bytes/1073741824).toFixed(1)+" GiB":Math.ceil(bytes/1048576)+" MiB";
function usage(plan:Plan,key:string){
  return plan.apps.filter(a=>a.key===key).reduce((sum,a)=>sum+a.bytes,0);
}
export function eligible(plan:Plan){
  return plan.apps.filter(a=>(plan.rules.mode==="all"||plan.rules.close.includes(a.key))&&!plan.rules.keep.includes(a.key));
}
export function CleanupSettings(){
  const [plan,setPlan]=useState<Plan>();
  const [query,setQuery]=useState("");
  const [locked,setLocked]=useState(false);
  const [error,setError]=useState("");
  async function load(){
    setLocked(true);setError("");
    try{setPlan(await invoke<Plan>("cleanup_plan",{settings:true}))}
    catch{setError("Could not load background apps. Try Refresh.")}
    finally{setLocked(false)}
  }
  useEffect(()=>{void load()},[]);
  async function save(rules:Rules){
    if(!plan||locked)return;
    setLocked(true);setError("");
    try{const updated=await invoke<Rules>("cleanup_save",{rules});setPlan({...plan,rules:updated})}
    catch{setError("Unable to save changes. Your previous choices still apply.")}
    finally{setLocked(false)}
  }
  function change(key:string,value:string){
    if(!plan)return;
    const close=plan.rules.close.filter(k=>k!==key);
    const keep=plan.rules.keep.filter(k=>k!==key);
    if(value==="close")close.push(key);
    if(value==="keep")keep.push(key);
    void save({...plan.rules,close,keep});
  }
  const all=plan?.rules.mode==="all";
  const names=plan?Object.keys(plan.labels).filter(key=>plan.labels[key].toLowerCase().includes(query.trim().toLowerCase()))
    .sort((a,b)=>usage(plan,b)-usage(plan,a)||plan.labels[a].localeCompare(plan.labels[b])):[];
  return <section className="power cleanup" aria-label="Background apps">
    <div className="toolbar"><h2>Background apps</h2><button disabled={locked} onClick={()=>void load()}>Refresh apps</button></div>
    <p>Free up RAM before playing by closing selected apps. Save your work first. Apps may interrupt calls or downloads, ask you to save, or stay in the tray.</p>
    {error&&<p role="alert">{error}</p>}
    {plan&&<>
      {plan.unavailable&&<p role="alert">Live usage unavailable. You can still edit your rules.</p>}
      <label>Before launching a game
        <select value={plan.rules.mode} disabled={locked} onChange={e=>void save({...plan.rules,mode:e.target.value as Mode})}>
          <option value="off">Off</option><option value="review">Review before launch</option><option value="auto">Automatically close selected apps</option>
          <option value="all">Automatically close all except whitelist</option>
        </select>
      </label>
      {all&&<p className="auto-note">Every launch checks again and asks all eligible apps to close, including newly opened apps. Choose Always keep open for exceptions. Save your work before playing.</p>}
      {plan.rules.mode==="auto"&&<p className="auto-note">Every Play button will request closure of selected apps without another prompt.</p>}
      <div className="clean-summary"><span>{plan.available===null?"RAM unavailable":ram(plan.available)+" RAM available"}</span>
        <span>{new Set(eligible(plan).map(a=>a.key)).size} running apps to close</span><span>{plan.rules.keep.length} always kept open</span></div>
      <p>Choose <b>Always keep open</b> to whitelist an app. {!all&&<>Other apps stay open unless you select <b>Close before play</b>. </>} Changes save automatically.</p>
      <input type="search" aria-label="Search running apps and saved rules" placeholder="Search running apps and saved rules" value={query} onChange={e=>setQuery(e.target.value)}/>
      <div className="clean-list">{names.map(key=>{
        const bytes=usage(plan,key);
        const value=plan.rules.keep.includes(key)?"keep":all?"all":plan.rules.close.includes(key)?"close":"ignore";
        return <div className="clean-row" key={key} data-rule={value}><div><strong>{plan.labels[key]}</strong>
          <small>{bytes?ram(bytes)+" · main process":plan.unavailable?"Usage unavailable":"Saved rule · no eligible window"}</small></div>
          <select aria-label={plan.labels[key]+" rule"} disabled={locked} value={value} onChange={e=>change(key,e.target.value)}>
            {all?<option value="all">Close automatically</option>:<option value="ignore">Leave alone</option>}
            <option value="keep">Always keep open</option>{!all&&<option value="close">Close before play</option>}
          </select></div>
      })}{!names.length&&<p>No matching running apps or saved rules.</p>}</div>
      <p>Shows desktop apps with a main window, including minimized windows. Services, tray-only apps and recognized system, security and launcher processes are excluded. Rules apply by executable name. NEXORA never forces an app to quit. RAM readings are snapshots, and actual savings vary.</p>
    </>}
  </section>
}

export function CleanupReview({review,cancel,proceed}:{review:Review;cancel:()=>void;proceed:(choice?:Selection)=>void}){
  const {plan,game}=review;
  const apps=eligible(plan);
  const [selected,setSelected]=useState(()=>[...new Set(apps.map(a=>a.key))]);
  const panel=useRef<HTMLDialogElement>(null);
  useEffect(()=>{panel.current?.showModal()},[]);
  return <dialog className="scan-panel cleanup" ref={panel} aria-labelledby="cleanup-title" onCancel={e=>{e.preventDefault();cancel()}}>
    <h2 id="cleanup-title">Before playing {game.name}</h2>
    <p>Save your work first. Uncheck an app to keep it open for this launch. The whitelist always applies.</p>
    <div className="clean-list">{[...new Set(apps.map(a=>a.key))].map(k=>
      <label key={k} className="clean-row"><span><input type="checkbox" checked={selected.includes(k)}
        onChange={e=>setSelected(e.target.checked?[...selected,k]:selected.filter(key=>key!==k))}/> {plan.labels[k]}</span>
        <span>{ram(usage(plan,k))}</span></label>)}</div>
    <p>Main process RAM usage only. Apps can prompt to save or keep running.</p>
    <footer><button onClick={cancel}>Cancel</button><button onClick={()=>proceed()}>Play without closing</button>
    <button className="primary" disabled={!selected.length} onClick={()=>proceed({mode:"review",items:apps.filter(a=>selected.includes(a.key))})}>Close selected &amp; play</button></footer>
  </dialog>
}
