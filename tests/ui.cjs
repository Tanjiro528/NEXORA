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
 case 'first_visit':return false;
 case 'library':return [game,{...game,id:"Steam/22",folder:"D:\\Games\\Echo",source:"Steam",name:"Echo Test"}];
 case 'discover':return [];
 case 'activity':return {total:1111,days:[],sessions:[{id:2,start:1800005000,seconds:600},{id:1,start:1800000000,seconds:511}],samples:Array.from({length:6},(_,i)=>({at:i,metrics:{cpu:22,gpu:params.session===1?88:96}}))};
 case 'dashboard':return {recent:[],days:[]};
 case 'monitor':return {cpu:null,gpu:null,ram:null};
 case 'recap':return [{id:game.id,seconds:3600,sessions:1}];
 case 'folder_size':return {bytes:500000,skipped:0};
 case 'live_read':return {hotkey:true,sample:{name:"Orbit Test",id:game.id,start:1800000000,at:1800000060,metrics:{gpu:96,gpuTemp:89}}};
 case 'pending_updates':return ["Steam/22"];
 case 'save_history':return {plan:{folder:"C:\\Test",auto:false},rows:[]};
 case 'scan_log':return [{at:1800000060,phase:"finished",counts:{read:5,skipped:0,local:0,flagged:0},integrity:{total:1,changes:["Changed · test"]}}];
 case 'profile':return false;
 case 'friends':return [{name:"Test friend",state:1,game:"Orbit Test"}];
 default:return null
 }}};
 });
 const btn=name=>page.getByRole('button',{name,exact:true});
 const click=async name=>btn(name).click();
 const see=async text=>page.getByText(text).first().waitFor();
 const capture=async name=>{if(process.env.NEXORA_TEST_OUTPUT)await page.screenshot({path:path.join(process.env.NEXORA_TEST_OUTPUT,name+'.png')})};
 await page.goto('http://localhost/');
 await see("Steam updates pending");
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
 await click('System');await click("Violet");await page.getByLabel('Show overlay when').check();
 await see("Temperature alert");
 await page.getByText("Show friends in NEXORA").click();
 await page.getByLabel('SteamID64').fill("00000000000000000");await page.getByLabel('Web API key',{exact:true}).fill("test-only");await click("Load friends");await see("Test friend");
 assert.equal(await page.getByLabel('Web API key',{exact:true}).inputValue(),"");
 await click('Big Picture');await see("Controller connected");
 await page.evaluate(()=>{window.pad=15});await see("Play Echo Test");await page.evaluate(()=>{window.pad=-1});
 await capture("cinema-100");assert(await page.evaluate(()=>document.documentElement.scrollHeight<=innerHeight));await page.keyboard.press("ArrowLeft");await see("Play Orbit Test");await page.keyboard.press("Escape");
 await click('Library');
 await page.setViewportSize({width:760,height:560});await page.locator(".title-list").waitFor();await capture("small100");
 assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
 await page.goto("http://localhost/#hud");await page.reload();await page.setViewportSize({width:350,height:162});await page.locator(".hud").waitFor();await see("89°C");await capture("hud100");
 assert.deepEqual(errors,[]);
 console.log("PASS — collections, session comparison, backup controls, banner, scan log, monthly totals, disk shares, Steam updates, friends, alerts, controller, fullscreen, keyboard, small window and HUD");
 }catch(e){console.error(e);process.exitCode=1}finally{await browser.close()}
})();
