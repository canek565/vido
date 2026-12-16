import http from 'node:http'
import handler from './api/download.mjs'
import youtube from './api/youtube.mjs'

let busy=false
const origin='https://vido-topaz.vercel.app'
http.createServer(async(req,res)=>{
 if(req.url==='/health'){res.end('ok');return}
 if(!['/api/download','/api/youtube'].includes(req.url)||req.headers.origin!==origin){
  res.writeHead(403).end();return
 }
 res.setHeader('Access-Control-Allow-Origin',origin)
 res.setHeader('Access-Control-Allow-Headers','Content-Type, X-Vido')
 res.setHeader('Access-Control-Allow-Methods','POST, OPTIONS')
 res.setHeader('Access-Control-Expose-Headers','X-Title, X-Ext, X-Silent')
 if(req.method==='OPTIONS'){res.writeHead(204).end();return}
 if(busy){res.writeHead(503).end();return}
 busy=true
 try{
  res.status=code=>{res.statusCode=code;return res}
  res.json=value=>{res.setHeader('Content-Type','application/json');res.end(JSON.stringify(value))}
  let body=''
  for await(const chunk of req){
   body+=chunk
   if(body.length>4096){res.status(413).end();return}
  }
  if(req.url==='/api/youtube'){
   req.body=JSON.parse(body)
   await youtube(req,res)
   return
  }
  const {url,q}=JSON.parse(body)
  const u=new URL(url)
  if(!['youtube.com','www.youtube.com','m.youtube.com','youtu.be'].includes(u.hostname)){
   res.status(400).end();return
  }
  const id=u.hostname==='youtu.be'?u.pathname.slice(1):u.pathname==='/watch'?u.searchParams.get('v'):u.pathname.match(/^\/(?:shorts|embed)\/([^/]+)/)?.[1]
  if(!id||!/^[\w-]{11}$/.test(id)){res.status(400).end();return}
  req.body={url:'https://www.youtube.com/watch?v='+id,q}
  await handler(req,res)
 }catch{if(!res.headersSent)res.writeHead(400).end();else res.destroy()}
 finally{busy=false}
}).listen(Number(process.env.PORT||10000),'0.0.0.0')
