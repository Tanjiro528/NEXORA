import {invoke} from "@tauri-apps/api/core";
import {useEffect,useState} from "react";

type History={plan:null|{folder:string;auto:boolean};rows:{stamp:number;files:number;source:string}[]};
type Props={id:string;busy:boolean;run:(label:string,fn:()=>Promise<string>)=>Promise<void>};
export default function SaveBackups({id,busy,run}:Props){
  const [data,setData]=useState<History>();
  const [error,setError]=useState(false);
  const [note,setNote]=useState("");
  const read=()=>invoke<History>("save_history",{id});
  useEffect(()=>{
    let active=true;
    read().then(d=>{if(active)setData(d)}).catch(()=>{if(active)setError(true)});
    return ()=>{active=false};
  },[id]);
  function action(action:string,version?:number){
    setNote("");
    void run("Working on save files",async()=>{
      try{
        const message=await invoke<string>("save_action",{id,action,version});
        setData(await read());setError(false);setNote(message);
      }catch(e){setNote(String(e))}
      return "";
    });
  }
  return <section className="save-center">
    <h3>Save backups</h3>
    <p>Close the game and select its save folder. NEXORA keeps verified copies on this PC. Each changed version uses additional disk space.</p>
    {error&&<p>Backup history unavailable.</p>}
    {data?.plan&&<p className="save-location">{data.plan.folder}</p>}
    <button disabled={busy} onClick={()=>action("choose")}>{data?.plan?"Change folder & back up…":"Choose folder & back up…"}</button>
    {data?.plan&&<>
      <button disabled={busy} onClick={()=>action("backup")}>Back up now</button>
      <label><input type="checkbox" disabled={busy} checked={data.plan.auto} onChange={e=>action(e.target.checked?"on":"off")}/> Back up before each launch</label>
      <p>Launch pauses if verification fails. Changing the folder turns this off.</p>
    </>}
    {note&&<p role="status" className="save-location">{note}</p>}
    {!!data?.rows.length&&<details>
      <summary>Backup history ({data.rows.length})</summary>
      <p>Restore creates a separate folder. To use those saves, close the game and copy the restored files into its save folder.</p>
      {data.rows.map(r=><div className="save-row" key={r.stamp}><div>{new Date(r.stamp).toLocaleString()} · {r.files} {r.files===1?"file":"files"}<small>{r.source}</small></div>
        <button disabled={busy} onClick={()=>action("restore",r.stamp)}>Restore copy…</button></div>)}
    </details>}
  </section>
}
