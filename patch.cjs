const fs=require('node:fs'),crypto=require('node:crypto'),path=require('node:path');
const [dir,from]=process.argv.slice(2);
if(!/^\d+\.\d+\.\d+$/.test(from))throw Error('Expected previous version');
const hash=f=>crypto.createHash('sha256').update(fs.readFileSync(f)).digest('hex');
const files={'yt-dlp.exe':'../bin/yt-dlp.exe','ffmpeg.exe':'../bin/ffmpeg.exe','node.exe':process.env.VIDO_NODE,'NOTICE.txt':'NOTICE.txt','Vido.exe':'target/release/vido.exe'};
const lines=[];
for(const [name,source] of Object.entries(files)){
 if(hash(path.join(dir,name))===hash(source))continue;
 lines.push('Source: "'+path.resolve(source)+'"; DestDir: "{app}"; DestName: "'+name+'"; Flags: ignoreversion');
 console.log('Changed:',name);
}
if(!lines.length)throw Error('No changes');
fs.writeFileSync('target/patch.iss',lines.join('\r\n'));
