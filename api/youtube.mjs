const endpoint='https://mcp.savedock.pro/mcp'
export default async function handler(req,res){
 res.setHeader('Cache-Control','private, no-store')
 if(req.method!=='POST'||req.headers['x-vido']!=='1')return res.status(405).end()
 const fail=(error,code=422)=>res.status(code).json({error})
 try{
  const {id}=typeof req.body==='string'?JSON.parse(req.body):req.body
  if(typeof id!=='string'||!/^[\w-]{11}$/.test(id))return fail('Проверьте ссылку YouTube.')
  const headers={'Content-Type':'application/json',Accept:'application/json, text/event-stream'}
  const signal=AbortSignal.timeout(200000)
  async function rpc(method,params,id){
   const r=await fetch(endpoint,{method:'POST',headers,signal,redirect:'error',body:JSON.stringify({jsonrpc:'2.0',id,method,params})})
   if(r.headers.has('mcp-session-id'))headers['mcp-session-id']=r.headers.get('mcp-session-id')
   if(r.status===429)throw Error('rate_limit')
   if(!r.ok)throw Error('service')
   const s=(await r.text()).trim()
   if(!s||id===undefined)return
   const payload=JSON.parse(s.startsWith('{')?s:s.split('\n').find(line=>line.startsWith('data:')).slice(5))
   const issue=payload.error||payload.result?.isError||payload.result?.structuredContent?.error
   if(issue&&/quota_exceeded/i.test(s))throw Error('quota_exceeded')
   if(issue&&/rate_limit/i.test(s))throw Error('rate_limit')
   if(payload.error||payload.result?.isError)throw Error('service')
   return payload.result
  }
  await rpc('initialize',{protocolVersion:'2025-03-26',capabilities:{},clientInfo:{name:'Vido',version:'1.0'}},1)
  await rpc('notifications/initialized',{})
  const call=async(name,args,n)=>{
   const r=await rpc('tools/call',{name,arguments:args},n)
   const data=r.structuredContent||JSON.parse(r.content[0].text)
   if(data.code==='quota_exceeded'||data.error==='quota_exceeded')throw Error('quota_exceeded')
   return data
  }
  let job=await call('download_video',{url:'https://www.youtube.com/watch?v='+id,quality:'1080',wait_seconds:75},2)
  for(let i=0;i<4&&job.id&&!['done','failed','error'].includes(job.status);i++){
   job=await call('get_download_status',{job_id:job.id,wait_seconds:20},3+i)
  }
  if(job.status!=='done'||!job.result?.download_url)return fail('SaveDock не смог подготовить файл. Возможен лимит размера или ограничение YouTube.')
  const link=new URL(job.result.download_url)
  if(link.protocol!=='https:'||!/(^|\.)savedock\.pro$/.test(link.hostname)||link.username||link.password||link.port)throw Error('url')
  res.status(200).json({url:link.href,title:job.title,quality:job.quality,size:job.result.size_bytes})
 }catch(e){
  if(e.message==='rate_limit')return fail('SaveDock ограничил частоту запросов. Попробуйте позже.',429)
  if(e.message==='quota_exceeded')return fail('Бесплатная квота SaveDock исчерпана. Попробуйте завтра.',429)
  return fail('SaveDock сейчас недоступен. Попробуйте позже.',502)
 }
}
