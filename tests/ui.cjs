const {chromium}=require("playwright");
const assert=require("node:assert/strict"),path=require("node:path");
(async()=>{
 const browser=await chromium.launch({channel:'msedge',headless:true});
 try{
 const page=await browser.newPage({viewport:{width:1100,height:750}});
 const errors=[];page.on('pageerror',e=>errors.push(e.message));
 page.setDefaultTimeout(5000);
 await page.route('http://localhost/**',route=>{
 const name=new URL(route.request().url()).pathname;
 return route.fulfill({path:path.join(process.cwd(),'dist',name==='/'?'index.html':name)});
 });
 await page.addInitScript(()=>{
 window.isTauri=true;
 const game={id:'Manual/test',name:'Orbit Test',folder:'C:\\Games\\Orbit',source:'Manual'};
 window.calls=[];window.pad=-1;
 Object.defineProperty(navigator,"getGamepads",{value:()=>[{connected:true,mapping:"standard",axes:[0,0],buttons:Array.from({length:16},(_,i)=>({pressed:i===window.pad}))}]});
 window.__TAURI_INTERNALS__={invoke:async(name,params)=>{
 window.calls.push([name,params]);
 switch(name){
 case 'first_visit':{
   const first=localStorage.getItem("newFixture")==="yes";
   localStorage.removeItem("newFixture");return first;
 }
 case 'library':return [game,{...game,id:"Steam/22",folder:"D:\\Games\\Echo",source:"Steam",name:"Echo Test"}];
 case 'discover':return [];
 case 'activity':return {total:1111,days:[],sessions:[{id:2,start:1800005000,seconds:600},{id:1,start:1800000000,seconds:511}],samples:Array.from({length:6},(_,i)=>({at:i,metrics:{cpu:22,gpu:params.session===1?88:96}}))};
 case 'dashboard':return {recent:[],days:[]};
 case 'monitor':return {cpu:null,gpu:null,ram:null,cards:[{adapter:'Test Radeon',source:'AMD ADLX',gpu:23,used:100,total:512},{adapter:'Test GeForce',source:'NVIDIA NVML',gpu:80,used:500,total:1024}]};
 case 'recap':return [{id:game.id,seconds:3600,sessions:1}];
 case 'folder_size':return {bytes:500000,skipped:0};
 case 'live_read':return {hotkey:true,sample:{frameStatus:"denied",name:"Orbit Test",id:game.id,start:Math.floor(Date.now()/1000)-65,at:Math.floor(Date.now()/1000),metrics:{fps:window.noFps?null:144,gpu:96,gpuTemp:89,cpu:51,cpuTemp:74,ram:72}}};
 case 'save_history':return {plan:{folder:"C:\\Test",auto:false},rows:[]};
 case 'scan_log':return [{at:1800000060,phase:"finished",counts:{read:5,skipped:0,local:0,flagged:0},integrity:{total:1,changes:["Changed · test"]}}];
 case 'cleanup_plan':return {rules:JSON.parse(localStorage.rules||'{"mode":"off","close":[],"keep":[]}'),available:4294967296,
  labels:{chrome:'Google Chrome',spotify:'Spotify',slack:'Slack'},
  apps:[...(window.newApp?[{key:"new.app",token:"8:8:8",bytes:20480}]:[]),{key:'chrome',token:'1:2:3',bytes:260000000},{key:'spotify',token:'3:4:5',bytes:130000000},{key:'slack',token:'7:8:9',bytes:90000000}]};
 case 'cleanup_save':localStorage.rules=JSON.stringify(params.rules);return params.rules;
 case 'launch':return "";
 case 'profile':return false;
 default:return null
 }}};
 });
 const btn=name=>page.getByRole('button',{name,exact:true});
 const click=async name=>btn(name).click();
 const see=async text=>page.getByText(text).first().waitFor();
 const capture=async name=>{if(process.env.NEXORA_TEST_OUTPUT)await page.screenshot({omitBackground:true,path:path.join(process.env.NEXORA_TEST_OUTPUT,name+'.png')})};
 await page.goto('http://localhost/');
 await page.locator(".title-list button").first().waitFor();
 await page.locator('.organize button').click();await page.locator('.organize select').selectOption("Completed");
 await page.reload();await page.locator('.organize select').waitFor();
 assert.equal(await page.locator('.organize select').inputValue(),"Completed");
 assert.equal(await page.locator('.organize button').getAttribute("aria-pressed"),"true");
 await see("Possible GPU limit");
 await page.getByText("Compare session averages").click();await see("8.0 pp");
 await click('Settings');await page.getByText("Cloud folder sync").click();await click("Choose sync folder and copy…");
 assert(await page.evaluate(()=>window.calls.some(([name,args])=>name==="save_action"&&args.action==="sync")));
 await click("Choose banner");await click("Close");
 await click('Security scan');await see("Changed · test");await click("Close");
 await click('Dashboard');await see("1h 0m played");await click('Storage');await see("50% of measured");
 await click('System');await see("Test Radeon");await see("Test GeForce");await see("Enable FPS for this game");
 const automatic=page.getByLabel("Start the FPS overlay automatically for every game");
 assert(await automatic.isChecked());
 await page.waitForFunction(()=>window.calls.some(([cmd,p])=>cmd==="auto_overlay"&&p.enabled));
 await automatic.uncheck();
 await page.waitForFunction(()=>window.calls.some(([cmd,p])=>cmd==="auto_overlay"&&!p.enabled));
 await automatic.check();await click("Violet");await page.getByLabel("Overlay position").selectOption("bl");await page.waitForFunction(()=>localStorage["nx.corner"]==="bl");await page.getByLabel('Show overlay when').check();
 await see("Temperature alert");
 assert.equal(await page.getByText(/discord|steam friends|big picture/i).count(),0);
 await page.keyboard.press("F5");await see("Exit fullscreen · F5");
 assert(await btn("Violet").isVisible());
 await page.keyboard.press("F5");await see("Fullscreen · F5");
 assert.deepEqual(await page.evaluate(()=>window.calls.filter(x=>x[0]==="fullscreen").map(x=>x[1].enabled)),[true,false]);
 await click('Library');
 await click("Fullscreen · F5");await see("Exit fullscreen · F5");
 await page.waitForFunction(()=>document.hasFocus());
 await page.evaluate(()=>new Promise(resolve=>setTimeout(resolve,150)));
 await page.waitForTimeout(300);await page.evaluate(()=>{window.pad=15});
 await page.locator("h1",{hasText:"Echo Test"}).waitFor();await page.evaluate(()=>{window.pad=-1});
 await page.keyboard.press("Escape");await see("Fullscreen · F5");
 assert.equal(await page.locator("h1").innerText(),"Echo Test");
 assert(await page.evaluate(()=>!window.calls.some(([n])=>["presence","friends","pending_updates"].includes(n))));
 await page.setViewportSize({width:760,height:560});await page.locator(".title-list").waitFor();await capture("small101");
 assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
 // An existing installation went straight to Desktop. Now simulate a new profile.
 await page.evaluate(()=>{localStorage.clear();localStorage.newFixture="yes"});
 await page.reload();await see("Choose your library view");
 assert.equal(await page.locator("dialog[open]").count(),0);
 await capture("first102");
 await click("Console");await click("Got it");
 await page.reload();await page.locator(".cinema-grid").waitFor();
 assert.equal(await page.getByText("Choose your library view").count(),0);
 assert.equal(await page.locator("dialog[open]").count(),0);
 await page.keyboard.press("ArrowRight");
 await see("Play Echo Test");
 await page.keyboard.press("F5");await see("Exit fullscreen · F5");
 await capture("console102-small");
 assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
 await page.keyboard.press("Escape");await see("Fullscreen · F5");
 await page.setViewportSize({width:1100,height:750});
 await capture("console102");
 await page.keyboard.press("ArrowLeft");await see("Play Orbit Test");
 await page.keyboard.press("Enter");
 assert(await page.evaluate(()=>window.calls.some(([name,p])=>name==="launch"&&p.id==="Manual/test")));
 await page.waitForFunction(()=>document.hasFocus() && !document.querySelector("dialog[open]"));await page.waitForTimeout(300);await page.evaluate(()=>{window.pad=15});await see("Play Echo Test");
 await page.evaluate(()=>{window.pad=-1});
 await click("Details");await page.locator("h1",{hasText:"Echo Test"}).waitFor();
 await click("← Back to Console");await see("Play Echo Test");
 await page.getByRole("searchbox").fill("No match");await click("Show all games");
 await click("System");await btn("Desktop").scrollIntoViewIfNeeded();await capture("appearance102");await click("Desktop");
 await click("Library");await page.locator(".title-list").waitFor();
 await page.reload();await page.locator(".title-list").waitFor();
 await click("System");await click("Console");await click("Library");await page.locator(".cinema-grid").waitFor();
 await page.reload();await page.locator(".cinema-grid").waitFor();
 await page.evaluate(()=>{localStorage.clear();localStorage.newFixture="yes"});
 await page.reload();await click("Desktop");await click("Got it");
 await page.reload();await page.locator(".title-list").waitFor();
 assert.equal(await page.locator("dialog[open]").count(),0);
 await page.setViewportSize({width:1100,height:780});
 await click("System");
 const mode=page.getByLabel("Before launching a game");
 await mode.selectOption("review");
 await page.getByLabel("Google Chrome rule").selectOption("close");
 await page.getByLabel("Google Chrome rule").selectOption("keep");
 await page.getByLabel("Spotify rule").selectOption("close");
 await page.getByLabel("Slack rule").selectOption("close");
 await page.getByRole("region",{name:"Background apps"}).scrollIntoViewIfNeeded();
 await capture("cleanup103");
 await page.reload();await click("System");await mode.waitFor();
 assert.equal(await mode.inputValue(),"review");
 assert.equal(await page.getByLabel("Google Chrome rule").inputValue(),"keep");
 await click("Library");await click("▶ Play");
 const modal=page.getByRole("dialog");
 await modal.waitFor();
 assert.equal(await modal.getByText("Google Chrome").count(),0);
 await capture("review103");
 await click("Cancel");
 assert.equal(await page.evaluate(()=>window.calls.filter(([n])=>n==="launch").length),0);
 await click("▶ Play");await click("Play without closing");
 const launches=()=>page.evaluate(()=>window.calls.filter(([n])=>n==="launch").map(x=>x[1].cleanup));
 assert.deepEqual(await launches(),[null]);
 await click("▶ Play");await modal.getByRole("checkbox",{name:/Slack/}).uncheck();await click("Close selected & play");
 assert.deepEqual((await launches())[1].items.map(a=>a.key),["spotify"]);
 await click("System");await mode.selectOption("auto");await click("Library");await click("▶ Play");
 await page.waitForFunction(()=>window.calls.filter(([n])=>n==="launch").length===3);
 assert.deepEqual((await launches())[2].items.map(a=>a.key),["spotify","slack"]);
 assert.equal(await modal.count(),0);
 await click("System");await mode.selectOption("all");
 assert.equal(await page.getByLabel("Google Chrome rule").inputValue(),"keep");
 await page.evaluate(()=>{window.newApp=true});
 await click("Library");await click("▶ Play");
 await page.waitForFunction(()=>window.calls.filter(([n])=>n==="launch").length===4);
 assert.equal((await launches())[3].mode,"all");
 assert.deepEqual((await launches())[3].items.map(a=>a.key),["new.app","spotify","slack"]);
 await page.goto("http://localhost/#hud");await page.reload();await page.setViewportSize({width:640,height:30});await page.locator(".hud").waitFor();await see("89°C");await see("144");await page.getByText(/0:01:0/).waitFor();await capture("hud101");
 const check=await page.evaluate(()=>({
 transparent:["html","body","#root",".hud"].every(selector=>getComputedStyle(document.querySelector(selector)).backgroundColor==="rgba(0, 0, 0, 0)"),
 fits:document.querySelector(".hud").scrollWidth<=innerWidth && document.querySelector(".hud").scrollHeight<=innerHeight,
 rows:new Set([...document.querySelectorAll(".hud span")].map(x=>x.getBoundingClientRect().top)).size,
 input:getComputedStyle(document.querySelector(".hud")).pointerEvents}));
 assert.deepEqual(check,{transparent:true,fits:true,rows:1,input:"none"});
 assert.deepEqual(errors,[]);
 await page.evaluate(()=>{window.noFps=true});await see("Locked");
 assert.equal(await page.getByText("144",{exact:true}).count(),0);
 console.log("PASS — cleanup review, cancel, skip, whitelist persistence, auto mode, first-run layout choice, returning profile, persisted appearance, console grid and details, collections, session comparison, backup controls, banner, scan log, monthly totals, disk shares, alerts, controller, F5, Escape, fullscreen, keyboard, small window and transparent single-row HUD");
 }catch(e){console.error(e);process.exitCode=1}finally{await browser.close()}
})();
