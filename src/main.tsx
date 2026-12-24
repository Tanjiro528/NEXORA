import type {Card} from "./Pulse";
import React, {useEffect, useState} from "react";
import {createRoot} from "react-dom/client";
import {invoke, isTauri} from "@tauri-apps/api/core";
import SecurityScan from "./SecurityScan";
import GameSettings from "./GameSettings";
import {CleanupReview,eligible,type Plan,type Review,type Selection} from "./Cleanup";
import Tour from "./Tour";
import Updates from "./Updates";
import {Dashboard,Storage} from "./Overview";
import Library from "./Library";
import "./style.css";

type Game = {id:string; name:string; source:string; folder:string};
type Reading = {cards?:Card[];cpu:number|null; ram:number|null; gpu:number|null; adapter:string|null};
const empty:Reading = {cpu:null,ram:null,gpu:null,adapter:null};

import {getCurrentWindow} from "@tauri-apps/api/window";
import {WelcomeView,type Layout} from "./LibraryView";
import {Hub,Hud} from "./Hub";
import "./extras.css";

function App() {
  const [fullscreen,setFullscreen]=useState(false);
  const [intro,setIntro]=useState(()=>!sessionStorage.intro);
  useEffect(()=>{sessionStorage.intro="1";const timer=setTimeout(()=>setIntro(false),850);return()=>clearTimeout(timer)},[]);
  const switching=React.useRef(false);
  async function toggleScreen(){
    if(switching.current)return;
    switching.current=true;
    try{await invoke("fullscreen",{enabled:!fullscreen});setFullscreen(!fullscreen)}
    catch{setNotice("Fullscreen unavailable.")}
    finally{switching.current=false}
  }
  useEffect(()=>{
    function key(e:KeyboardEvent){
      if(e.key==="F5" || (e.key==="Escape"&&fullscreen&&!document.querySelector("dialog[open]"))){
        e.preventDefault();
        if(!e.repeat)void toggleScreen();
      }
    }
    window.addEventListener("keydown",key,true);
    return()=>window.removeEventListener("keydown",key,true);
  },[fullscreen]);
  const [layout,setLayout]=useState<Layout>(()=>localStorage.getItem("nx.libraryView")==="console"?"console":"desktop");
  const [welcome,setWelcome]=useState<"loading"|"choose"|"ready">("loading");
  function changeLayout(mode:Layout){
    localStorage.setItem("nx.libraryView",mode);
    setLayout(mode);
    if(welcome==="choose"){setWelcome("ready");setTour(true)}
  }
  const [tour,setTour]=useState(false);
  const [games,setGames] = useState<Game[]>([]);
  const [review,setReview]=useState<Review|null>(null);
  const [scanGame,setScanGame] = useState<Game|null>(null);
  const [settings,setSettings]=useState<Game|null>(null);
  const [coverVersion,setCoverVersion]=useState(0);
  const [section,setSection] = useState("Library");
  const [busy,setBusy] = useState("");
  const [notice,setNotice] = useState("");
  const [saved,setSaved] = useState(false);
  const [reading,setReading] = useState<Reading>(empty);
  const [quiet,setQuiet] = useState(()=>localStorage.getItem("quiet")==="yes");
  const native = isTauri();
  useEffect(()=>{if(native)void invoke("sampling_mode",{quiet}).catch(()=>{});},[native,quiet]);
  async function reload() { setGames(await invoke<Game[]>("library")); }
  async function refresh() {
    const previous = new Set((await invoke<Game[]>("library")).map(g=>g.id));
    const warnings = await invoke<string[]>("discover");
    const updated = await invoke<Game[]>("library"); setGames(updated);
    const added = updated.filter(g=>!previous.has(g.id)).length;
    return "Library refreshed. "+added+" new games found."+(warnings.length?" Some locations could not be read.":"");
  }
  async function act(label:string,run:()=>Promise<string>) {
    setBusy(label); setNotice("");
    try { setNotice(await run()); } catch(e) { setNotice(String(e)); }
    finally { setBusy(""); }
  }
  useEffect(()=>{
    if (!native) { setWelcome("ready"); setNotice("Open NEXORA on Windows to access your local library."); return; }
    void invoke<boolean>("first_visit").then(first=>{
      if(first&&!localStorage.getItem("nx.libraryView")){setIntro(false);setWelcome("choose")}
      else setWelcome("ready");
    }).catch(()=>setWelcome("ready"));
    void act("Discovering games",async()=>{
      await reload();
      setSaved(await invoke<boolean>("profile",{action:"status"}));
      return refresh();
    });
  },[]);
  useEffect(()=>{
    if (!native || quiet || section!=="System") return;
    let alive=true;
    let timer:ReturnType<typeof setTimeout>;
    async function sample() {
      let next=empty;
      try { next=await invoke<Reading>("monitor"); } catch { /* Show unavailable readings. */ }
      if (alive) { setReading(next); timer=setTimeout(sample,5000); }
    }
    setReading(empty); void sample();
    return ()=>{ alive=false; clearTimeout(timer); };
  },[native,section,quiet]);
  useEffect(()=>{
    if(!native || busy || review || scanGame || settings)return;
    let active=true;
    let reading=false;
    async function checkFiles(){
      if(document.hidden || reading)return;
      reading=true;
      try{
        const next=await invoke<Game[]>("library");
        if(active)setGames(old=>JSON.stringify(old)===JSON.stringify(next)?old:next);
      }catch{/* Keep the current view during a temporary database error. */}
      finally{reading=false}
    }
    const timer=setInterval(checkFiles,30000);
    window.addEventListener("focus",checkFiles);
    return()=>{active=false;clearInterval(timer);window.removeEventListener("focus",checkFiles)};
  },[native,busy,review,scanGame,settings]);
  async function launch(g:Game,cleanup?:Selection){
    try{
      const report=await invoke<string>("launch",{id:g.id,cleanup:cleanup??null});
      return (report||"")+"Launch requested for "+g.name+".";
    }catch(error){await reload();throw error}
  }
  function play(g:Game){
    if(busy||review)return;
    void act("Preparing "+g.name,async()=>{
      const plan=await invoke<Plan>("cleanup_plan",{settings:false}).catch(()=>null);
      if(!plan)return "App cleanup unavailable. "+await launch(g);
      if(plan.rules.mode==="off")return launch(g);
      const items=eligible(plan);
      if(!items.length)return launch(g);
      if(plan.rules.mode==="review"){setReview({game:g,plan});return ""}
      return launch(g,{mode:plan.rules.mode,items});
    });
  }
  const disabled=!!busy || !!review || !native;
  if(welcome==="choose")return <WelcomeView layout={layout} change={changeLayout}/>;
  if(welcome==="loading")return <div className="intro"><div className="brand"><i/>NEXORA</div></div>;
  return <div className="shell">
    {intro&&<div className="intro" aria-hidden="true"><div className="brand"><i/>NEXORA</div></div>}
    <header><div className="brand"><i aria-hidden="true"/>NEXORA</div><nav aria-label="Main navigation">{["Library","Dashboard","Storage","System"].map(s=><button key={s} aria-current={section===s?"page":undefined} onClick={()=>setSection(s)}>{s}</button>)}<button title="Toggle fullscreen (F5)" aria-keyshortcuts="F5" aria-pressed={fullscreen} onClick={()=>void toggleScreen()}>{fullscreen?"Exit fullscreen":"Fullscreen"} · F5</button></nav><span className="version">v1.1.1</span></header>
    <main className={section==="Library"?"library-main":""}>
    <div role="status" className="status">{busy ? busy+"…" : notice}</div>
    <Hub cards={reading.cards} quiet={quiet} layout={layout} change={changeLayout} visible={section==="System"} restore={setSaved}/>
    <Updates visible={section==="System"}/>
    {section==="Dashboard"?<Dashboard games={games} revision={coverVersion} play={play} disabled={disabled} open={g=>{localStorage.setItem("library.selection",g.id);setSection("Library")}}/>:
    section==="Storage"?<Storage games={games} manage={setSettings}/>:
    section==="Library"?<Library layout={layout} fullscreen={fullscreen} exit={()=>void toggleScreen()} games={games} disabled={disabled} revision={coverVersion}
      refresh={()=>void act("Discovering games",refresh)}
      add={()=>void act("Choosing executable",async()=>{const added=await invoke<boolean>("add_game");await reload();return added?"Game added.":""})}
      launch={play}
      scan={setScanGame} settings={setSettings}/>:<>      <h2>Hardware activity</h2><div className="meters">{(["cpu","ram","gpu"] as const).map(k=><div className="meter" key={k}><span>{k.toUpperCase()}</span><strong>{reading[k]===null?"—":reading[k]+"%"}</strong><progress aria-label={k+" utilization"} max={100} value={reading[k]??0} style={{visibility:reading[k]===null?"hidden":"visible"}}/><p>{reading[k]===null?"Reading unavailable":k==="gpu"?reading.adapter:k==="ram"?"Physical memory used":"Processor utilization"}</p></div>)}</div>
      <section className="power"><h2>Power profile</h2><p>{saved?"Your previous Windows plan is saved. Restore it when you finish playing.":"Use the installed Windows High performance plan until you restore your previous settings. This can increase heat and battery use."}</p><button disabled={disabled} onClick={()=>void act("Updating power plan",async()=>{setSaved(await invoke<boolean>("profile",{action:saved?"restore":"performance"}));return saved?"Previous settings restored or a newer Windows choice retained.":"High performance enabled.";})}>{saved?"Restore previous settings":"Use High performance"}</button></section>
      <section className="power"><h2>Lightweight mode</h2><p>Pause hardware sampling to reduce NEXORA’s background work while gaming.</p><button aria-pressed={quiet} onClick={()=>{localStorage.setItem("quiet",quiet?"no":"yes");setQuiet(!quiet);setReading(empty);}}>{quiet?"Resume hardware sampling":"Pause hardware sampling"}</button></section>
    </>}</main>{review&&<CleanupReview review={review} cancel={()=>setReview(null)} proceed={choice=>{
      setReview(null);
      void act("Preparing "+review.game.name,()=>launch(review.game,choice))
    }}/>}
    {tour && <Tour close={()=>setTour(false)}/>}{settings && <GameSettings game={settings} revision={coverVersion} changed={()=>setCoverVersion(n=>n+1)} close={()=>setSettings(null)}/>} {scanGame && <SecurityScan game={scanGame} close={()=>setScanGame(null)}/>}</div>
}
function isOverlay(){
  if(location.hash==="#hud")return true;
  try{return isTauri()&&getCurrentWindow().label==="hud"}catch{return false}
}
createRoot(document.getElementById("root")!).render(isOverlay()?<Hud/>:<App/>);

