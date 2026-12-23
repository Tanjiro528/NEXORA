import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";
import {GameCover,type Game} from "./GameSettings";
import Activity from "./Activity";

type Summary={recent:{id:string;at:number;seconds:number}[];days:{date:string;seconds:number}[]};
type Props={games:Game[];revision:number;open:(g:Game)=>void;play:(g:Game)=>void;disabled:boolean};
const time=(s:number)=>s<60?s+"s":s<3600?Math.floor(s/60)+"m":Math.floor(s/3600)+"h "+Math.floor(s%3600/60)+"m";
const size=(n:number)=>n<1e6?Math.ceil(n/1000)+" KB":n<1e9?(n/1e6).toFixed(1)+" MB":(n/1e9).toFixed(2)+" GB";

function Recap({games}:{games:Game[]}){
  const now=new Date();
  const current=now.getFullYear()+"-"+String(now.getMonth()+1).padStart(2,"0");
  const [month,setMonth]=useState(current);
  const [rows,setRows]=useState<{id:string;seconds:number;sessions:number}[]>([]);
  const [status,setStatus]=useState("");
  useEffect(()=>{
    let active=true;
    setStatus("Loading recap…");setRows([]);
    invoke<typeof rows>("recap",{month}).then(v=>{if(active){setRows(v||[]);setStatus(v?.length?"":"No recorded playtime for this month.")}}).catch(()=>{if(active)setStatus("Recap unavailable.")});
    return()=>{active=false};
  },[month]);
  const total=rows.reduce((n,r)=>n+r.seconds,0);
  return <section className="power recap"><div className="toolbar"><h2>Monthly recap</h2>
    <input aria-label="Recap month" type="month" max={current} value={month} onChange={e=>{if(e.target.value)setMonth(e.target.value)}}/></div>
    {status?<p>{status}</p>:<><p>{time(total)} played · {rows.length} titles · {rows.reduce((n,r)=>n+r.sessions,0)} sessions</p>
    {rows.slice(0,5).map(r=><div key={r.id}><div className="nx-row"><b>{games.find(g=>g.id===r.id)?.name||"Unavailable game"}</b><span>{time(r.seconds)}</span></div><progress value={r.seconds} max={total}/></div>)}</>}
    </section>
}
export function Dashboard(p:Props){
  const [summary,setSummary]=useState<Summary>();
  const [range,setRange]=useState(7);
  const [error,setError]=useState(false);
  const [report,setReport]=useState("");
  useEffect(()=>{
    let active=true;
    async function refresh(){
      try{const data=await invoke<Summary>("dashboard");if(active){setSummary(data);setError(false)}}
      catch{if(active)setError(true)}
    }
    void refresh();
    const timer=setInterval(refresh,15000);
    return()=>{active=false;clearInterval(timer)};
  },[]);
  if(!summary)return <p>{error?"Could not read play history. Retrying…":"Reading play history…"}</p>;
  const days=summary.days.slice(-range);
  const peak=Math.max(1,...days.map(d=>d.seconds));
  const recent=summary.recent.flatMap(row=>{
    const game=p.games.find(g=>g.id===row.id);
    return game?[{...row,game}]:[];
  });
  const selected=recent.find(row=>row.id===report)??recent[0];
  const top=[...recent].sort((a,b)=>b.seconds-a.seconds)[0];
  return <>
    <div className="toolbar"><h2>Gaming dashboard</h2><select aria-label="Playtime range" value={range} onChange={e=>setRange(Number(e.target.value))}><option value="7">Last 7 days</option><option value="30">Last 30 days</option></select></div>
    <section className="overview">
      <div><small>PLAYTIME · {range} DAYS</small><strong>{time(days.reduce((total,d)=>total+d.seconds,0))}</strong>
      <div className="daily">{days.map((d,i)=><div key={d.date} title={d.date+" · "+time(d.seconds)}>
        <i style={{height:100*d.seconds/peak+"%"}}/><span>{range===7?new Date(d.date+"T12:00").toLocaleDateString(undefined,{weekday:"short"}):i%5===0?d.date.slice(-2):""}</span>
      </div>)}</div></div>
      <div><small>ALL TIME</small><strong>{time(summary.recent.reduce((t,r)=>t+r.seconds,0))}</strong>
      <p>{p.games.length} games in your library</p>{top && <p>Most played<br/><b>{top.game.name} · {time(top.seconds)}</b></p>}</div>
    </section>
    <Recap games={p.games}/>
    {error && <p>Showing the last available readings.</p>}
    <h2>{recent.length?"Continue playing":"Your library"}</h2>
    {!p.games.length && <p>Open Library to add a game or refresh installed games.</p>}
    {(recent.length?recent.slice(0,4).map(r=>r.game):p.games.slice(0,3)).map(g=>
      <div className="game-row" key={g.id}><GameCover game={g} revision={p.revision}/>
      <button className="row-title" onClick={()=>p.open(g)}>{g.name}<small>{g.source}</small></button>
      <button disabled={p.disabled} className="play" onClick={()=>p.play(g)}>▶ Play</button></div>)}
    {selected && <><div className="toolbar"><h2>Performance report</h2>
      <select aria-label="Report game" value={selected.id} onChange={e=>setReport(e.target.value)}>{recent.map(r=><option value={r.id} key={r.id}>{r.game.name}</option>)}</select></div>
      <Activity key={selected.id} id={selected.id}/></>}
  </>;
}

