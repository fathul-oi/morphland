const {app,dialog,shell,ipcMain,net}=require('electron'),fs=require('fs'),path=require('path'),os=require('os'),http=require('http'),crypto=require('crypto'),{pathToFileURL}=require('url');
const newer=(a,b)=>a.localeCompare(b,undefined,{numeric:true})>0;
const clean=n=>path.basename(String(n).replace(/\\/g,'/')).replace(/[^\p{L}\p{N}._ -]/gu,'_').slice(-100)||'file';
const local=ip=>/^(::ffff:)?(127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)/.test(ip);
const MAX=100*1024*1024;
let server,busy=false;
async function update(manual,log){if(busy)return;busy=true;
 const say=(message,detail)=>dialog.showMessageBox({title:'Morph',message,detail});
 try{const {repo}=require('./repo.json');
  const r=await net.fetch(`https://api.github.com/repos/${repo}/releases/latest`);
  if(!r.ok)throw Error('GitHub '+r.status);
  const j=await r.json(),v=j.tag_name.replace(/^v/,'');
  if(!newer(v,app.getVersion())){if(manual)await say('Morph sudah versi terbaru ('+app.getVersion()+').');return}
  const f=j.assets.find(a=>a.name==='Morph-Setup.exe');if(!f)throw Error('installer tidak ada di rilis');
  const q=await dialog.showMessageBox({title:'Pembaruan Morph',message:`Versi ${v} tersedia. Yang baru:`,detail:(j.body||'-').slice(0,1500),buttons:['Unduh & pasang','Nanti'],cancelId:1});
  if(q.response)return;
  const d=await net.fetch(f.browser_download_url);if(!d.ok)throw Error('unduh '+d.status);
  const data=Buffer.from(await d.arrayBuffer());
  if(data.length!==f.size||(f.digest&&f.digest!=='sha256:'+crypto.createHash('sha256').update(data).digest('hex')))throw Error('berkas unduhan rusak');
  const out=path.join(app.getPath('temp'),'Morph-Setup.exe');fs.writeFileSync(out,data);
  const err=await shell.openPath(out);if(err)throw Error(err);app.quit();
 }catch(e){log('update: '+e.message);if(manual)await say('Gagal memeriksa pembaruan',e.message)}finally{busy=false}}
function serve(dir,token){return http.createServer((q,s)=>{
 const u=new URL(q.url,'http://x');
 if(!local(q.socket.remoteAddress)||u.pathname!=='/'+token){s.writeHead(403);return s.end()}
 if(q.method==='GET'){s.setHeader('content-type','text/html;charset=utf-8');return s.end(`<meta name=viewport content="width=device-width"><h2>Kirim ke Morph</h2><input type=file id=f multiple><p id=o></p><script>f.onchange=async()=>{for(const x of f.files){o.textContent='Mengirim '+x.name;const r=await fetch(location.pathname+'?n='+encodeURIComponent(x.name),{method:'PUT',body:x});if(!r.ok){o.textContent='Gagal (maks 100 MB)';return}}o.textContent='Selesai ✓'}</script>`)}
 if(q.method!=='PUT'||!(+q.headers['content-length']<=MAX)){s.writeHead(413);return s.end()}
 fs.mkdirSync(dir,{recursive:true});
 const file=path.join(dir,Date.now()+'-'+clean(u.searchParams.get('n'))),w=fs.createWriteStream(file,{flags:'wx'});
 q.pipe(w);q.on('aborted',()=>w.destroy());w.on('close',()=>{if(!q.complete)fs.rm(file,{force:true},()=>{})});
 w.on('finish',()=>s.end('ok'));w.on('error',()=>{s.writeHead(500);s.end()})})}
module.exports=({log,cfg,save,isle})=>{
 const dir=path.join(app.getPath('downloads'),'Morph');
 ipcMain.on('update',()=>update(true,log));
 setTimeout(()=>update(false,log),15000);setInterval(()=>update(false,log),6*36e5);
 if(cfg.seen&&cfg.seen!==app.getVersion()){let n='';try{n=fs.readFileSync(path.join(app.getAppPath(),'CATATAN.md'),'utf8')}catch{}
  dialog.showMessageBox({title:'Morph diperbarui',message:'Yang baru di versi '+app.getVersion(),detail:n})}
 save({seen:app.getVersion()});
 ipcMain.on('music',async()=>{const r=await dialog.showOpenDialog({filters:[{name:'Audio',extensions:['mp3','wav','ogg','m4a','flac']}],properties:['openFile']});
  if(r.canceled)return;const p=r.filePaths[0];let lrc='';try{lrc=fs.readFileSync(p.replace(/\.[^.]+$/,'.lrc'),'utf8')}catch{}
  isle().webContents.send('play',{url:pathToFileURL(p).href,name:path.parse(p).name,lrc})});
 ipcMain.handle('share',async()=>{if(server){server.close();server.closeAllConnections();server=null;return null}
  const ips=Object.values(os.networkInterfaces()).flat().filter(i=>i.family==='IPv4'&&!i.internal&&local(i.address)).map(i=>i.address).sort((a,b)=>b.startsWith('192.168.')-a.startsWith('192.168.'));
  if(!ips.length)return {error:'Tidak ada jaringan lokal'};
  const token=crypto.randomBytes(16).toString('hex'),s=serve(dir,token);
  try{await new Promise((ok,no)=>{s.once('error',no);s.listen(0,'0.0.0.0',ok)})}catch(e){log(e.message);return {error:e.message}}
  server=s;const url=`http://${ips[0]}:${s.address().port}/${token}`;
  return {url,qr:await require('qrcode').toDataURL(url)}});
 ipcMain.on('folder',()=>{fs.mkdirSync(dir,{recursive:true});shell.openPath(dir)});
 return ()=>update(true,log)};
Object.assign(module.exports,{newer,clean,serve});
