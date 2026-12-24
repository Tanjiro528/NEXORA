import {Pulse,type Card} from "./Pulse";
import {useEffect,useRef,useState} from "react";
import {CleanupSettings} from "./Cleanup";
import {ViewChoices,type Layout} from "./LibraryView";
import {invoke,isTauri} from "@tauri-apps/api/core";

type Sample={frameStatus?:string;id:string;name:string;start:number;at:number;metrics:Record<string,number|null|string>};
type Live={enabled?:boolean;sample?:Sample;boosted:boolean;hotkey:boolean};
const metrics=[["fps","FPS",""],["gpu","GPU","%"],["gpuTemp","GPU","°C"],["cpu","CPU","%"],["cpuTemp","CPU","°C"],["ram","RAM","%"]];
const themes=["Aurora","Violet","Solar","Glacier"];
const read=(name:string)=>localStorage.getItem("nx."+name)||"";
const save=(name:string,value:string)=>localStorage.setItem("nx."+name,value);
function hot(sample?:Sample){
  if(!sample || read("alerts")!=="yes")return "";
  return ["cpuTemp","gpuTemp"].filter(k=>typeof sample.metrics[k]==="number" && sample.metrics[k]!>=Number(read(k)||85))
    .map(k=>k.slice(0,3).toUpperCase()+" "+Math.round(Number(sample.metrics[k]))+"°C").join(" · ");
}
function useLive(){
  const [live,setLive]=useState<Live>({boosted:false,hotkey:false});
  useEffect(()=>{
    if(!isTauri())return;
    let active=true;
    async function load(){
      const data=await invoke<Live>("live_read").catch(()=>null);
      if(active)setLive(data||{boosted:false,hotkey:false});
    }
    void load();const timer=setInterval(load,1000);
    return()=>{active=false;clearInterval(timer)};
  },[]);
  return live;
}
export function Hud(){
  const {sample}=useLive();
  const [now,tick]=useState(Date.now);
  const [corner,setCorner]=useState(read("corner")||"tr");
  useEffect(()=>{
    const timer=setInterval(()=>tick(Date.now()),500);
    const sync=()=>setCorner(read("corner")||"tr");
    window.addEventListener("storage",sync);
    return ()=>{clearInterval(timer);window.removeEventListener("storage",sync)};
  },[]);
  if(!sample)return <div className="hud"/>;
  const elapsed=Math.max(0,Math.floor(now/1000)-sample.start);
  const pad=(n:number)=>String(n).padStart(2,"0");
  return <div style={{justifyContent:corner.endsWith("r")?"flex-end":"flex-start"}} className="hud" role="status">
    {metrics.map(([key,label,unit])=>{
      const value=sample.metrics[key];
      if(typeof value!=="number"){
        if(key!=="fps")return null;
        const state=sample.frameStatus;
        return <span key="fps">FPS <b>{state==="denied"?"Locked":state==="requesting"?"Pending":state==="paused"?"Paused":"—"}</b></span>;
      }
      const alert=key.endsWith("Temp")&&read("alerts")==="yes"&&typeof value==="number"&&value>=Number(read(key)||85);
      return <span key={key} className={alert?"over":""}>{alert?"▲ ":""}{label} <b>{typeof value==="number"?Math.round(value)+unit:"—"}</b></span>;
    })}
    <span>TIME <b>{Math.floor(elapsed/3600)}:{pad(Math.floor(elapsed/60)%60)}:{pad(elapsed%60)}</b></span>
  </div>
}
export function Hub({cards,quiet,visible,restore,layout,change}:{cards?:Card[];quiet:boolean;layout:Layout;change:(mode:Layout)=>void;visible:boolean;restore:(v:boolean)=>void}){
  const live=useLive();
  const [automatic,setAutomatic]=useState(read("autoOverlay")!=="off");
  useEffect(()=>{
    save("autoOverlay",automatic?"on":"off");
    if(isTauri())void invoke("auto_overlay",{enabled:automatic}).catch(e=>setMessage(String(e)));
  },[automatic]);
  const [corner,setCorner]=useState(read("corner")||"tr");
  useEffect(()=>{
    save("corner",corner);
    if(isTauri())void invoke("overlay_position",{corner}).catch(e=>setMessage(String(e)));
  },[corner]);
  const [theme,setTheme]=useState(read("theme")||themes[0]);
  const [accent,setAccent]=useState(read("accent"));
  const [auto,setAuto]=useState(read("boost")==="yes");
  const [alerts,setAlerts]=useState(read("alerts")==="yes");
  const [message,setMessage]=useState("");
  const [power,setPower]=useState("");
  const [csv,setCsv]=useState("");
  const warning=hot(live.sample);
  const prior=useRef(false);
  useEffect(()=>{
    document.documentElement.dataset.theme=theme;save("theme",theme);
    document.documentElement.style.setProperty("--accent",accent||"");save("accent",accent);
  },[theme,accent]);
  useEffect(()=>{
    if(warning&&!prior.current)void invoke("overlay",{visible:true}).catch(e=>setMessage(String(e)));
    prior.current=!!warning;
  },[warning]);
  const current=live.sample?.id;
  useEffect(()=>{
    if(!isTauri())return;
    let active=true;
    if(!auto&&!live.boosted){setPower("");return}
    if(auto&&!current&&!live.boosted){setPower("");invoke<boolean>("profile",{action:"status"}).then(v=>{if(active)restore(v)}).catch(()=>{});return}
    invoke<boolean>("session_boost",{enabled:auto}).then(v=>{
      if(active){setPower(v?"High performance active":"");if(v||live.boosted)restore(v)}
    }).catch(e=>{if(active)setPower(String(e))});
    return()=>{active=false};
  },[auto,current,live.boosted]);
  async function source(clear:boolean){
    try{const value=await invoke<string|null>("fps_source",{clear});if(value!==null)setCsv(value)}
    catch(e){setMessage(String(e))}
  }
  return <>
    {warning&&<div className="nx-alert" role="alert">Temperature alert · {warning}</div>}
    {visible&&<div className="hub">
      <section className="power"><h2>Appearance</h2>
      <h3>Library view</h3>
      <ViewChoices layout={layout} change={change}/>
      <p role="status">{layout==="console"?"Console":"Desktop"} view selected. Open Library to use it.</p>
      <h3>Theme</h3>
      {themes.map(t=><button key={t} aria-pressed={theme===t} onClick={()=>{setTheme(t);setAccent("")}}>{t}</button>)}
      <label>Custom accent <input type="color" value={accent||"#86e9dc"} onChange={e=>setAccent(e.target.value)}/></label>
      <p>Press F5 to switch between fullscreen and windowed mode. In the fullscreen library, use the D-pad to select a game, A / Cross to play and B / Circle to exit.</p></section>
      <Pulse cards={cards} sample={live.sample} quiet={quiet}/>
      <CleanupSettings/>
      <section className="power"><h2>Live overlay</h2>
      <label><input type="checkbox" checked={automatic} onChange={e=>setAutomatic(e.target.checked)}/> Start the FPS overlay automatically for every game</label>
      <p>{quiet?"Resume hardware sampling to enable automatic FPS.":automatic?"Windows may ask for frame capture permission once per launch. Declining keeps the other readings visible.":"Use Toggle overlay and request FPS access manually when needed."}</p>
      <p>{live.hotkey?"Alt + N toggles the overlay.":"Hotkey unavailable. Use the button below."} {live.enabled?"On":"Off"} · Only visible while a tracked game is in front. Use windowed or borderless mode.</p>
      <p>Close NEXORA during play to keep tracking in the system tray. Click the tray icon to reopen. The hidden launcher exits after the last tracked game closes.</p>
      <label>Overlay position <select value={corner} onChange={e=>setCorner(e.target.value)}>
        <option value="tr">Top right</option><option value="tl">Top left</option>
        <option value="br">Bottom right</option><option value="bl">Bottom left</option>
      </select></label>
      <p>FPS shows a dash when no frames are available. CPU temperature needs a running LibreHardwareMonitor or OpenHardwareMonitor sensor provider.</p>
      <button onClick={()=>void invoke("overlay",{visible:null}).catch(e=>setMessage(String(e)))}>Toggle overlay</button>
      <button onClick={()=>void source(false)}>Select live PresentMon CSV…</button>
      {csv&&<button onClick={()=>void source(true)}>Disconnect {csv}</button>}
      <p>Native frame tracking is automatic. Select a CSV only to override FPS for this session.</p>
      <label><input type="checkbox" checked={alerts} onChange={e=>{save("alerts",e.target.checked?"yes":"");setAlerts(e.target.checked)}}/> Show overlay when a sensor reaches my threshold</label>
      {alerts&&["cpuTemp","gpuTemp"].map(k=><label key={k}>{k.slice(0,3).toUpperCase()} °C <input type="number" min="30" max="110" defaultValue={read(k)||85} onChange={e=>{if(e.target.value&&e.target.validity.valid)save(k,e.target.value)}}/></label>)}
      <p>These are personal reminders. Missing sensors and paused sampling cannot trigger alerts.</p>
      <label><input type="checkbox" checked={auto} onChange={e=>{save("boost",e.target.checked?"yes":"");setAuto(e.target.checked)}}/> Smart booster</label>
      <p>Use Windows High performance while a game is detected, then restore the previous plan. Can increase heat and battery use. {power}</p></section>
      <section className="power"><h2>Support</h2>
      <button onClick={()=>void invoke("open_link",{kind:"issues"}).catch(e=>setMessage(String(e)))}>Report a bug on GitHub ↗</button>
      <p>Review your report for personal information before posting. No logs are attached automatically.</p></section>
      {message&&<p role="status">{message}</p>}
    </div>}
  </>
}