type Measure={bytes:number;skipped:number};
export function Storage({games,manage}:{games:Game[];manage:(g:Game)=>void}){
  const [results,setResults]=useState<Record<string,Measure|null>>({});
  const [round,setRound]=useState(0);
  const groups=new Map<string,Game[]>();
  for(const g of games){
    const key=g.folder.replaceAll("/","\\").replace(/\\+$/,"").toLowerCase();
    groups.set(key,[...(groups.get(key)??[]),g]);
  }
  const folders=[...groups.keys()];
  const signature=JSON.stringify([...groups].map(([key,list])=>[key,list[0].id]));
  useEffect(()=>{
    let active=true;
    setResults({});
    async function scan(){
      for(const [key,list] of groups){
        const data=await invoke<Measure>("folder_size",{id:list[0].id}).catch(()=>null);
        if(!active)return;
        setResults(old=>({...old,[key]:data}));
      }
    }
    void scan();
    return()=>{active=false};
  },[signature,round]);
  const roots=folders.filter(k=>!folders.some(other=>k.startsWith(other+"\\")));
  const total=roots.reduce((sum,k)=>sum+(results[k]?.bytes??0),0);
  const drives=new Map<string,number>();
  for(const k of roots){
    const drive=k.startsWith("\\\\")?k.split("\\").slice(0,4).join("\\"):k.slice(0,2).toUpperCase();
    if(results[k])drives.set(drive,(drives.get(drive)||0)+results[k]!.bytes);
  }
  const done=folders.filter(k=>k in results).length;
  return <><div className="toolbar"><h2>Game storage</h2><button disabled={done<folders.length} onClick={()=>setRound(n=>n+1)}>Rescan</button></div>
    <section className="power"><h2>{size(total)} across {roots.length} top-level folders</h2>
    <p>{done} of {folders.length} folders checked. Shared and nested folders count once. Folder sizes include other files in the same location.</p>
    {[...drives].map(([drive,used])=><div key={drive}><div className="nx-row"><b>{drive}</b><span>{size(used)} · {total?Math.round(used/total*100):0}% of measured files</span></div><progress max={Math.max(total,1)} value={used}/></div>)}
    {roots.some(k=>k in results && (!results[k]||results[k]?.skipped)) && <p>Partial total. Some files or folders were inaccessible or linked.</p>}</section>
    {folders.sort((a,b)=>(results[b]?.bytes??0)-(results[a]?.bytes??0)).map(key=>{
      const list=groups.get(key)!;
      const data=results[key];
      return <section className="power" key={key}><div className="toolbar"><b>{list.map(g=>g.name).join(", ")}</b>
        <strong>{data?size(data.bytes)+(data.skipped?" · partial":""):key in results?"Unavailable":"Checking…"}</strong></div>
        <p className="scan-path">{list[0].folder}</p>
        <progress aria-label="Share of measured storage" max={Math.max(1,total)} value={data?.bytes??0}/>
        {list.map(g=><button key={g.id} onClick={()=>manage(g)}>Manage {g.name}</button>)}
      </section>;
    })}</>;
}
