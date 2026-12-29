const {app,BrowserWindow,ipcMain,screen,Tray,Menu}=require('electron'),fs=require('fs'),path=require('path');
let isle,set,tray,cfg={model:'notch',hide:6,autostart:true,drink:45,move:60,snooze:5,city:'Karawang',eye:350,anger:5,musicShow:true,style:'3d',accent:'#2cc7bd',size:100,sound:true,mini:false,macdesk:false,macwin:false,dockhide:false,online:false};
let mac=()=>{};
let errors=0;
let cek=()=>{};
function save(c){Object.assign(cfg,c);fs.writeFileSync(file('config.json'),JSON.stringify(cfg))}
app.commandLine.appendSwitch('autoplay-policy','no-user-gesture-required');
const file=n=>path.join(app.getPath('userData'),n);
const log=m=>{try{fs.appendFileSync(file('morph.log'),new Date().toISOString()+' '+m+'\n')}catch{}};
process.on('uncaughtException',e=>log(e.stack));
function auto(){if(app.isPackaged)app.setLoginItemSettings({openAtLogin:cfg.autostart,name:'Morph'})}
const prefs={nodeIntegration:true,contextIsolation:false,backgroundThrottling:false};
function settings(){if(set&&!set.isDestroyed())return set.focus();
 set=new BrowserWindow({frame:!cfg.macwin,width:760,height:540,title:'Pengaturan Morph',autoHideMenuBar:true,icon:path.join(__dirname,'morph-icon.png'),webPreferences:prefs});set.loadFile(path.join(__dirname,'settings.html'))}
if(!app.requestSingleInstanceLock())app.quit();else app.whenReady().then(()=>{
 try{Object.assign(cfg,JSON.parse(fs.readFileSync(file('config.json'))))}catch(e){log('config default: '+e.code)}
 auto();log('start');
 app.on('web-contents-created',(e,w)=>w.on('console-message',(ev,level,msg)=>{if(level===3||level==='error'||ev.level==='error'){errors++;log('ui: '+(ev.message||msg))}}));
 const a=screen.getPrimaryDisplay().workArea,w=490,h=340;
 isle=new BrowserWindow({x:Math.round(a.x+(a.width-w)/2),y:a.y,width:w,height:h,frame:false,transparent:true,resizable:false,skipTaskbar:true,alwaysOnTop:true,focusable:false,webPreferences:prefs});
 isle.setIgnoreMouseEvents(true,{forward:true});isle.loadFile(path.join(__dirname,'island.html'));
 isle.webContents.on('render-process-gone',(e,d)=>{log('renderer '+d.reason);isle.reload()});
 cek=require('./extra')({log,cfg,save,isle:()=>isle});
 mac=require('./mac')({cfg,log,ps,prefs,isle:()=>isle});
 tray=new Tray(path.join(__dirname,'morph-icon.png'));tray.setToolTip('Morph');
 tray.setContextMenu(Menu.buildFromTemplate([{label:'Pengaturan',click:settings},{label:'Cek pembaruan',click:()=>cek()},{label:'Keluar',click:()=>app.quit()}]));
 let last='';setInterval(()=>{const p=screen.getCursorScreenPoint(),b=isle.getBounds(),x=p.x-b.x-b.width/2,y=p.y-b.y-60,v=Math.hypot(x,y)<cfg.eye?[x/cfg.eye,y/cfg.eye]:[0,0];
  if(String(v)!==last){last=String(v);isle.webContents.send('eye',v)}},100);
 if(process.env.MORPH_SMOKE)smoke(process.env.MORPH_SMOKE);
});
async function smoke(out){const wait=t=>new Promise(r=>setTimeout(r,t));fs.mkdirSync(out,{recursive:true});
 const shot=async(w,n)=>fs.writeFileSync(path.join(out,n+'.png'),(await w.webContents.capturePage()).toPNG());
 try{await wait(3000);await shot(isle,'pulau');await isle.webContents.executeJavaScript('panel().then(()=>timer(5))');await wait(500);await shot(isle,'alat');for(const k of ['drink','move','prayer']){isle.webContents.send('test',k);await wait(1500);await shot(isle,k)}
  settings();await wait(2000);await shot(set,'pengaturan');await set.webContents.executeJavaScript("show('Maskot')");await wait(300);await shot(set,'maskot');isle.webContents.send('cfg',{...cfg,style:'3d'});await isle.webContents.executeJavaScript("pending=null;state='idle';tools=true;go('home')");await wait(900);await shot(isle,'home');for(const [k,t] of [['drink',3000],['move',4500],['prayer',5000]]){isle.webContents.send('test',k);await wait(t);await shot(isle,'a_'+k)};for(const st of ['pixel','plush','sticker']){isle.webContents.send('cfg',{...cfg,style:st});await wait(900);await shot(isle,st)}
  cfg.macdesk=true;mac();await wait(2500);for(const [i,w] of BrowserWindow.getAllWindows().filter(w=>w.webContents.getURL().includes('mac.html')).entries())await shot(w,'mac'+i)}catch(e){errors++;log('smoke: '+e.stack)}
 log('smoke selesai, error='+errors);app.exit(errors?1:0)}
function ps(cmd){return new Promise(r=>require('child_process').execFile('powershell',['-NoProfile','-Command',cmd],{windowsHide:true,timeout:8000},(e,o)=>{if(e)log('ps: '+e.message);r(e?null:o.trim())}))}
ipcMain.on('key',(e,k)=>{const code={mute:173,down:174,up:175,next:176,prev:177,play:179}[k];if(code&&process.platform==='win32')ps(`$t=Add-Type -PassThru -Name K -Namespace M -MemberDefinition '[DllImport("user32.dll")]public static extern void keybd_event(byte k,byte s,uint f,System.UIntPtr e);';$t::keybd_event(${code},0,1,[UIntPtr]::Zero);$t::keybd_event(${code},0,3,[UIntPtr]::Zero)`)});
ipcMain.handle('bright',async(e,d)=>{if(process.platform!=='win32')return null;const get='(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction Stop).CurrentBrightness';
 let v=parseInt(await ps(get));if(isNaN(v))return null;if(d){v=Math.min(100,Math.max(0,v+(d>0?10:-10)));await ps(`Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods | Invoke-CimMethod -MethodName WmiSetBrightness -Arguments @{Timeout=1;Brightness=${v}}`)}return v});
app.on('window-all-closed',()=>{});
app.on('second-instance',settings);
ipcMain.handle('get',()=>cfg);
ipcMain.on('save',(e,c)=>{save(c);auto();mac();if('macwin' in c&&set&&!set.isDestroyed()){set.once('closed',settings);set.close()}isle.webContents.send('cfg',cfg)});
ipcMain.on('open',settings);
ipcMain.on('test',(e,k)=>isle.webContents.send('test',k));
ipcMain.on('win',(e,a)=>{const w=BrowserWindow.fromWebContents(e.sender);if(a==='close')w.close();else if(a==='min')w.minimize();else w.isMaximized()?w.unmaximize():w.maximize()});
ipcMain.on('pass',(e,v)=>BrowserWindow.fromWebContents(e.sender).setIgnoreMouseEvents(v,{forward:true}));
