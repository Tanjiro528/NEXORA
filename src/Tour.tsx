import {useEffect, useRef, useState} from "react";

const steps = [
  {title:"Build your library", controls:[
    ["＋ Add game","Pick a trusted .exe, .bat or .cmd file on your PC."],
    ["Refresh games","Find installed store games and check for missing files. Reconnect an offline drive and refresh to see its games again."],
    ["Search and filter","Search by title or launcher. Star favourites and set Backlog or Completed beneath Play."]
  ]},
  {title:"Choose a game", controls:[
    ["Library view","Choose Desktop or Console anytime in System → Appearance. In Console, select Details for scans, stats and settings."],
    ["Fullscreen","Press F5 to toggle fullscreen without leaving your current page. Escape returns to windowed mode."],
    ["Play","Start the selected game. Keep NEXORA open to record playtime."],
    ["Security scan","Compare files with the previous scan. Optional VirusTotal checks use file hashes."],
    ["Settings","Change artwork, choose a save folder, enable pre-launch backups or restore a copy."]
  ]},
  {title:"Review your sessions", controls:[
    ["Dashboard","Review monthly recaps and 7 or 30 days of playtime. Select a recent game to open its page."],
    ["Performance report","Compare two sessions. Alt + N shows the overlay while playing."],
    ["Storage","Review folder sizes. Manage opens the selected game’s settings."]
  ]},
  {title:"Set up your system", controls:[
    ["System","Adjust appearance and alerts. Under Background apps, select apps to close before play or keep on your whitelist."],
    ["Power profile","Switch to High performance when supported. Restore your previous plan after playing."],
    ["Lightweight mode","Pause hardware sampling while keeping playtime tracking active."],
    ["Software updates","Check a configured release source for a verified installer."]
  ]}
];

export default function Tour({close}:{close:()=>void}){
  const panel=useRef<HTMLDialogElement>(null);
  const [index,setIndex]=useState(0);
  const step=steps[index];
  useEffect(()=>{panel.current?.showModal()},[]);
  return <dialog ref={panel} className="scan-panel tour" aria-labelledby="tour-title"
    onCancel={e=>{e.preventDefault();close()}}>
    <div className="tour-top"><span>Welcome to NEXORA</span><span>{index+1} / {steps.length}</span></div>
    <div aria-live="polite">
      <h2 id="tour-title">{step.title}</h2>
      <dl>{step.controls.map(([label,detail])=><div key={label}><dt>{label}</dt><dd>{detail}</dd></div>)}</dl>
    </div>
    <footer>
      {index>0 && <button onClick={()=>setIndex(index-1)}>Back</button>}
      <button className={index===steps.length-1?"primary":""} onClick={close}>Got it</button>
      {index<steps.length-1 && <button className="primary" onClick={()=>setIndex(index+1)}>Next</button>}
    </footer>
  </dialog>
}
