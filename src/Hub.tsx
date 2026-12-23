import {useEffect,useRef,useState} from "react";
import {invoke,isTauri} from "@tauri-apps/api/core";
import {GameCover,type Game} from "./GameSettings";

type Sample={id:string;name:string;start:number;at:number;metrics:Record<string,number|null>};
type Live={sample?:Sample;boosted:boolean;hotkey:boolean};
const metrics=[["fps","FPS",""],["cpu","CPU","%"],["gpu","GPU","%"],["ram","RAM","%"],["cpuTemp","CPU","°C"],["gpuTemp","GPU","°C"]];
const themes=["Aurora","Violet","Solar","Glacier"];
const read=(name:string)=>localStorage.getItem("nx."+name)||"";
const save=(name:string,value:string)=>localStorage.setItem("nx."+name,value);
function hot(sample?:Sample){
  if(!sample || read("alerts")!=="yes")return "";
  return ["cpuTemp","gpuTemp"].filter(k=>typeof sample.metrics[k]==="number" && sample.metrics[k]!>=Number(read(k)||85))
    .map(k=>k.slice(0,3).toUpperCase()+" "+Math.round(sample.metrics[k]!)+"°C").join(" · ");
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
    void load();const timer=setInterval(load,3000);
    return()=>{active=false;clearInterval(timer)};
  },[]);
  return live;
}
export function Hud(){
  const {sample}=useLive();
  return <div className="hud"><div><b>{sample?.name||"NEXORA"}</b><small>{sample?Math.floor((sample.at-sample.start)/60)+"m":"Alt + N"}</small></div>
    <section>{metrics.map(([key,name,unit])=>{
      const value=sample?.metrics[key];
      return <span key={key}>{name} <b>{typeof value==="number"?Math.round(value)+unit:"—"}</b></span>;
    })}</section>
    <small role="status">{hot(sample)?"Temperature alert · "+hot(sample):sample?"Sampled "+new Date(sample.at*1000).toLocaleTimeString():"Waiting for a tracked game"}</small></div>
}
type Friend={name:string;game:string;state:number};
function Friends(){
  const [account,setAccount]=useState(read("steam"));
  const [key,setKey]=useState("");
  const [list,setList]=useState<Friend[]>();
  const [status,setStatus]=useState("");
  async function load(){
    setStatus("Loading…");setList(undefined);
    try{
      const data=await invoke<Friend[]>("friends",{account,key});
      setList(data.sort((a,b)=>Number(!!b.game)-Number(!!a.game)||Number(!!b.state)-Number(!!a.state)||a.name.localeCompare(b.name)));
      save("steam",account);setStatus(data.length+" friends returned by Steam.");
    }catch(e){setStatus(String(e))}finally{setKey("")}
  }
  return <section className="power"><h2>Steam friends</h2>
    <p>Open Steam for chat and invites, or load a snapshot here. Your SteamID64 and personal Web API key go to Steam. Only the ID is saved.</p>
    <button onClick={()=>void invoke("open_link",{kind:"friends"}).catch(e=>setStatus(String(e)))}>Open Steam friends</button>
    <details><summary>Show friends in NEXORA</summary>
      <label>SteamID64 <input autoComplete="off" value={account} onChange={e=>setAccount(e.target.value.trim())}/></label>
      <label>Web API key <input type="password" autoComplete="off" value={key} onChange={e=>setKey(e.target.value.trim())}/></label>
      <button disabled={!key||!account||status==="Loading…"} onClick={()=>void load()}>Load friends</button>
      <p role="status">{status}</p>
      {list?.map((f,i)=><div className="nx-row" key={i}><b>{f.name}</b><span>{f.game||["Offline","Online","Busy","Away","Snooze","Trading","Looking to play"][f.state]||"Unknown"}</span></div>)}
    </details></section>
}
export function Hub({visible,games,restore}:{visible:boolean;games:Game[];restore:(v:boolean)=>void}){
  const live=useLive();
  const [theme,setTheme]=useState(read("theme")||themes[0]);
  const [accent,setAccent]=useState(read("accent"));
  const [auto,setAuto]=useState(read("boost")==="yes");
  const [alerts,setAlerts]=useState(read("alerts")==="yes");
  const [client,setClient]=useState(read("client"));
  const [discord,setDiscord]=useState(read("discord")==="yes");
  const [state,setState]=useState("");
  const [message,setMessage]=useState("");
  const [power,setPower]=useState("");
  const [csv,setCsv]=useState("");
  const [pending,setPending]=useState<string[]>([]);
  const [unavailable,setUnavailable]=useState(false);
  const warning=hot(live.sample);
  const prior=useRef(false);
  useEffect(()=>{
    document.documentElement.dataset.theme=theme;save("theme",theme);
    document.documentElement.style.setProperty("--accent",accent||"");save("accent",accent);
  },[theme,accent]);
  useEffect(()=>{
    if(!isTauri()||!games.some(g=>g.source==="Steam"))return;
    let active=true;
    const poll=()=>invoke<string[]>("pending_updates").then(ids=>{if(active){setPending(ids||[]);setUnavailable(false)}}).catch(()=>{if(active)setUnavailable(true)});
    void poll();const interval=setInterval(poll,300000);
    return()=>{active=false;clearInterval(interval)};
  },[games]);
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
  useEffect(()=>{
    if(!isTauri())return;
    let active=true;
    invoke<string>("presence",{client:discord?read("client"):""}).then(v=>{if(active)setState(v)}).catch(e=>{if(active)setState(String(e))});
    return()=>{active=false};
  },[discord,current]);
  const updates=games.filter(g=>pending.includes(g.id));
  async function source(clear:boolean){
    try{const value=await invoke<string|null>("fps_source",{clear});if(value!==null)setCsv(value)}
    catch(e){setMessage(String(e))}
  }
  return <>
    {warning&&<div className="nx-alert" role="alert">Temperature alert · {warning}</div>}
    {!!updates.length&&<div className="nx-update">Steam updates pending · {updates.map(g=>g.name).join(", ")} <button onClick={()=>void invoke("open_link",{kind:"downloads"}).catch(e=>setMessage(String(e)))}>Downloads</button></div>}
    {visible&&<div className="hub">
      <section className="power"><h2>Appearance</h2>
      {themes.map(t=><button key={t} aria-pressed={theme===t} onClick={()=>{setTheme(t);setAccent("")}}>{t}</button>)}
      <label>Custom accent <input type="color" value={accent||"#86e9dc"} onChange={e=>setAccent(e.target.value)}/></label>
      <p>Use Big Picture for fullscreen play. Navigate with a connected gamepad or arrow keys, confirm with A / Cross or Enter, and exit with B / Circle or Escape.</p></section>
      <section className="power"><h2>Live overlay</h2>
      <p>{live.hotkey?"Alt + N toggles the overlay.":"Hotkey unavailable. Use the button below."} For windowed and borderless games. Readings use the latest tracked session sample.</p>
      <button onClick={()=>void invoke("overlay",{visible:null}).catch(e=>setMessage(String(e)))}>Toggle overlay</button>
      <button onClick={()=>void source(false)}>Select live PresentMon CSV…</button>
      {csv&&<button onClick={()=>void source(true)}>Disconnect {csv}</button>}
      <p>FPS requires a current CSV with game process IDs and frame times. Reconnect it each time you open NEXORA.</p>
      <label><input type="checkbox" checked={alerts} onChange={e=>{save("alerts",e.target.checked?"yes":"");setAlerts(e.target.checked)}}/> Show overlay when a sensor reaches my threshold</label>
      {alerts&&["cpuTemp","gpuTemp"].map(k=><label key={k}>{k.slice(0,3).toUpperCase()} °C <input type="number" min="30" max="110" defaultValue={read(k)||85} onChange={e=>{if(e.target.value&&e.target.validity.valid)save(k,e.target.value)}}/></label>)}
      <p>These are personal reminders. Missing sensors and paused sampling cannot trigger alerts.</p>
      <label><input type="checkbox" checked={auto} onChange={e=>{save("boost",e.target.checked?"yes":"");setAuto(e.target.checked)}}/> Smart booster</label>
      <p>Use Windows High performance while a game is detected, then restore the previous plan. Can increase heat and battery use. {power}</p></section>
      <Friends/>
      <section className="power"><h2>Discord Rich Presence</h2>
      <p>Share your tracked game title through the running Discord app. Enter a Discord application ID, never a secret or token.</p>
      <input aria-label="Discord application ID" disabled={discord} value={client} onChange={e=>setClient(e.target.value.trim())}/>
      <button disabled={!discord&&!/^\d{15,22}$/.test(client)} onClick={()=>{save("client",client);save("discord",discord?"":"yes");setDiscord(!discord)}}>{discord?"Disconnect":"Enable sharing"}</button>
      <p>{discord?current?state:"Waiting for a tracked game":"Sharing off"}</p></section>
      <section className="power"><h2>Support</h2><p>{unavailable?"Steam update check unavailable.":"Pending Steam updates appear automatically when reported by the local client."} Other stores manage their own updates.</p>
      <button onClick={()=>void invoke("open_link",{kind:"issues"}).catch(e=>setMessage(String(e)))}>Report a bug on GitHub ↗</button>
      <p>Review your report for personal information before posting. No logs are attached automatically.</p></section>
      {message&&<p role="status">{message}</p>}
    </div>}
  </>
}

