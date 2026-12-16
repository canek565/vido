import {spawn} from 'node:child_process'
import {Readable} from 'node:stream'
import {pipeline} from 'node:stream/promises'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

function media(link){
 const u=new URL(link)
 if(u.protocol!=='https:'||u.port||u.username||u.password||!u.hostname.endsWith('.googlevideo.com')||u.pathname!=='/videoplayback')throw Error('invalid_source')
 return u
}
async function* stream(url,signal){
 let start=0,total
 do{
  let bytes
  for(let attempt=0;attempt<2;attempt++){
   try{
    const end=Math.min(start+8*1024*1024-1,(total??Infinity)-1)
    let r
    for(let hop=0;hop<5;hop++){
     r=await fetch(url,{redirect:'manual',headers:{Range:'bytes='+start+'-'+end},signal:AbortSignal.any([signal,AbortSignal.timeout(25000)])})
     if(r.status<300||r.status>=400)break
     await r.body?.cancel()
     url=media(new URL(r.headers.get('location'),url).href)
    }
    const range=r.headers.get('content-range')?.match(/^bytes (\d+)-(\d+)\/(\d+)$/)
    if(r.status!==206||!range||Number(range[1])!==start||Number(range[2])>end||Number(range[3])>2500000000){
     await r.body?.cancel()
     throw Error('media_'+r.status)
    }
    total=Number(range[3])
    bytes=Buffer.from(await r.arrayBuffer())
    if(!bytes.length||bytes.length!==Number(range[2])-start+1)throw Error('incomplete')
    break
   }catch(e){if(attempt||signal.aborted||e.message.startsWith('media_'))throw e}
  }
  start+=bytes.length
  yield bytes
 }while(start<total)
}
export default async function handler(req,res){
 res.setHeader('Cache-Control','private, no-store')
 if(req.method!=='POST'||req.headers['x-vido']!=='1')return res.status(405).end()
 const ctrl=new AbortController()
 const signal=AbortSignal.any([ctrl.signal,AbortSignal.timeout(285000)])
 let dir,proc,stage='request'
 res.on('close',()=>ctrl.abort())
 try{
  const {id}=typeof req.body==='string'?JSON.parse(req.body):req.body
  if(typeof id!=='string'||!/^[\w-]{11}$/.test(id))return res.status(400).end()
  stage='provider'
  const r=await fetch('https://prexzyapis.com/download/ytdlv2?url='+encodeURIComponent('https://www.youtube.com/watch?v='+id),{signal:AbortSignal.any([signal,AbortSignal.timeout(45000)])})
  if(!r.ok)return res.status(r.status===429?429:502).json({stage,code:r.status})
  const {data}=await r.json()
  const links=data.downloadLinks
  const video=links.filter(t=>t.type==='video').sort((a,b)=>Math.abs(a.height-1080)-Math.abs(b.height-1080))[0]
  const v=media(video.url),a=media(links.find(t=>t.type==='audio').url)
  dir=fs.mkdtempSync(path.join(os.tmpdir(),'vido-'))
  const audio=path.join(dir,'audio.m4a')
  stage='audio'
  await pipeline(Readable.from(stream(a,signal)),fs.createWriteStream(audio))
  stage='video'
  const encode=video.height>1080
  const args=['-hide_banner','-loglevel','error','-threads','2','-i','pipe:0','-i',audio,'-map','0:v:0','-map','1:a:0',...(encode?['-vf','scale=-2:1080:flags=fast_bilinear','-c:v','libx264','-threads','2','-preset','ultrafast','-crf','24','-pix_fmt','yuv420p','-g','120']:['-c:v','copy']),'-c:a','copy','-movflags','frag_keyframe+empty_moov+default_base_moof','-f','mp4','pipe:1']
  proc=spawn('./bin/ffmpeg',args,{signal,stdio:['pipe','pipe','ignore']})
  const exit=new Promise((ok,fail)=>{proc.once('error',fail);proc.once('close',n=>n===0?ok():fail(Error('mux')))})
  const name=encodeURIComponent(String(data.title||id).slice(0,120).toWellFormed())
  const send=async()=>{
   for await(const chunk of proc.stdout){
    if(!res.headersSent)res.writeHead(200,{'Content-Type':'video/mp4','Content-Disposition':"attachment; filename*=UTF-8''"+name+'.mp4','X-Title':name,'X-Height':String(Math.min(video.height,1080))})
    if(!res.write(chunk))await new Promise((resolve,reject)=>{const clean=()=>{res.off('drain',done);res.off('close',stop)};const done=()=>{clean();resolve()};const stop=()=>{clean();reject(Error('closed'))};res.once('drain',done);res.once('close',stop)})
   }
  }
  await Promise.all([exit,pipeline(Readable.from(stream(v,signal)),proc.stdin),send()])
  if(!res.headersSent)throw Error('empty')
  res.end()
 }catch(e){
  if(!res.headersSent)res.status(502).json({stage,code:/^(media_\d+|mux|incomplete|empty|invalid_source)$/.test(e.message)?e.message:String(e.cause?.code||e.code||e.name).slice(0,35)})
  else res.destroy()
 }finally{
  if(proc&&proc.exitCode===null)proc.kill()
  if(dir)fs.rmSync(dir,{recursive:true,force:true})
 }
}
