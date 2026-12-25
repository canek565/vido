import os,threading,subprocess,http.server
import tempfile
with tempfile.TemporaryDirectory() as tmp:
 path=os.path.join(tmp,'sample.mp4')
 subprocess.run(['ffmpeg','-loglevel','error','-f','lavfi','-i','testsrc2=s=480x270:r=25','-f','lavfi','-i','sine=frequency=440','-t','9','-c:v','libx264','-c:a','aac','-movflags','+faststart',path],check=True)
 with open(path,'rb') as sample:data=sample.read()
class Handler(http.server.BaseHTTPRequestHandler):
 def do_HEAD(self): self.send(False)
 def do_GET(self): self.send(True)
 def send(self,body):
  offset=int(self.headers.get('Range','bytes=0-').split('=')[-1].split('-')[0] or '0')
  self.send_response(206 if 'Range' in self.headers else 200)
  if 'Range' in self.headers:self.send_header('Content-Range',f'bytes {offset}-{len(data)-1}/{len(data)}')
  self.send_header('Content-Type','video/mp4')
  self.send_header('Content-Length',str(len(data)-offset));self.end_headers()
  if body:self.wfile.write(data[offset:])
server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler)
threading.Thread(target=server.serve_forever,daemon=True).start()
os.environ['VIDO_FIXTURE']=f'http://127.0.0.1:{server.server_port}/fixture-sample.mp4'
raise SystemExit(subprocess.call(['cargo','test','--locked','--release','fixture_','--','--ignored','--test-threads=2']))
