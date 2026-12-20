chrome.tabs.query({active:true,currentWindow:true}).then(([tab])=>{
 const a=document.querySelector('a');
 if (/^https?:\/\//.test(tab?.url)) {
   a.href='vido://add?url='+encodeURIComponent(tab.url);
   a.focus();
 }
 else a.textContent='Откройте страницу с видео';
});