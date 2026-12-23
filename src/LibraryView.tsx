import {useEffect,useRef,useState} from "react";
import {GameCover,type Game} from "./GameSettings";
import "./views.css";

export type Layout="desktop"|"console";
type ViewProps={layout:Layout;change:(layout:Layout)=>void};

export function ViewChoices({layout,change,first=false}:ViewProps&{first?:boolean}){
  return <div className="view-options" role="group" aria-label="Library view">
    {(["desktop","console"] as const).map(mode=>{
      const active=!first&&mode===layout;
      return <button key={mode} className="view-card" aria-pressed={first?undefined:active}
        aria-label={mode==="desktop"?"Desktop":"Console"} onClick={()=>change(mode)}>
        <span aria-hidden="true" className={"view-preview "+mode}>
          <i/><i/><i/><i/>
        </span>
        <strong>{mode==="desktop"?"Desktop":"Console"}<span aria-hidden="true">{active?"✓":first?"→":""}</span></strong>
        <small>{mode==="desktop"?"A compact list with game details and stats.":"Large covers with controller navigation."}</small>
      </button>
    })}
  </div>
}

export function WelcomeView(props:ViewProps){
  return <div className="choose-layout">
    <section aria-labelledby="layout-title">
      <div className="brand"><i aria-hidden="true"/>NEXORA</div>
      <h1 id="layout-title">Choose your library view</h1>
      <p>Pick a layout to get started. Both use the same games and play history.</p>
      <ViewChoices {...props} first/>
      <p>Change this anytime in <b>System → Appearance</b>. Press <kbd>F5</kbd> for fullscreen in either view.</p>
    </section>
  </div>
}

type ConsoleProps={
  games:Game[];selected:Game|undefined;select:(id:string)=>void;disabled:boolean;
  play:(game:Game)=>void;revision:number;open:()=>void;exit:()=>void;
  tools:React.ReactNode;empty:React.ReactNode;
};
export function ConsoleView({games,selected,select,disabled,play,revision,open,exit,tools,empty}:ConsoleProps){
  const grid=useRef<HTMLDivElement>(null);
  const index=selected?games.indexOf(selected):-1;
  const [pad,setPad]=useState(false);
  const held=useRef("wait");
  useEffect(()=>{
    const el=grid.current?.children[index] as HTMLElement|undefined;
    if(el&&grid.current){
      const container=grid.current;
      const offset=el.offsetTop-container.scrollTop;
      if(offset<8)container.scrollTop=el.offsetTop-10;
      else if(offset+el.offsetHeight>container.clientHeight-8)
        container.scrollTop=el.offsetTop+el.offsetHeight-container.clientHeight+10;
    }
  },[index,selected?.id]);
  useEffect(()=>{
    function move(action:string){
      if(action==="back"){exit();return}
      if(!selected||!grid.current)return;
      if(action==="play"){if(!disabled)play(selected);return}
      if(action==="details"){open();return}
      const columns=getComputedStyle(grid.current).gridTemplateColumns.split(" ").length;
      const delta=({ArrowLeft:-1,ArrowRight:1,ArrowUp:-columns,ArrowDown:columns} as Record<string,number>)[action];
      if(delta){
        const target=Math.max(0,Math.min(games.length-1,index+delta));
        if(target!==index){
          select(games[target].id);
          (grid.current.children[target] as HTMLElement).focus({preventScroll:true});
        }
      }
    }
    const key=(e:KeyboardEvent)=>{
      if(document.querySelector("dialog[open]")||e.altKey||e.ctrlKey||e.metaKey)return;
      const el=e.target as HTMLElement;
      if(el.closest("input,textarea,select,[contenteditable]"))return;
      if(e.key==="Enter"&&el.closest("button")&&!el.closest(".cinema-grid"))return;
      if(["ArrowLeft","ArrowRight","ArrowUp","ArrowDown","Enter"].includes(e.key)){
        e.preventDefault();
        if(e.key!=="Enter"||!e.repeat)move(e.key==="Enter"?"play":e.key);
      }
    };
    window.addEventListener("keydown",key);
    const timer=setInterval(()=>{
      if(!document.hasFocus()||document.querySelector("dialog[open]")){held.current="wait";return}
      const p=Array.from(navigator.getGamepads?.()||[]).find(p=>p?.connected&&p.mapping==="standard");
      setPad(!!p);
      if(!p){held.current="wait";return}
      const down=(n:number)=>p.buttons[n]?.pressed;
      const x=p.axes[0]||0,y=p.axes[1]||0;
      const action=down(1)?"back":down(0)?"play":down(2)?"details":down(12)||y<-.55?"ArrowUp":down(13)||y>.55?"ArrowDown":down(14)||x<-.55?"ArrowLeft":down(15)||x>.55?"ArrowRight":"";
      if(action&&!held.current)move(action);
      held.current=action;
    },65);
    return()=>{window.removeEventListener("keydown",key);clearInterval(timer)};
  },[games,selected,index,disabled,play,select,exit,open]);
  return <section className="cinema" aria-label="Console library">
    <div className="console-tools"><h2>Library <small>{games.length}</small></h2>{tools}</div>
    {games.length?<div className="cinema-grid" ref={grid}>{games.map(g=>
      <button key={g.id} aria-pressed={g.id===selected?.id} tabIndex={g.id===selected?.id?0:-1}
        onFocus={()=>select(g.id)} onClick={()=>select(g.id)} onDoubleClick={open}>
        <GameCover game={g} revision={revision}/><strong>{g.name}</strong><small>{g.source}</small>
      </button>)}</div>:empty}
    <div className="console-foot">
      <small>{pad?"D-pad · Browse   /   A · Play   /   X · Details":"Arrow keys to browse · Enter to play"}</small>
      {selected&&<><button onClick={open}>Details</button>
      <button className="play" disabled={disabled} onClick={()=>play(selected)}>▶ Play {selected.name}</button></>}
    </div>
  </section>
}
