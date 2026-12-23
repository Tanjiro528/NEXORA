import "./library.css";
import {invoke} from "@tauri-apps/api/core";
import {useEffect,useRef,useState} from "react";

import {ConsoleView,type Layout} from "./LibraryView";
import Activity from "./Activity";
import {GamePage} from "./GamePage";
import type {Game} from "./GameSettings";

type Props={layout:Layout;fullscreen:boolean;exit:()=>void;games:Game[];disabled:boolean;revision:number;refresh:()=>void;add:()=>void;launch:(g:Game)=>void;scan:(g:Game)=>void;settings:(g:Game)=>void};
type Entry={star?:boolean;status?:string};
type Recent={id:string;at:number;seconds:number};
const groups=["All games","Favourites","Recent","Backlog","Completed"];
const key="library.collections.v1";
function loadEntries():Record<string,Entry>{
  try{return JSON.parse(localStorage.getItem(key)||"{}")??{}}catch{return {}}
}
export default function Library(p:Props){
  const [query,setQuery]=useState("");
  const [provider,setProvider]=useState("All");
  const [selected,setSelected]=useState(()=>localStorage.getItem("library.selection")||"");
  
  const [group,setGroup]=useState("All games");
  const [entries,setEntries]=useState(loadEntries);
  const [recent,setRecent]=useState<Recent[]>([]);
  const [failed,setFailed]=useState(false);
  useEffect(()=>{
    let active=true;
    function load(){
      invoke<{recent:Recent[]}>("dashboard").then(d=>{if(active){setRecent(d.recent);setFailed(false)}}).catch(()=>{if(active)setFailed(true)});
    }
    load();
    window.addEventListener("focus",load);
    return ()=>{active=false;window.removeEventListener("focus",load)};
  },[group]);
  const stats=new Map(recent.map(r=>[r.id,r]));
  const matches=p.games.filter(g=>(provider==="All"||provider===g.source)&&g.name.toLowerCase().includes(query.trim().toLowerCase()));
  function collection(name:string){
    const list=matches.filter(g=>name==="All games" || (name==="Favourites"?entries[g.id]?.star:
      name==="Recent"?stats.has(g.id):entries[g.id]?.status===name));
    return name==="Recent"?list.sort((a,b)=>stats.get(b.id)!.at-stats.get(a.id)!.at).slice(0,10):list;
  }
  const filtered=collection(group);
  const game=filtered.find(g=>g.id===selected)??filtered[0];
  const entry=entries[game?.id]??{};
  function update(change:Entry){
    const next={...entries,[game.id]:{...entry,...change}};
    localStorage.setItem(key,JSON.stringify(next));setEntries(next);
  }
  function reset(){setQuery("");setProvider("All");setGroup("All games")}
  function select(id:string){setSelected(id);localStorage.setItem("library.selection",id)}
  const [details,setDetails]=useState(false);
  const consoleGrid=p.layout==="console"&&!details;
  const held=useRef("wait");
  useEffect(()=>{
    if(!p.fullscreen||consoleGrid){held.current="wait";return}
    const timer=setInterval(()=>{
      if(!document.hasFocus()||document.querySelector("dialog[open]")){held.current="wait";return}
      const pad=Array.from(navigator.getGamepads?.()||[]).find(v=>v?.connected&&v.mapping==="standard");
      if(!pad){held.current="wait";return}
      const down=(i:number)=>pad.buttons[i]?.pressed;
      const x=pad.axes[0]||0,y=pad.axes[1]||0;
      const action=down(1)?"exit":down(0)?"play":down(12)||down(14)||x<-.55||y<-.55?"prev":down(13)||down(15)||x>.55||y>.55?"next":"";
      if(action&&!held.current){
        if(action==="exit")p.exit();
        else if(action==="play"){if(game&&!p.disabled)p.launch(game)}
        else if(game){
          const next=filtered[filtered.indexOf(game)+(action==="prev"?-1:1)];
          if(next){select(next.id);requestAnimationFrame(()=>document.querySelector(".title-list [aria-current]")?.scrollIntoView({block:"nearest"}))}
        }
      }
      held.current=action;
    },65);
    return()=>clearInterval(timer);
  },[p,filtered,game,consoleGrid]);
  if(consoleGrid)return <ConsoleView games={filtered} selected={game} select={select} disabled={p.disabled}
    play={p.launch} revision={p.revision} open={()=>setDetails(true)} exit={()=>{if(p.fullscreen)p.exit()}}
    tools={<>
      <input type="search" aria-label="Search games" value={query} placeholder="Search games" onChange={e=>setQuery(e.target.value)}/>
      <select aria-label="Collection" value={group} onChange={e=>setGroup(e.target.value)}>{groups.map(g=><option key={g}>{g}</option>)}</select>
      <select aria-label="Filter by launcher" value={provider} onChange={e=>setProvider(e.target.value)}><option value="All">All launchers</option>{Array.from(new Set(p.games.map(g=>g.source))).map(v=><option key={v}>{v}</option>)}</select>
      <button disabled={p.disabled} onClick={p.add}>＋ Add game</button><button disabled={p.disabled} onClick={p.refresh}>Refresh</button>
    </>}
    empty={<div className="console-empty"><h2>{p.games.length?"No matching games":"Build your library"}</h2>
      {p.games.length?<button onClick={reset}>Show all games</button>:<p>Refresh to find installed games or choose Add game.</p>}</div>}/>;
  return <div className="library-layout"><aside className="library-rail">{details&&<button onClick={()=>setDetails(false)}>← Back to Console</button>}<div className="rail-heading"><h2>Library</h2><small>{p.games.length}</small></div>
    <input aria-label="Search games" type="search" placeholder="Search your games" value={query} onChange={e=>setQuery(e.target.value)}/>
    <select aria-label="Filter by launcher" value={provider} onChange={e=>setProvider(e.target.value)}><option value="All">All launchers</option>{["Steam","Epic","GOG","Rockstar","Ubisoft","Manual"].map(v=><option key={v}>{v}</option>)}</select>
    <div className="shelves" role="group" aria-label="Collections">{groups.map(name=><button key={name} aria-pressed={group===name} onClick={()=>setGroup(name)}>{name}<span>{collection(name).length}</span></button>)}</div>
    <div className="title-list">{filtered.map(g=><button key={g.id} aria-current={game?.id===g.id?"true":undefined} onClick={()=>select(g.id)}><span className="monogram">{g.name.slice(0,1)}</span><span>{g.name}<small>{g.source}{stats.has(g.id)?" · "+Math.floor(stats.get(g.id)!.seconds/3600)+"h "+Math.floor(stats.get(g.id)!.seconds%3600/60)+"m":""}</small></span>{entries[g.id]?.star&&<b aria-label="Favourite">★</b>}</button>)}
    {!filtered.length && <p>{p.games.length?"No matching games.":"Your library is empty."}</p>}</div>
    <div className="rail-tools"><button disabled={p.disabled} onClick={p.add}>＋ Add game</button><button disabled={p.disabled} onClick={p.refresh}>Refresh games</button></div>
    </aside><div className="library-detail">
    {game?<><GamePage key={game.id} game={game} revision={p.revision} actions={<><div className="game-actions"><button disabled={p.disabled} className="play" onClick={()=>p.launch(game)}>▶ Play</button><button disabled={p.disabled} onClick={()=>p.scan(game)}>Security scan</button><button disabled={p.disabled} onClick={()=>p.settings(game)}>Settings</button></div>
    <div className="organize"><button aria-pressed={!!entry.star} onClick={()=>update({star:!entry.star})}>{entry.star?"★ Favourite":"☆ Favourite"}</button>
    <select aria-label="Play status" value={entry.status||""} onChange={e=>update({status:e.target.value})}><option value="">Set play status</option><option>Backlog</option><option>Completed</option></select>
    {stats.has(game.id)&&<small>Last played {new Date(stats.get(game.id)!.at*1000).toLocaleDateString()}</small>}</div></>
    }/><Activity key={"stats-"+game.id} id={game.id}/><details className="install-info"><summary>Installation folder</summary><p>{game.folder}</p></details></>:<div className="blank"><h2>{p.games.length?group==="Recent"&&failed?"Play history unavailable":"No games in this view":"Build your library"}</h2><p>{p.games.length?"Try another collection or clear your filters.":"Refresh to find installed games, or add a game executable."}</p>{!!p.games.length&&<button onClick={reset}>Show all games</button>}</div>}
    </div></div>
}

