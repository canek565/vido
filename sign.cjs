const fs=require('node:fs'),crypto=require('node:crypto');
const key=crypto.createPrivateKey({key:Buffer.from(fs.readFileSync(0,'utf8').trim(),'base64'),type:'pkcs8',format:'der'});
const linux=process.argv[2]==="--linux";
const out=linux?"target/linux-dist/":"../dist/";
function asset(file){
 const data=fs.readFileSync(out+file);
 return {file,size:data.length,sha256:crypto.createHash('sha256').update(data).digest('hex')};
}
const version=process.env.VIDO_VERSION;
const patches=linux?[]:process.argv.slice(2).map(from=>({from,...asset('Vido-Update-from-'+from+'.exe')}));
const manifest=linux?{version,target:"vido-linux-x86_64",full:asset("vido-linux-x86_64.tar.xz")}:{version,target:'vido-windows-x64',full:asset('Vido-Setup.exe'),patches};
const payload=Buffer.from(JSON.stringify(manifest,null,2));
const signature=crypto.sign(null,payload,key);
if(!crypto.verify(null,payload,fs.readFileSync('src/release.pem'),signature))throw Error('Incorrect release key');
fs.writeFileSync(out+'update.json',payload);
fs.writeFileSync(out+'update.json.sig',signature);
