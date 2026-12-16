import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import {pipeline} from 'node:stream/promises'
import {download} from '../engine.mjs'
const hosts=["youtube.com","www.youtube.com","m.youtube.com","www.m.youtube.com","youtu.be","www.youtu.be","shorts.youtube.com","www.shorts.youtube.com","tiktok.com","www.tiktok.com","vm.tiktok.com","www.vm.tiktok.com","vt.tiktok.com","www.vt.tiktok.com","instagram.com","www.instagram.com","reddit.com","www.reddit.com","old.reddit.com","www.old.reddit.com","v.redd.it","www.v.redd.it","redd.it","www.redd.it","x.com","www.x.com","twitter.com","www.twitter.com","facebook.com","www.facebook.com","m.facebook.com","www.m.facebook.com","fb.watch","www.fb.watch","vimeo.com","www.vimeo.com","player.vimeo.com","www.player.vimeo.com","twitch.tv","www.twitch.tv","clips.twitch.tv","www.clips.twitch.tv","vk.com","www.vk.com","vkvideo.ru","www.vkvideo.ru","dailymotion.com","www.dailymotion.com","dai.ly","www.dai.ly","pinterest.com","www.pinterest.com","pin.it","www.pin.it","bsky.app","www.bsky.app","bilibili.com","www.bilibili.com","b23.tv","www.b23.tv","streamable.com","www.streamable.com","coub.com","www.coub.com","rutube.ru","www.rutube.ru","9gag.com","www.9gag.com"]
export default async function handler(req,res){
 if(req.method!=='POST'||req.headers['x-vido']!=='1')return res.status(405).end()
 let dir
 try{
  const {url,q}=typeof req.body==="string"?JSON.parse(req.body):req.body
  const u=new URL(url)
  if(u.hostname==="v.redd.it"||u.hostname==="redd.it"){const id=u.pathname.split("/")[1];if(/^[a-z0-9]+$/i.test(id)&&u.hostname==="redd.it")u.href="https://www.reddit.com/comments/"+id+"/"}
  if(u.protocol!=='https:'||u.port||u.username||u.password||!hosts.includes(u.hostname)||!['best','2160','1440','1080','720','480','360','low'].includes(q))return res.status(422).end()
  dir=fs.mkdtempSync(path.join(os.tmpdir(),'vido-'))
  const job={dir}
  await download(job,u.href,q)
  if(!job.ready&&process.env.VERCEL==='1'&&['youtube.com','www.youtube.com','m.youtube.com','youtu.be'].includes(u.hostname)){
   const remote=new URL('/api/download',process.env.VIDO_RENDER_URL||'https://vido-youtube.onrender.com')
   if(remote.protocol==='https:'&&remote.hostname.endsWith('.onrender.com')){
    const upstream=await fetch(remote,{method:'POST',redirect:'error',headers:{origin:'https://vido-topaz.vercel.app','content-type':'application/json','x-vido':'1'},body:JSON.stringify({url:u.href,q}),signal:AbortSignal.timeout(240000)}).catch(()=>null)
    if(upstream?.ok&&upstream.body&&upstream.headers.get('content-type')==='application/octet-stream'){
     res.writeHead(200,{'X-Vido-Source':'render','Content-Type':'application/octet-stream','Cache-Control':'private, no-store','X-Title':upstream.headers.get('x-title')||'Vido','X-Ext':upstream.headers.get('x-ext')||'mp4','X-Silent':upstream.headers.get('x-silent')||'0'})
     await pipeline(upstream.body,res)
     return
    }
    if(upstream?.status===422){
     return res.status(422).json({error:job.error,source:'render',reason:(await upstream.json().catch(()=>({}))).reason})
    }
    await upstream?.body?.cancel()
   }
  }
  if(!job.ready)return res.status(422).json({error:job.error,reason:job.reason})
  res.writeHead(200,{'Content-Type':'application/octet-stream','Cache-Control':'private, no-store','X-Title':encodeURIComponent((job.title||u.hostname).slice(0,150).toWellFormed()),'X-Ext':path.extname(job.file).slice(1),'X-Silent':job.silent?'1':'0'})
  await pipeline(fs.createReadStream(job.file),res)
 }catch{
  if(!res.headersSent)res.status(422).end()
  else res.destroy()
 }finally{if(dir)fs.rmSync(dir,{recursive:true,force:true})}
}
