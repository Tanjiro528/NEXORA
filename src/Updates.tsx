import {useEffect,useState} from "react";
import {invoke,isTauri} from "@tauri-apps/api/core";

const github="https://github.com/Tanjiro528/NEXORA";
const previous=localStorage.getItem("releaseSource");
const initial=previous===null || /^C:\\Project nexora\\release\\?$/i.test(previous) ? github : previous;
type Release={version:string;newer:boolean};
export default function Updates({visible}:{visible:boolean}){
  const [source,setSource]=useState(initial);
  const [release,setRelease]=useState("");
  const [message,setMessage]=useState("");
  const [pending,setPending]=useState(false);
  async function check(install?:string,location=source){
    setPending(true);
    setMessage(install?"Verifying installer…":"Checking for updates…");
    try{
      const info=await invoke<Release>("update_release",{source:location.trim(),install:install??null});
      localStorage.setItem("releaseSource",location.trim());
      setRelease(info.newer?info.version:"");
      setMessage(install?"Setup opened. Close NEXORA and select Update.":info.newer?"NEXORA "+info.version+" is available.":"You’re up to date.");
    }catch{setRelease("");setMessage("No verified release found. Check your connection or try again later.")}
    finally{setPending(false)}
  }
  useEffect(()=>{
    if(!isTauri())return;
    if(source)void check();

  },[]);
  if(!visible)return release?<button onClick={()=>void check(release)} disabled={pending}>Update to {release}</button>:null;
  return <section className="power"><h2>Software updates</h2>
    <p>NEXORA checks GitHub Releases at startup. Choose an update to download and verify it before opening Setup.</p>
    <button disabled={pending} onClick={()=>{setSource(github);void check(undefined,github)}}>Check GitHub</button>
    <details><summary>Custom update source</summary>
    <input className="feed" aria-label="Update source" placeholder="Release folder or HTTPS URL" value={source} disabled={pending} onChange={e=>{setSource(e.target.value);setRelease("");setMessage("")}}/>
    <button disabled={pending||!source.trim()} onClick={()=>void check()}>Check and save source</button></details>
    {release && <button className="play" disabled={pending} onClick={()=>void check(release)}>Open verified setup</button>}
    <button disabled={pending} onClick={()=>{localStorage.setItem("releaseSource","");setSource("");setRelease("");setMessage("Automatic checks disabled.")}}>Disable checks</button>
    {!source && !message && <p>Automatic checks are off. Choose Check GitHub to enable them.</p>}
    <p role="status">{message}</p></section>
}