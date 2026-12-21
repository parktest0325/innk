// B99, B101. The world is joined only on this public landing page.
import {scene} from './scene.js';
import {advanceWorld, gardenCodec} from './world.js';
const canvas=document.querySelector('#garden');
const status=document.querySelector('#status'), hp=document.querySelector('#hp');
const place=document.querySelector('#place'), attack=document.querySelector('#attack');
const hint=document.querySelector('#hint'), help=hint.textContent;
const paint=scene(canvas);
const protocol=canvas.dataset.protocol;
const client=protocol==='innk.world.v2'?await import('/_world/client.js'):null;
let codec;
const people=new Map(), objects=new Map();
let me, socket, retry, tipTimer, frame, last=0, nextMove=0;
function tip(text){
  hint.textContent=text;
  clearTimeout(tipTimer);
  tipTimer=setTimeout(()=>hint.textContent=help,2400);
}
function render(t){
  if(t-last>32){
    advanceWorld(people,t);
    paint(t,people,objects,me);
    last=t;
  }
  frame=requestAnimationFrame(render);
}
function update(msg){
  if(msg.type==='welcome'){
    me=msg.id;
    people.clear();
    objects.clear();
    status.dataset.online='';
  }
  const receivedAt=performance.now();
  for(const player of msg.players){
    player.receivedAt=receivedAt;
    people.set(player.id,player);
  }
  for(const id of msg.left??[])people.delete(id);
  for(const item of msg.objects??msg.added??[])objects.set(item.id,item);
  for(const id of msg.removed??[])objects.delete(id);
  for(const [source,target] of msg.hits??[]){
    const player=people.get(target);
    if(player)player.hitAt=performance.now();
    if(target===me)tip(player?.hp?'물이 튀었어요!':'3초 뒤에 다시 만나요.');
    if(source===me)tip('명중! 바닥에 물결이 남았어요.');
  }
  const self=people.get(me);
  status.textContent='접속 중 · '+people.size+'명';
  hp.textContent='♥'.repeat(Math.ceil(self.hp/25))+'♡'.repeat(4-Math.ceil(self.hp/25));
  hp.setAttribute('aria-label','체력 '+self.hp);
  place.disabled=attack.disabled=!self.hp;
}
function connect(){
  const url=new URL('/_world/'+encodeURIComponent(canvas.dataset.room),location.href);
  url.protocol=location.protocol==='https:'?'wss:':'ws:';
  // Pre-schema preview servers only speak JSON.
  codec=client?gardenCodec(new client.WorldCodec()):{encode:JSON.stringify,decode:JSON.parse};
  socket=client?new WebSocket(url,client.protocol):new WebSocket(url);
  socket.binaryType='arraybuffer';
  socket.onmessage=event=>{
    const msg=codec.decode(event.data);
    if(msg)update(msg);
  };
  socket.onclose=()=>{
    people.clear();
    delete status.dataset.online;
    status.textContent='다시 연결 중';
    hp.textContent='';
    place.disabled=attack.disabled=true;
    retry=setTimeout(connect,3000+Math.random()*2000);
  };
}
function send(data){
  if(socket.readyState===WebSocket.OPEN && people.get(me)?.hp)socket.send(codec.encode(data));
}
function move(x,y){
  if(performance.now()<nextMove)return;
  nextMove=performance.now()+75;
  send({type:'move',x:Math.round(Math.max(0,Math.min(1000,x))),y:Math.round(Math.max(0,Math.min(560,y)))});
}
canvas.addEventListener('click',event=>{
  const box=canvas.getBoundingClientRect();
  move(((event.clientX-box.left)/box.width*500-27)/.446,((event.clientY-box.top)/box.height*280-162)/.19);
});
place.onclick=()=>send({type:'place'});
attack.onclick=()=>{
  const p=people.get(me);
  if(!p)return;
  let nearest, distance=161;
  for(const other of people.values()){
    if(!other.hp||other===p)continue;
    const d=Math.hypot(p.x-other.x,p.y-other.y);
    if(d<distance){nearest=other;distance=d;}
  }
  if(!nearest||distance>160)return tip('다른 우산 가까이에서 시도해 보세요.');
  send({type:'attack',target:nearest.id});
};
window.addEventListener('keydown',e=>{
  const p=people.get(me);
  if(!p||e.ctrlKey||e.altKey||e.metaKey||e.target.matches('input,textarea,a') || (e.code==='Space' && e.target.matches('button')))return;
  const dir={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key];
  if(dir)move(p.x+dir[0]*90,p.y+dir[1]*90);
  else if(e.code==='KeyF'&&!e.repeat)place.click();
  else if(e.code==='Space'&&!e.repeat)attack.click();
  else return;
  e.preventDefault();
});
window.addEventListener('pagehide',()=>{
  clearTimeout(retry);
  socket.onclose=null;
  socket.close();
  cancelAnimationFrame(frame);
});
window.addEventListener('pageshow',e=>{if(e.persisted){connect();render(0);}});
connect();
render(0);
