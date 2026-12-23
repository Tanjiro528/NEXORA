import {useEffect,useRef,useState} from "react";
import SaveBackups from './SaveBackups';
import {invoke} from "@tauri-apps/api/core";

export type Game = {id:string; name:string; source:string; folder:string};
export function GameCover({game,revision}:{game:Game;revision:number}) {
  const [url,setUrl]=useState("");
  useEffect(()=>{
    let active=true;
    invoke<string|null>("artwork",{id:game.id}).then(value=>{if(active)setUrl(value??"")}).catch(()=>{if(active)setUrl("")});
    return ()=>{active=false};
  },[game.id,revision]);
  return url?<img className="game-cover" src={url} alt={game.name+" cover"} onError={()=>setUrl("")}/>:<div aria-hidden="true" className="tile">{game.name.slice(0,1)}</div>;
}

export default function GameSettings({game,close,revision,changed}:{game:Game;close:()=>void;revision:number;changed:()=>void}){
  const panel=useRef<HTMLDialogElement>(null);
  const [busy,setBusy]=useState("");
  const [notice,setNotice]=useState("");
  const [removing,setRemoving]=useState(false);
  const [saved,setSaved]=useState(false);
  const [description,setDescription]=useState(()=>localStorage.getItem("game.description."+game.id)||"");
  const [backup,setBackup]=useState("");
  useEffect(()=>{panel.current?.showModal()},[]);
  async function run(label:string,fn:()=>Promise<string>){
    setBusy(label);setNotice("");
    try{setNotice(await fn())}catch(e){setNotice(String(e))}finally{setBusy("")}
  }
  const canRepair=game.source==="Steam" || game.source==="Epic";
  return <dialog className="scan-panel settings-panel" ref={panel} aria-labelledby="settings-title" onCancel={e=>{e.preventDefault();if(!busy)close()}}>
    <div className="settings-title"><GameCover game={game} revision={revision}/><div><small>{game.source}</small><h2 id="settings-title">{game.name}</h2><p>Game settings</p></div></div>
    <button disabled={!!busy} onClick={()=>void run("Choosing picture",async()=>{const value=await invoke<string|null>("choose_artwork",{id:game.id});if(value)changed();return value?"Picture saved.":""})}>Choose cover</button>
    <button disabled={!!busy} onClick={()=>void run("Choosing banner",async()=>{const value=await invoke<string|null>("choose_artwork",{id:game.id,wide:true});if(value)changed();return value?"Banner saved.":""})}>Choose banner</button>
    <button disabled={!!busy} onClick={()=>void run("Clearing banner",async()=>{await invoke("choose_artwork",{id:game.id,wide:true,clear:true});changed();return "Using default banner."})}>Reset banner</button>
    <section><label>Custom description<textarea rows={3} maxLength={1200} value={description} onChange={e=>setDescription(e.target.value)} placeholder="Add your own description"/></label><button disabled={!!busy} onClick={()=>{localStorage.setItem("game.description."+game.id,description.trim());changed();setNotice("Description saved.")}}>Save description</button></section>
    {game.source==="Manual" && /\.(bat|cmd)$/i.test(game.id) && <section><h3>Playtime and statistics</h3><p>Game windows started by this script are tracked automatically. For a game opened through a separate launcher, you can select its executable here.</p><button disabled={!!busy} onClick={()=>void run("Choosing game executable",async()=>{const path=await invoke<string|null>("choose_batch_game",{id:game.id});return path?"Tracking saved for "+path:""})}>Choose game EXE</button></section>}
    <SaveBackups id={game.id} busy={!!busy} run={run}/>
    {canRepair && <section><h3>Repair game files</h3><p>Use {game.source} to verify installed files and replace missing or damaged files.</p><button disabled={!!busy} onClick={()=>void run("Opening "+game.source,()=>invoke<string>("manage_game",{id:game.id,action:"repair"}))}>Verify with {game.source}</button></section>}
    <section><h3>Uninstall game</h3><p>Use the game’s uninstaller to remove its managed files. Mods, caches and other leftovers can remain.</p>
    {!removing?<button disabled={!!busy} onClick={()=>{setRemoving(true);setNotice("")}}>Uninstall…</button>:<>
    <p>Close the game first. Choose each folder that contains saves to make verified backup copies. Save locations vary by game.</p>
    <button disabled={!!busy} onClick={()=>void run("Backing up saves",async()=>{const value=await invoke<string|null>("backup_saves",{id:game.id});if(value)setBackup(value);return ""})}>Back up save folder…</button>
    {backup && <p className="scan-path">{backup}</p>}
    <label><input type="checkbox" checked={saved} disabled={!!busy} onChange={e=>setSaved(e.target.checked)}/> I have backed up all the saves I want to keep.</label>
    <button disabled={!!busy || !saved} onClick={()=>void run("Opening uninstaller",async()=>{const result=await invoke<string>("manage_game",{id:game.id,action:"uninstall"});setRemoving(false);setSaved(false);return result})}>{game.source==="Steam"?"Continue to Steam uninstall":game.source==="Epic"?"Open Epic Library":"Open Windows Installed apps"}</button>
    </>}</section>
    <p role="status">{busy?busy+"…":notice}</p><footer><button disabled={!!busy} onClick={close}>Close</button></footer>
  </dialog>
}

