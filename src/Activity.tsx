import {useEffect,useState} from "react";
import {invoke} from "@tauri-apps/api/core";

type Point={at:number;metrics:Record<string,number|null>};
type History={total:number;days:{date:string;seconds:number}[];sessions:{id:number;start:number;seconds:number}[];samples:Point[]};
const metrics=[
  ["cpu","CPU utilization","%"],["cpuTemp","CPU temperature","°C"],["cpuPower","CPU package power","W"],
  ["gpu","GPU utilization","%"],["gpuTemp","GPU temperature","°C"],["gpuPower","GPU board power","W"],
  ["ram","RAM utilization","%"],["vram","GPU memory utilization","%"],
  ["ramTemp","Memory sensor temperature","°C"],["ramPower","Memory sensor power","W"],
  ["driveLoad","Game drive utilization","%"],["driveTemp","Game drive temperature","°C"]
];
function Highlights({points}:{points:Point[]}){
  const values=metrics.filter(([key])=>["cpuTemp","gpuTemp","gpu","ram","gpuPower"].includes(key))
    .flatMap(([key,label,unit])=>{
      const data=trend(points,key);
      return data?[{label,unit,peak:data.high}]:[];
    });
  return <div className="peaks">{values.map(v=><div key={v.label}><small>Peak {v.label}</small><b>{v.peak.toFixed(1)} {v.unit}</b></div>)}</div>
}
function duration(s:number){return s<60?s+"s":s<3600?Math.floor(s/60)+"m":Math.floor(s/3600)+"h "+Math.floor(s%3600/60)+"m"}
function trend(points:Point[],key:string){
  const values=points.map(p=>p.metrics[key]).filter((v):v is number=>typeof v==="number" && Number.isFinite(v));
  if(!values.length)return null;
  const low=values.reduce((a,b)=>Math.min(a,b)),high=values.reduce((a,b)=>Math.max(a,b));
  const first=points[0].at,last=points[points.length-1].at;
  let move=true;let path="";
  for(const p of points){
    const v=p.metrics[key];if(typeof v!=="number"){move=true;continue}
    const x=1+(p.at-first)/Math.max(1,last-first)*98;
    const y=high===low?12:22-(v-low)/(high-low)*20;
    path+=(move?" M":" L")+x.toFixed(1)+" "+y.toFixed(1);if(move)path+=" l0.1 0";move=false;
  }
  return {avg:values.reduce((a,b)=>a+b,0)/values.length,high,path};
}
export default function Activity({id}:{id:string}){
 const [history,setHistory]=useState<History|null>(null);
 const [selected,setSelected]=useState<number|null>(null);
 const [failure,setFailure]=useState(false);
 useEffect(()=>{let active=true;let timer:ReturnType<typeof setTimeout>;
   async function load(){try{const data=await invoke<History>("activity",{id,session:selected});if(active){setHistory(data);setFailure(false)}}catch{if(active)setFailure(true)}
    if(active)timer=setTimeout(load,15000)}
   void load();return()=>{active=false;clearTimeout(timer)};
 },[id,selected]);
 const max=Math.max(1,...(history?.days.map(d=>d.seconds)??[]));
 return <section className="fit"><div className="fit-heading"><h2>Playtime</h2><strong>{history?duration(history.total):"—"}</strong></div>
 {failure && <p>History unavailable. Retrying…</p>}
 {history && <><div className="week-chart" aria-label="Playtime in the last seven days">{history.days.map(d=><div key={d.date} title={d.date+" · "+duration(d.seconds)}><span>{duration(d.seconds)}</span><div className="bar-track"><i style={{height:100*d.seconds/max+"%"}}/></div><small>{new Date(d.date+"T12:00:00").toLocaleDateString(undefined,{weekday:"short"})}</small></div>)}</div>
 <small>Last 7 days · Recorded while NEXORA is open after launching the game.</small>
 <hr/><div className="fit-heading"><h2>Session statistics</h2>{history.sessions.length>0 && <select aria-label="Recorded session" value={selected??""} onChange={e=>{setHistory(null);setSelected(e.target.value?Number(e.target.value):null)}}><option value="">Latest session</option>{history.sessions.map(s=><option key={s.id} value={s.id}>{new Date(s.start*1000).toLocaleString()} · {duration(s.seconds)}</option>)}</select>}</div>
 {!history.sessions.length?<p>No session recorded yet.</p>:<><p>Whole-system readings during play · sampled about every 12 seconds</p><Highlights points={history.samples}/><div className="fit-scroll"><table><thead><tr><th>Component sensor</th><th>Average</th><th>Peak</th><th>Trend</th></tr></thead><tbody>{metrics.map(([key,label,unit])=>{
 const data=trend(history.samples,key);return <tr key={key}><th>{label}</th>{data?<><td>{data.avg.toFixed(1)} {unit}</td><td>{data.high.toFixed(1)} {unit}</td><td><svg viewBox="0 0 100 24" className="spark" role="img" aria-label={label+" over this session"}><path d={data.path} fill="none" stroke="currentColor" strokeWidth="2"/></svg></td></>:<td colSpan={3}>Data unavailable</td>}</tr>})}</tbody></table></div></>}
 </>}</section>
}

