import http from 'node:http'
http.createServer((req,res)=>{
 const health=req.url==='/health'
 res.writeHead(health?200:410)
 res.end(health?'ok':'Gone')
}).listen(process.env.PORT || 10000)
