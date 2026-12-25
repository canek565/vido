const fs=require("node:fs"), crypto=require("node:crypto"), path=require("node:path");
const linux=process.platform==="linux";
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
 if(linux){
  if(!newer(tag,current)||"v"+m.version!==tag||m.target!=="vido-linux-x86_64")throw Error("target");
  const item=m.full;
  if(item.file!=="vido-linux-x86_64.tar.xz"||!Number.isSafeInteger(item.size)||item.size<=0||item.size>268435456||!/^[0-9a-f]{64}$/.test(item.sha256))throw Error("asset");
  return item;
 }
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
 const res=await fetch(url,{headers:{"User-Agent":linux?"Vido-Linux":"Vido-Windows"},signal:AbortSignal.timeout(180000)});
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
 const endpoint="https://api.github.com/repos/canek565/vido/releases";
 const releases=JSON.parse(await get(endpoint+(linux?"?per_page=50":"/latest"),4000000));
 const r=linux ? latestLinux(releases,current) : releases;
 if(!r)return "current";
 const tag=r.tag_name;
 if(r.draft||r.prerelease||!newer(tag,current))return "current";
 const base=root+(linux?"linux-":"")+tag+"/";
 const [data,sig]=await Promise.all([get(base+"update.json",100000),get(base+"update.json.sig",64)]);
 const item=select(data,sig,tag,current);
 const dest=path.join(dir,tag+(linux?".tar.xz":".exe"));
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
 const file=path.join(dir,tag+(linux?".tar.xz":".exe"));
 const bytes=fs.readFileSync(file);
 verify(select(fs.readFileSync(file+".json"),fs.readFileSync(file+".sig"),tag,current),bytes);
 if(linux)installLinux(dir,tag,bytes);
}else module.exports={newer,verify,select,check};

function latestLinux(releases,current){
 let best=null;
 for(const release of releases){
  if(release.draft||release.prerelease||!/^linux-v\d+\.\d+\.\d+$/.test(release.tag_name))continue;
  const tag=release.tag_name.slice(6);
  if(newer(tag,best?best.tag_name.slice(1):current))best={tag_name:tag};
 }
 return best;
}
function installLinux(dir,tag,bytes){
 const {execFileSync}=require("node:child_process");
 const stage=fs.mkdtempSync(path.join(dir,"stage-"));
 const dest=path.join(dir,tag);
 try{
  execFileSync("/usr/bin/tar",["-xJ","--strip-components=1","--no-same-owner"],{
   input:bytes,cwd:stage,env:{PATH:"/usr/bin:/bin"},timeout:120000
  });
  for(const name of ["vido","node","yt-dlp"]){
   const file=path.join(stage,name);
   if(!fs.lstatSync(file).isFile())throw Error(name);
   fs.accessSync(file,fs.constants.X_OK);
  }
  const pointer=path.join(dir,"current");
  if(fs.existsSync(pointer)&&!newer(tag,fs.readFileSync(pointer,"utf8").slice(1)))return;
  if(fs.existsSync(dest))fs.renameSync(dest,stage+"-old");
  fs.renameSync(stage,dest);
  const tmp=pointer+"."+crypto.randomUUID();
  fs.writeFileSync(tmp,tag,{flag:"wx"});
  fs.renameSync(tmp,pointer);
  for(const suffix of [".tar.xz",".tar.xz.sig",".tar.xz.json"])
   fs.rmSync(dest+suffix,{force:true});
 }finally{fs.rmSync(stage,{force:true,recursive:true});}
}
