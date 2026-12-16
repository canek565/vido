import fs from 'node:fs'
import {createHash} from 'node:crypto'
const base='https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/'
const get=async name=>{
 const r=await fetch(base+name)
 if(!r.ok)throw Error(name+' '+r.status)
 return Buffer.from(await r.arrayBuffer())
}
const binary=await get('yt-dlp_linux')
const hash=createHash('sha256').update(binary).digest('hex')
if(!(await get('SHA2-256SUMS')).toString().split('\n').some(line=>line.trim().split(/\s+/).join(' ')===hash+' yt-dlp_linux'))throw Error('Checksum mismatch')
fs.mkdirSync('bin',{recursive:true})
fs.writeFileSync('bin/yt-dlp',binary,{mode:0o755})
fs.copyFileSync('node_modules/@ffmpeg-installer/linux-x64/ffmpeg','bin/ffmpeg')
fs.chmodSync('bin/ffmpeg',0o755)
