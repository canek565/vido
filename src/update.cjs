const fs=require("node:fs"), crypto=require("node:crypto"), path=require("node:path");
const root="https://github.com/canek565/vido/releases/download/";
const key=process.env.VIDO_VERIFY_KEY;
const hash=data=>crypto.createHash("sha256").update(data).digest("hex");
function newer(tag,current){
 const pattern=/^v(0|[1-9]\d{0,6})\.(0|[1-9]\d{0,6})\.(0|[1-9]\d{0,6})$/;
 if(!pattern.test(tag)||!pattern.test("v"+current))throw Error("version");
 const next=tag.slice(1).split(".").map(Number),old=current.split(".").map(Number);
 for(let i=0;i<3;i++)if(next[i]!==old[i])return next[i]>old[i];
 return false;
}
function select(data,signature,tag,current){
 if(!crypto.verify(null,data,key,signature))throw Error("signature");
 const m=JSON.parse(data);
 if(!newer(tag,current)||"v"+m.version!==tag||m.target!=="vido-windows-x64")throw Error("target");
 const patch=m.patches.find(p=>p.from===current);
 const item=patch||m.full;
 const file=patch?"Vido-Update-from-"+current+".exe":"Vido-Setup.exe";
 if(item.file!==file||!Number.isSafeInteger(item.size)||item.size<=0||item.size>268435456||!/^([0-9a-f]{64})$/.test(item.sha256))throw Error("asset");
 return item;
}
function verify(item,data){
 if(data.length!==item.size||hash(data)!==item.sha256)throw Error("hash");
}
async function get(url,max,progress){
 const res=await fetch(url,{headers:{"User-Agent":"Vido-Windows"},signal:AbortSignal.timeout(180000)});
 if(!res.ok||Number(res.headers.get("content-length"))>max)throw Error("http");
 const buffers=[];let total=0,last=-1;
 for await(const chunk of res.body){
   total+=chunk.length;if(total>max)throw Error("size");
   buffers.push(chunk);
   const percent=Math.floor(total*100/max);
   if(progress&&percent!==last){console.log(percent);last=percent;}
 }
 return Buffer.concat(buffers);
}
async function check(current,dir){
 const r=JSON.parse(await get("https://api.github.com/repos/canek565/vido/releases/latest",2000000));
 const tag=r.tag_name;
 if(r.draft||r.prerelease||!newer(tag,current))return "current";
 const base=root+tag+"/";
 const [data,sig]=await Promise.all([get(base+"update.json",100000),get(base+"update.json.sig",64)]);
 const item=select(data,sig,tag,current);
 const dest=path.join(dir,tag+".exe");
 fs.mkdirSync(dir,{recursive:true});
 try{verify(item,fs.readFileSync(dest));}
 catch{
  const bytes=await get(base+item.file,item.size,true);
  verify(item,bytes);
  const tmp=dest+"."+crypto.randomUUID()+".part";
  fs.writeFileSync(tmp,bytes,{flag:"wx"});fs.renameSync(tmp,dest);
 }
 fs.writeFileSync(dest+".json",data);fs.writeFileSync(dest+".sig",sig);
 return tag;
}
if(process.argv[1]==="check"){
 check(process.argv[2],process.argv[3]).then(console.log).catch(()=>process.exitCode=1);
}else if(process.argv[1]==="verify"){
 const [,,current,dir,tag]=process.argv;
 if(!newer(tag,current))throw Error("downgrade");
 const file=path.join(dir,tag+".exe");
 verify(select(fs.readFileSync(file+".json"),fs.readFileSync(file+".sig"),tag,current),fs.readFileSync(file));
}else module.exports={newer,verify,select,check};
