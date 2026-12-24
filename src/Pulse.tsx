/// <reference types="vite/client" />
import license from "../src-tauri/pulse/adlx/LICENSE?raw";
import {invoke} from "@tauri-apps/api/core";
import {useState} from "react";
import "./pulse.css";

export type Card={adapter:string;source:string;gpu:number|null;gpuTemp:number|null;gpuPower:number|null;used:number|null;total:number|null};
type Session={frameStatus?:string;name:string;metrics:Record<string,number|null|string>};
const show=(n:unknown,unit:string)=>typeof n==="number"?n.toFixed(1).replace(/\.0$/,"")+unit:"—";

export function Pulse({cards,sample,quiet}:{cards?:Card[];sample?:Session;quiet:boolean}){
  const [busy,setBusy]=useState(false);
  const [error,setError]=useState("");
  const m=sample?.metrics;
  async function authorize(){
    setBusy(true);setError("");
    try{await invoke("request_frames")}catch(e){setError(String(e))}
    finally{setBusy(false)}
  }
  return <section className="power pulse" aria-label="NEXORA Pulse">
    <div className="pulse-title"><h2>NEXORA Pulse</h2><small>{quiet?"Paused":sample?sample.name:"System overview"}</small></div>
    {!quiet&&<>
    <div className="pulse-cards">{cards?.map((card,i)=>
      <article key={i} className={m?.adapter===card.adapter?"pulse-active":""}>
        <small>{card.source}{m?.adapter===card.adapter?" · Session GPU":""}</small>
        <h3>{card.adapter}</h3>
        <div className="pulse-stats">{[["GPU",show(card.gpu,"%")],["Temperature",show(card.gpuTemp,"°C")],["Power",show(card.gpuPower," W")]].map(([k,v])=><div key={k}><small>{k}</small><strong>{v}</strong></div>)}</div>
        <small>Dedicated memory · {show(card.used,"")} / {show(card.total,"")} MiB</small>
        {card.used!=null && !!card.total&&<progress aria-label={card.adapter+" memory"} max={card.total} value={card.used}/>}
      </article>)}</div>
    {cards?.length===0&&<p>No GPU readings available.</p>}
    {sample&& !m?.adapter&&<p>Waiting for a clear GPU activity reading from this game.</p>}
    <h3>Frame pacing</h3>
    {sample&&<div className="pulse-stats">{[["FPS",show(m?.fps,"")],["1% low",show(m?.low," FPS")],["Frame time",show(m?.frameMs," ms")],["Long frames",show(m?.spikes,"")]].map(([k,v])=><div key={k}><small>{k}</small><strong>{v}</strong></div>)}</div>}
    {sample?.frameStatus==="denied"?<>
      <p>Windows needs permission for FPS tracking. Approve a separate frame collector for this game only. It stops when the game or NEXORA closes.</p>
      <button disabled={busy} onClick={()=>void authorize()}>{busy?"Waiting for Windows…":"Enable FPS for this game"}</button>
      {error&&<p role="alert">{error}</p>}</>:<p>{!sample?"Launch a game to check frame pacing.":sample.frameStatus==="requesting"?"Waiting for Windows permission…":sample.frameStatus==="csv"?"Using your live CSV for FPS.":sample.frameStatus==="unavailable"?"Windows frame capture is unavailable.":sample.frameStatus==="paused"?"Sampling paused.":"Pulse measures successful DXGI presentations over the last five seconds. 1% low needs 100 intervals. Unsupported games may have no frame readings."}</p>}
    <details><summary>AMD ADLX license</summary><p style={{whiteSpace:"pre-wrap"}}>{license}</p></details>
    </>}
  </section>
}
