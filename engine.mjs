import fs from 'node:fs'
import {spawn} from 'node:child_process'
function run(j,exe,args){
 return new Promise((resolve,reject)=>{
  const p=j.proc=spawn('bin/'+exe+(process.platform==='win32'?'.exe':''),args,{windowsHide:true,timeout:245000})
  let err=''
  p.stderr.on('data',d=>err=(err+d).slice(-2000))
  p.stdout.on('data',d=>{
   for(const line of String(d).split(/[\r\n]+/)){
    if(line.startsWith('TITLE:'))j.title=line.slice(6)
    const percent=line.match(/\[download\]\s+([\d.]+%)/)
    if(percent)j.status='Загрузка дорожки · '+percent[1]
    if(line.includes('[Merger]'))j.status='Объединяем видео и звук…'
   }
  })
  p.on('error',reject)
  p.on('close',code=>code?reject(Error(err)):resolve())
 })
}
export async function download(j,url,q){
 const dir=j.dir
 try{
  fs.mkdirSync(dir,{recursive:true})
  const cap=q==='best'?'':q==='low'?'[height<=240]':'[height<='+q+']'

  const strict4k=process.platform!=='win32'&&['best','2160'].includes(q)&&['youtube.com','www.youtube.com','m.youtube.com','youtu.be'].includes(new URL(url).hostname)
  const format=strict4k?'bv[height=2160]+ba/b[height=2160]':(q==='low'?'bv[height<=144][vcodec^=avc]+ba[ext=m4a]/':'')+'bv*'+cap+'+ba/b'+cap+(q==='low'?'/wv*+wa/w':cap?'/b[height<=?'+q+']':'')
  await run(j,'yt-dlp',['--ignore-config','--no-cache-dir',...(process.env.RENDER==='true'?['--check-formats','--retries','0','--fragment-retries','0','--socket-timeout','10']:[]),'--no-live-from-start','--playlist-items','1','--max-filesize','850M','--use-extractors','youtube,tiktok,tiktokvm,instagram,reddit,twitter,facebook,facebookreel,facebookredirecturl,vimeo,twitchclips,twitchvod,vk,dailymotion,pinterest,bluesky,bilibili,streamable,coub,rutube,9gag','--no-playlist','--no-simulate','--newline','--encoding','utf-8','--js-runtimes','node','--ffmpeg-location','bin','--print','before_dl:TITLE:%(title)s','--progress','-f',format,'-o',dir+'/source.%(ext)s','--',url])
  const src=fs.readdirSync(dir).find(f=>/^source\.\w+$/.test(f))
  if(!src)throw Error()
  j.file=dir+'/'+src
  if(q==='low'){
   j.status='Сжимаем видео до 144p…'
   await run(j,'ffmpeg',['-loglevel','error','-i',j.file,'-vf','scale=-2:min(144\\,ih)','-c:v','libx264','-preset','veryfast','-threads','2','-crf','36','-pix_fmt','yuv420p','-c:a','aac','-b:a','32k',dir+'/small.mp4'])
   j.file=dir+'/small.mp4'
  }
  await run(j,'ffmpeg',['-v','error','-i',j.file,'-map','0:a:0','-t','1','-f','null','-']).catch(()=>{j.silent=true})
  if(strict4k&&j.silent)throw Error("Missing audio")
  j.ready=true
 }catch(e){
  j.reason=/bot/i.test(e.message)?'verification':/403|Forbidden/i.test(e.message)?'forbidden':/429/.test(e.message)?'rate_limit':/login|sign in|cookies/i.test(e.message)?'login':/format is not available/i.test(e.message)?'format':'other'
  j.error=/confirm you.re not a bot|confirm you’re not a bot/i.test(e.message)?'YouTube требует подтверждение от сервера. Этот ролик сейчас недоступен.':/bot|sign in|log in|login required|cookies|403|429/i.test(e.message)?'Платформа ограничила доступ к ролику с сервера или требует входа.':/timed out|timeout/i.test(e.message)?'Сервер не дождался ответа платформы.':/not available in your country/i.test(e.message)?'Видео недоступно в регионе сервера.':/Unsupported URL/.test(e.message)?'Сайт не поддерживается. Попробуйте прямую ссылку на видео.':/format is not available/.test(e.message)?'Такого качества нет. Выберите лучшее доступное.':'Не удалось получить видео. Проверьте ссылку, подключение и доступ к ролику.'
 }
}
