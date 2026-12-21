// B99. Draw the skyline once, then animate the rain and server-owned avatars.
const W = 500, H = 280;
const colors = ['#ffd176','#71eada','#fc8f97','#bd9dff','#88cfff'];
function pixel(c,x,y,w,h,color) {
  c.fillStyle=color;
  c.fillRect(Math.round(x),Math.round(y),w,h);
}
function circle(c,x,y,r,color) {
  c.fillStyle=color;
  c.beginPath(); c.arc(x,y,r,0,Math.PI*2); c.fill();
}
function glow(c,x,y,r,color) {
  const g=c.createRadialGradient(x,y,0,x,y,r);
  g.addColorStop(0,color);g.addColorStop(1,'transparent');
  pixel(c,x-r,y-r,2*r,2*r,g);
}
function scenery() {
  const canvas=document.createElement('canvas');
  canvas.width=W;canvas.height=H;
  const c=canvas.getContext('2d');
  let seed=589;
  const rand=()=> (seed=seed*16807%2147483647)/2147483647;
  const sky=c.createLinearGradient(0,0,0,140);
  sky.addColorStop(0,'#171e44');sky.addColorStop(.7,'#575d95');sky.addColorStop(1,'#cd878f');
  pixel(c,0,0,W,H,sky);
  glow(c,349,42,70,'#aad9fc65');
  circle(c,349,42,17,'#fff4c9');circle(c,343,37,16,'#454e82');
  for(let i=0;i<100;i++) pixel(c,rand()*W,rand()*85,1,1,'#bfccff90');
  for(let layer=0;layer<3;layer++){
    for(let x=-4;x<W;){
      const w=12+Math.floor(rand()*30), y=36+Math.floor(rand()*54)+layer*22;
      const color=['#464f80','#303b68','#1b274b'][layer];
      pixel(c,x,y,w,160-y,color);
      pixel(c,x+3,y-5,8,6,color);
      if(rand()>.5){pixel(c,x+7,y-19,1,18,color);pixel(c,x+7,y-20,1,2,'#ff8985')}
      for(let j=4;j<w-2;j+=5) for(let k=y+4;k<150;k+=6){
        if(rand()<.5) pixel(c,x+j,k,2,3,rand()<.15?'#ffd29bca':'#94dafa45');
      }
      x+=w+Math.floor(rand()*4);
    }
  }
  const floor=c.createLinearGradient(0,147,0,280);
  floor.addColorStop(0,'#42587a');floor.addColorStop(1,'#141e3a');
  pixel(c,0,147,W,140,floor);
  for(let y=148,j=0;y<280;y+=11,j++){
    pixel(c,0,y,W,1,'#0e163169');
    for(let x=(j%2)*22;x<W;x+=44)pixel(c,x,y,1,11,'#0e163147');
  }
  for(let x=0;x<W;x+=17)pixel(c,x,127,2,21,'#0f1b36');
  pixel(c,0,126,W,3,'#121d35');pixel(c,0,126,W,1,'#8293b7');
  pixel(c,0,145,W,4,'#101e36');
  for(let i=0;i<600;i++)pixel(c,rand()*500,150+rand()*130,1+rand()*13,1,'#90cfff24');
  for(const x of [64,435]){
    pixel(c,x-2,76,4,82,'#0b172e');
    pixel(c,x-6,152,12,7,'#0b172e');
    pixel(c,x-5,70,10,13,'#fed590');
    pixel(c,x-8,67,16,3,'#101930');
    pixel(c,x-5,64,10,3,'#101930');
    pixel(c,x-2,61,4,3,'#101930');
    pixel(c,x-7,83,14,3,'#101930');
    glow(c,x,76,49,'#ffb764a0');glow(c,x,170,56,'#ffc37e4a');
    for(let i=0;i<68;i++)pixel(c,x+rand()*20-11,160+rand()*119,rand()*7+1,1,'#ffcf8164');
  }
  for(let x=65;x<435;x++){
    const y=81+24*Math.sin((x-65)*Math.PI/370);
    pixel(c,x,y,1,1,'#152038');
    if(x%23===0){
      pixel(c,x,y,1,5,'#162035');pixel(c,x-1,y+4,3,4,'#fff1ba');glow(c,x,y+6,10,'#ffb96099');
    }
  }
  for(const [x,y] of [[15,156],[37,164],[115,148],[381,147],[468,154],[488,168],[10,264],[488,275]]){
    pixel(c,x-12,y-14,24,16,'#1c2441');pixel(c,x-14,y-16,28,4,'#745675');
    for(let i=0;i<70;i++){
      const dx=rand()*31-15;
      pixel(c,x+dx,y-17-rand()*19+Math.abs(dx)*.5,4,5,['#0e293a','#1e4954','#32746b','#489c83'][i%4]);
    }
  }
  return canvas;
}
export function scene(canvas){
  const c=canvas.getContext('2d'), bg=scenery();
  const still=matchMedia('(prefers-reduced-motion: reduce)').matches;
  c.imageSmoothingEnabled=false;
  c.scale(2,2);
  const positions=new Map();
  const project=(a)=>[Math.round(27+a.x*.446),Math.round(162+a.y*.19)];
  return (time,people,objects,me)=>{
    c.drawImage(bg,0,0);
    for(const item of objects.values()){
      const [px,y]=project(item);
      const x=item.kind==='flower'?px+13:px;
      if(item.kind==='splash'){
        c.strokeStyle='#94e7ff99';c.beginPath();c.ellipse(x,y,9,3,0,0,Math.PI*2);c.stroke();
      }else{
        pixel(c,x,y-7,1,8,'#76dfa4');pixel(c,x-3,y-4,3,2,'#56ba8c');
        circle(c,x,y-8,4,item.kind==='flower'?'#ff93be':'#8ccfff');
        pixel(c,x-1,y-9,3,3,'#fff4a5');
      }
    }
    for(const id of positions.keys()) if(!people.has(id))positions.delete(id);
    for(const a of [...people.values()].sort((a,b)=>a.y-b.y)){
      const [tx,ty]=project(a);
      const pos=positions.get(a.id)??[tx,ty];
      const k=still?1:.45;
      pos[0]+=(tx-pos[0])*k;pos[1]+=(ty-pos[1])*k;positions.set(a.id,pos);
      const x=Math.round(pos[0]),y=Math.round(pos[1]), color=a.id===me?colors[0]:colors[1+a.id%4];
      pixel(c,x-9,y-1,19,3,'#08172d80');
      if(a.hp){
        pixel(c,x-4,y-6,3,6,'#09132a');pixel(c,x+2,y-6,3,6,'#09132a');
        pixel(c,x-5,y-14,11,10,color);pixel(c,x-4,y-20,9,8,'#ffddbc');
        pixel(c,x-2,y-16,1,2,'#291d38');pixel(c,x+2,y-16,1,2,'#291d38');
        pixel(c,x+6,y-21,1,12,'#b6c5d8');
        const widths=[3,7,10,12,14,15];
        widths.forEach((w,i)=>{
          pixel(c,x-w,y-30+2*i,w*2+1,2,color);
          pixel(c,x+Math.floor(w/2),y-30+2*i,Math.ceil(w/2)+1,2,'#57224744');
        });
        pixel(c,x-6,y-27,4,2,'#ffffffb0');pixel(c,x-1,y-32,3,2,'#132242');
      }
      pixel(c,x-10,y-38,21,3,'#10172b');pixel(c,x-10,y-38,Math.ceil(a.hp*.21),3,color);
      if(a.id===me){pixel(c,x-3,y-46,7,2,color);pixel(c,x-2,y-44,5,2,color);pixel(c,x-1,y-42,3,1,color);}
      if(!still && time-a.hitAt<350)glow(c,x,y-12,25,'#b1ffff');
    }
    if(!still) for(let i=0;i<170;i++){
      const y=(i*89+time*(.09+i%4*.02))%290;
      const x=(i*155.51-y*.12+500)%500;
      pixel(c,x,y,1,3+i%5,'#c1e8ff42');
    }
  };
}
