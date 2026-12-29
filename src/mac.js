const {app,BrowserWindow,ipcMain,screen,shell,net}=require('electron'),fs=require('fs'),path=require('path'),cp=require('child_process');
const win32=process.platform==='win32';
module.exports=({cfg,log,ps,isle,prefs})=>{let bar,dock,timer,child,key='',lrc='';
 function make(y,h,q){const a=screen.getPrimaryDisplay().workArea;
  const w=new BrowserWindow({x:a.x,y,width:a.width,height:h,frame:false,transparent:true,resizable:false,skipTaskbar:true,alwaysOnTop:true,focusable:false,webPreferences:prefs});
  w.setIgnoreMouseEvents(true,{forward:true});w.loadFile(path.join(__dirname,'mac.html'),{query:{q}});return w}
 async function apps(){const dir=path.join(app.getPath('appData'),'Microsoft/Internet Explorer/Quick Launch/User Pinned/TaskBar'),list=[];
  if(win32){try{for(const f of fs.readdirSync(dir))if(f.endsWith('.lnk')){const l=path.join(dir,f);list.push({name:f.slice(0,-4),lnk:l,exe:shell.readShortcutLink(l).target})}}catch(e){log('dock: '+e.message)}
   try{for(const p of [].concat(JSON.parse(await ps('@(Get-Process|?{$_.MainWindowTitle -and $_.Path}|select Id,Path,ProcessName)|ConvertTo-Json -Compress')||'[]'))){
    const x=list.find(i=>i.exe.toLowerCase()===p.Path.toLowerCase());if(x)x.pid=p.Id;else list.push({name:p.ProcessName,exe:p.Path,pid:p.Id})}}catch(e){log('dock: '+e.message)}}
  for(const i of list)i.icon=(await app.getFileIcon(i.exe||i.lnk,{size:'large'}).catch(()=>null))?.toDataURL();
  if(dock&&!dock.isDestroyed())dock.webContents.send('apps',list)}
 function apply(){const a=screen.getPrimaryDisplay().workArea;
  if(cfg.macdesk&&!bar){bar=make(a.y,28,'bar');dock=make(a.y+a.height-96,96,'dock');dock.webContents.once('did-finish-load',apps);timer=setInterval(apps,6000);isle().moveTop()}
  if(!cfg.macdesk&&bar){clearInterval(timer);bar.destroy();dock.destroy();bar=dock=null}
  for(const w of [bar,dock])w?.webContents.send('cfg',cfg)}
 ipcMain.on('dock',(e,i)=>{if(i.pid)ps(`(New-Object -ComObject WScript.Shell).AppActivate(${Number(i.pid)})`);else if(i.lnk)shell.openPath(i.lnk)});
 async function media(m){const k=(m.title||'')+'|'+(m.artist||'');
  if(k!==key){key=k;lrc='';if(m.title&&cfg.online){try{const r=await net.fetch('https://lrclib.net/api/get?'+new URLSearchParams({track_name:m.title,artist_name:m.artist||''}));if(r.ok){const t=(await r.json()).syncedLyrics;if(key===k)lrc=t||''}}catch(e){log('lirik: '+e.message)}}}
  isle().webContents.send('media',{...m,lrc})}
 if(win32){child=cp.spawn('powershell',['-NoProfile','-ExecutionPolicy','Bypass','-File',path.join(__dirname,'media.ps1'),String(process.pid)],{windowsHide:true});
  let buf='';child.stdout.setEncoding('utf8').on('data',d=>{const l=(buf+d).split('\n');buf=l.pop();for(const x of l)try{media(JSON.parse(x))}catch{}});
  child.stderr.on('data',d=>log('media: '+d));child.on('error',e=>log('media: '+e.message));app.on('will-quit',()=>child.kill())}
 apply();return apply};
