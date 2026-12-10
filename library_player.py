"""Local host for an official, visible YouTube iframe. No media extraction/downloads."""
import json,re,threading
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit,parse_qs

HTML='''<!doctype html><html lang="ko"><meta charset="utf-8"><meta name="referrer" content="strict-origin-when-cross-origin"><style>html,body,#player{margin:0;width:100%;height:100%;background:#151a18;overflow:hidden}</style><div id="player"></div><script>
let player;const video=VIDEO_ID,start=START,end=END;
function report(){if(!player||!player.getPlayerState)return;if(end>start&&player.getCurrentTime()>=end)player.pauseVideo();console.log('HANRORO_STATE:'+JSON.stringify({playing:player.getPlayerState()===1,position:Math.max(0,Math.round((player.getCurrentTime()-start)*1000)),duration:Math.round(((end>start?end:player.getDuration())-start)*1000)}));}
function onYouTubeIframeAPIReady(){player=new YT.Player('player',{videoId:video,width:'100%',height:'100%',playerVars:{playsinline:1,autoplay:1,start:start,end:end||undefined,origin:location.origin},events:{onReady:e=>{e.target.playVideo();report();},onStateChange:report,onError:e=>console.log('HANRORO_ERROR:'+e.data)}});}
function control(action,value){if(!player)return;if(action==='toggle'){if(player.getPlayerState()===1)player.pauseVideo();else {if(end>start&&player.getCurrentTime()>=end)player.seekTo(start,true);player.playVideo();}}if(action==='seek')player.seekTo(start+value*((end>start?end:player.getDuration())-start),true);report();}
setInterval(report,250);setTimeout(()=>{if(!player)console.log('HANRORO_ERROR:network')},12000);
</script><script src="https://www.youtube.com/iframe_api"></script></html>'''

class PlayerHost:
    def __init__(self):
        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                u=urlsplit(self.path);match=re.fullmatch('/player/([A-Za-z0-9_-]{11})',u.path)
                if not match:self.send_error(404);return
                try:start=max(0,min(86400,int(parse_qs(u.query).get('start',['0'])[0])))
                except ValueError:self.send_error(400);return
                try:end=max(0,min(86400,int(parse_qs(u.query).get('end',['0'])[0])))
                except ValueError:self.send_error(400);return
                page=HTML.replace('VIDEO_ID',json.dumps(match[1])).replace('START',str(start)).replace('END',str(end)).encode()
                self.send_response(200);self.send_header('Content-Type','text/html; charset=utf-8');self.send_header('Content-Length',str(len(page)));self.send_header('Referrer-Policy','strict-origin-when-cross-origin');self.end_headers();self.wfile.write(page)
            def log_message(self,*args):pass
        self.server=ThreadingHTTPServer(('127.0.0.1',0),Handler);self.thread=threading.Thread(target=self.server.serve_forever,daemon=True);self.thread.start()
    def url(self,video,start=0,end=0):
        if not re.fullmatch('[A-Za-z0-9_-]{11}',video):raise ValueError('재생 주소가 올바르지 않습니다.')
        return f'http://127.0.0.1:{self.server.server_port}/player/{video}?start={int(start)}&end={int(end)}'
    def close(self):self.server.shutdown();self.server.server_close()
