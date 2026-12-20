import "./library.css";
import {useState} from "react";

import Activity from "./Activity";
import {GamePage} from "./GamePage";
import type {Game} from "./GameSettings";

type Props={games:Game[];disabled:boolean;revision:number;refresh:()=>void;add:()=>void;launch:(g:Game)=>void;scan:(g:Game)=>void;settings:(g:Game)=>void};
export default function Library(p:Props){
  const [query,setQuery]=useState("");
  const [provider,setProvider]=useState("All");
  const [selected,setSelected]=useState(()=>localStorage.getItem("library.selection")||"");
  
  const filtered=p.games.filter(g=>(provider==="All"||provider===g.source)&&g.name.toLowerCase().includes(query.toLowerCase()));
  const game=filtered.find(g=>g.id===selected)??filtered[0];
  function select(id:string){setSelected(id);localStorage.setItem("library.selection",id)}
  return <div className="library-layout"><aside className="library-rail"><div className="rail-heading"><h2>Library</h2><small>{p.games.length}</small></div>
    <input aria-label="Search games" type="search" placeholder="Search your games" value={query} onChange={e=>setQuery(e.target.value)}/>
    <select aria-label="Filter by launcher" value={provider} onChange={e=>setProvider(e.target.value)}><option value="All">All launchers</option>{["Steam","Epic","GOG","Rockstar","Ubisoft","Manual"].map(v=><option key={v}>{v}</option>)}</select>
    <div className="title-list">{filtered.map(g=><button key={g.id} aria-current={game?.id===g.id?"true":undefined} onClick={()=>select(g.id)}>{g.name}<small>{g.source}</small></button>)}
    {!filtered.length && <p>{p.games.length?"No matching games.":"Your library is empty."}</p>}</div>
    <div className="rail-tools"><button disabled={p.disabled} onClick={p.add}>＋ Add game</button><button disabled={p.disabled} onClick={p.refresh}>Refresh games</button></div>
    </aside><div className="library-detail">
    {game?<><GamePage key={game.id} game={game} revision={p.revision} actions={<div className="game-actions"><button disabled={p.disabled} className="play" onClick={()=>p.launch(game)}>▶ Play</button><button disabled={p.disabled} onClick={()=>p.scan(game)}>Security scan</button><button disabled={p.disabled} onClick={()=>p.settings(game)}>Settings</button></div>
    }/><Activity key={"stats-"+game.id} id={game.id}/><details className="install-info"><summary>Installation folder</summary><p>{game.folder}</p></details></>:<div className="blank"><h2>{p.games.length?"No games match your search":"Build your library"}</h2><p>{p.games.length?"Choose another launcher or clear the search.":"Refresh to find installed games, or add a game executable."}</p></div>}
    </div></div>
}

