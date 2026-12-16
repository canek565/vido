import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import {pipeline} from 'node:stream/promises'
import {download} from '../engine.mjs'
const hosts=['youtube.com','www.youtube.com','m.youtube.com','youtu.be','www.tiktok.com','tiktok.com','vm.tiktok.com','vt.tiktok.com','instagram.com','www.instagram.com']
export default async function handler(req,res){
 if(req.method!=='POST'||req.headers['x-vido']!=='1')return res.status(405).end()
 let dir
 try{
  const {url,q}=req.body
  const u=new URL(url)
  if(u.protocol!=='https:'||u.port||u.username||u.password||!hosts.includes(u.hostname)||!['best','2160','1440','1080','720','480','360','low'].includes(q))return res.status(422).end()
  dir=fs.mkdtempSync(path.join(os.tmpdir(),'vido-'))
  const job={dir}
  await download(job,u.href,q)
  if(!job.ready)return res.status(422).end()
  res.writeHead(200,{'Content-Type':'application/octet-stream','Cache-Control':'private, no-store','X-Ext':path.extname(job.file).slice(1),'X-Silent':job.silent?'1':'0'})
  await pipeline(fs.createReadStream(job.file),res)
 }catch{
  if(!res.headersSent)res.status(422).end()
  else res.destroy()
 }finally{if(dir)fs.rmSync(dir,{recursive:true,force:true})}
}