export function Cinema({games,play,close,disabled,revision}:{games:Game[];play:(g:Game)=>void;close:()=>void;disabled:boolean;revision:number}){
  const [pos,setPos]=useState(0);
  const grid=useRef<HTMLDivElement>(null);
  const index=Math.min(pos,Math.max(0,games.length-1));
  const game=games[index];
  const [pad,setPad]=useState(false);
  const last=useRef("");
  useEffect(()=>{grid.current?.children[index]?.scrollIntoView({block:"nearest"})},[index]);
  useEffect(()=>{
    function move(action:string){
      const items=grid.current?.children;
      const across=items?.length?Array.from(items).filter(n=>(n as HTMLElement).offsetTop===(items[0] as HTMLElement).offsetTop).length:1;
      if(action==="Escape")close();
      else if(action==="Enter"){if(game&&!disabled)play(game)}
      else setPos(Math.max(0,Math.min(games.length-1,index+({ArrowRight:1,ArrowLeft:-1,ArrowUp:-across,ArrowDown:across}[action]||0))));
    }
    const key=(e:KeyboardEvent)=>{if(e.key==="Enter"&&document.activeElement?.closest(".cinema .toolbar"))return;if(["Escape","Enter","ArrowRight","ArrowLeft","ArrowUp","ArrowDown"].includes(e.key)){e.preventDefault();if(!e.repeat||e.key.startsWith("Arrow"))move(e.key)}};
    window.addEventListener("keydown",key);
    const timer=setInterval(()=>{
      const p=Array.from(navigator.getGamepads?.()||[]).find(p=>p?.connected&&p.mapping==="standard");
      setPad(!!p);
      const down=(n:number)=>p?.buttons[n]?.pressed;
      const x=p?.axes[0]||0,y=p?.axes[1]||0;
      const action=down(1)?"Escape":down(0)?"Enter":down(12)||y<-.55?"ArrowUp":down(13)||y>.55?"ArrowDown":down(14)||x<-.55?"ArrowLeft":down(15)||x>.55?"ArrowRight":"";
      if(action&&action!==last.current)move(action);
      last.current=action;
    },60);
    return()=>{window.removeEventListener("keydown",key);clearInterval(timer)};
  },[index,game,disabled,close,play,games]);
  return <div className="cinema">
    <div className="toolbar"><h2>Big Picture</h2><button onClick={close}>Exit · Esc</button></div>
    <div className="cinema-grid" ref={grid}>{games.map((g,i)=><button key={g.id} aria-pressed={i===index} onFocus={()=>setPos(i)} onClick={()=>setPos(i)}><GameCover game={g} revision={revision}/><strong>{g.name}</strong></button>)}</div>
    <div className="toolbar"><span>{pad?"Controller connected · A to play · B to exit":"Arrow keys to move · Enter to play"}</span>
      {game?<button className="play" disabled={disabled} onClick={()=>play(game)}>▶ Play {game.name}</button>:<p>Add games in Library first.</p>}</div>
  </div>
}
