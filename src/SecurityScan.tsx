import { useEffect, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";

type Game = {id: string; name: string; source: string; folder: string};
type Counts = {read: number; bytes: number; skipped: number; local: number; reviewed: number; unknown: number; flagged: number};
type Update = {phase: string; path: string; detail: string; counts: Counts};
type Log={at:number;phase:string;counts:Counts;online:boolean;folder:string;integrity?:{baseline:boolean;total:number;changes:string[]}};
const initial: Counts = {read:0, bytes:0, skipped:0, local:0, reviewed:0, unknown:0, flagged:0};
const messages: Record<string,string> = {
  reading:"Reading game files", reports:"Checking VirusTotal reports", finished:"Scan finished", partial:"Scan finished with incomplete coverage", stopped:"Scan stopped",
};
export default function SecurityScan({game,close}:{game:Game;close:()=>void}) {
  const [running,setRunning]=useState(false);
  const [log,setLog]=useState<Log[]>([]);
  const [failed,setFailed]=useState(false);
  useEffect(()=>{if(!running)void invoke<Log[]>("scan_log",{id:game.id}).then(v=>{setLog(v||[]);setFailed(false)}).catch(()=>setFailed(true))},[game.id,running]);
  const [online,setOnline]=useState(true);
  const [key,setKey]=useState("");
  const [choose,setChoose]=useState(false);

  const [stopping,setStopping]=useState(false);
  const [phase,setPhase]=useState("");
  const [path,setPath]=useState("");
  const [note,setNote]=useState("");
  const [counts,setCounts]=useState(initial);
  const [issues,setIssues]=useState<Update[]>([]);
  const [page,setPage]=useState(0);
  const panel=useRef<HTMLDialogElement>(null);
  useEffect(()=>{panel.current?.showModal()},[]);
  async function start() {
    const events=new Channel<Update>();
    setRunning(true); setStopping(false); setCounts(initial); setIssues([]); setPage(0);
    setNote(""); setPhase(""); setPath("");
    events.onmessage=(event)=>{
      setCounts(event.counts);
      if (["skipped","flagged","indicator"].includes(event.phase)) {
        setIssues(previous=>[...previous,event]);
      } else {
        setPhase(event.phase); setPath(event.path); setNote(event.detail);
      }
    };
    try { await invoke("scan",{id:game.id,key:online?key.trim():"",chooseFolder:choose,events}); }
    catch(e) {
      const message=String(e);
      setNote(/^(Game could|Folder selection|Choose |That folder|The selected|The game folder|Cannot read|Another scan|The scan was)/.test(message)?message:"The scan could not finish. Check folder access and try again.");
    } finally { setRunning(false); }
  }
  async function stop(){
    setStopping(true);
    try {await invoke("stop_scan")} catch {setStopping(false);setNote("Could not stop the scan. Try again.")}
  }
  return <dialog ref={panel} className="scan-panel" aria-labelledby="scan-title" onCancel={e=>{e.preventDefault();if(!running)close()}}>
    <h2 id="scan-title">Security scan</h2><h3>{game.name}</h3><p className="scan-path">{game.folder}</p>
    <fieldset disabled={running}><legend>Scan mode</legend>
      <label><input type="radio" checked={online} onChange={()=>{setOnline(true);setPhase("");setIssues([])}}/> VirusTotal reports + local checks</label>
      <label><input type="radio" checked={!online} onChange={()=>{setOnline(false);setPhase("");setIssues([])}}/> Local indicators only</label>
      {online && <><label>VirusTotal API key<input type="password" autoComplete="off" spellCheck={false} value={key} onChange={e=>setKey(e.target.value)}/></label>
      <p>Starting sends SHA-256 fingerprints to VirusTotal. File contents and paths stay on this PC. The key is held for this dialog only.</p></>}
      {game.source==="Manual" && <label><input type="checkbox" checked={choose} onChange={e=>setChoose(e.target.checked)}/> Choose the game installation folder before scanning</label>}
    </fieldset>
    <p>Every readable regular file in the folder and its subfolders is read in full. Local checks flag disguised filenames and executable headers. Online checks use existing whole-file reports. Archives are checked as files.</p>
    <div role="status"><strong>{stopping && running?"Stopping scan…":messages[phase] || ""}</strong>
    {phase && <><p>{counts.read.toLocaleString()} files read · {(counts.bytes/1048576).toLocaleString(undefined,{maximumFractionDigits:1})} MiB read · {counts.skipped} skipped entries</p>
    {running && path && <p className="scan-path">{path}</p>}
    <p>{counts.local} local indicators{online && <> · {counts.flagged} files flagged by engines · {counts.reviewed} files with usable reports · {counts.unknown} files unknown to VirusTotal · {Math.max(0,counts.read-counts.reviewed-counts.unknown)} files awaiting reports</>}</p></>}
    {note && <p>{note}</p>}</div>
    {issues.length>0 && <><h3>Findings and skipped entries</h3><ul>{issues.slice(page*15,page*15+15).map((i,n)=><li key={n}><div><strong>{i.phase==="flagged"?"Engine detection":i.phase==="indicator"?"Suspicious indicator":"Skipped"}</strong><p className="scan-path">{i.path}</p><p>{i.detail}</p></div></li>)}</ul>
    {issues.length>15 && <div><button disabled={!page} onClick={()=>setPage(page-1)}>Previous</button> {page+1} / {Math.ceil(issues.length/15)} <button disabled={(page+1)*15>=issues.length} onClick={()=>setPage(page+1)}>Next</button></div>}</>}
    {failed&&<p>Scan history unavailable.</p>}
    {!running&&<details key={log[0]?.at} open={!!log[0]?.integrity?.total}>
      <summary>Scan history and file changes ({log.length})</summary>
      <p>Complete folder reads are compared with the previous complete read. Updates and mods can also change files. This check runs during scans.</p>
      {log.map((item,i)=><section className="nx-log" key={i}>
        <b>{new Date(item.at*1000).toLocaleString()} · {item.online?"VirusTotal + local":"Local"}</b>
        <small>{item.folder}</small><p>{messages[item.phase]} · {item.counts.read} read · {item.counts.skipped} skipped · {item.counts.flagged} flagged · {item.counts.local} local indicators</p>
        {item.integrity?item.integrity.baseline?"Initial file inventory recorded.":<><strong>{item.integrity.total} file changes</strong>{item.integrity.changes.map((c,n)=><small key={n}>{c}</small>)}{item.integrity.total>100&&<p>Showing the first 100.</p>}</>:"No comparison available."}
      </section>)}
    </details>}
    <footer>{running?<button disabled={stopping || !phase} onClick={()=>void stop()}>Stop scan</button>:<><button onClick={close}>Close</button><button className="primary" disabled={online && !key.trim()} onClick={()=>void start()}>Start scan</button></>}</footer>
  </dialog>
}

