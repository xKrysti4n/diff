// Procedural 168x540 Bayer-dithered pixel-art landscapes for all 13 Runeterra regions.
/* eslint-disable */
const clamp=(x,lo=0,hi=1)=>Math.min(hi,Math.max(lo,x))
const mix=(a,b,t)=>a+(b-a)*t
// A matching pair of 168x540 pixel panels for each landscape. No network or animation loop.
export function drawRegionLandscape(canvas,region,east,cover=false){
  const W=168,H=540,c=canvas.getContext('2d',{willReadFrequently:true})
  canvas.width=W;canvas.height=H
  let seed=east?9527:3359
  const rand=()=>((seed=seed*16807%2147483647)/2147483647),r=n=>Math.floor(rand()*n)
  const {sin,cos,abs,round,PI,pow,sqrt}=Math,tau=PI*2
  const pt=(x,y)=>[x,y], at=(x,y,r,a)=>[x+cos(a)*r,y+sin(a)*r]
  const col=(s)=>typeof s==='string'?'#'+s:s
  function grad(x,y,X,Y,...colors){
    const g=c.createLinearGradient(x,y,X,Y)
    colors.forEach((v,i)=>g.addColorStop(i/(colors.length-1),col(v)))
    return g
  }
  const vert=(a,b,...s)=>grad(0,a,0,b,...s)
  const rect=(x,y,w,h,t)=>{c.fillStyle=col(t);c.fillRect(round(x),round(y),round(w),round(h))}
  const dot=(x,y,t)=>rect(x,y,1,1,t)
  const oval=(x,y,rx,ry,t)=>{c.fillStyle=col(t);c.beginPath();c.ellipse(x,y,Math.max(0,rx),Math.max(0,ry),0,0,tau);c.fill()}
  const disk=(x,y,n,t)=>oval(x,y,n,n,t)
  const ring=(x,y,n,t,b=1)=>{c.strokeStyle=col(t);c.lineWidth=b;c.beginPath();c.arc(x,y,n,0,tau);c.stroke()}
  const poly=(t,...pts)=>{c.beginPath();pts.forEach(([x,y])=>c.lineTo(x,y));c.fillStyle=col(t);c.closePath();c.fill()}
  const path=(t,b,...pts)=>{c.beginPath();pts.forEach(([x,y])=>c.lineTo(x,y));c.lineWidth=b;c.strokeStyle=col(t);c.stroke()}
  const arc=(t,b,x,y,a,h,X,Y)=>{c.beginPath();c.moveTo(x,y);c.quadraticCurveTo(a,h,X,Y);c.lineWidth=b;c.strokeStyle=col(t);c.stroke()}
  const glow=(x,y,n,t,alpha=.72,sy=1)=>{
    c.save();c.translate(x,y);c.scale(1,sy);c.globalAlpha=alpha
    const g=c.createRadialGradient(0,0,0,0,0,n);g.addColorStop(0,col(t));g.addColorStop(1,col(t+'00'))
    rect(-n,-n,n*2,n*2,g);c.restore()
  }
  function shine(x,y,n,t,core='fff7dc'){
    glow(x,y,5*n,t,.8)
    poly(t,[x,y-2*n],[x+.25*n,y-.28*n],[x+1.6*n,y],[x+.25*n,y+.23*n],[x,y+n*2],[x-n*.22,y+.23*n],[x-n*1.6,y],[x-n*.23,y-.3*n])
    disk(x,y,n*.41,core)
  }
  function stars(num,ceil,t='c4caed'){
    for(let i=0;i<num;i++){
      const x=r(W),y=r(ceil)
      if(i%42===0)shine(x,y,1.3,t)
      else dot(x,y,t+['43','66','99','cc'][r(4)])
    }
  }
  function birds(x,y,count,t){
    for(let i=0;i<count;i++){
      const a=x+r(36),b=y+r(19),l=1+r(3)
      path(t,.85,[a-l,b-1],[a,b+1],[a+l,b-2])
    }
  }
  function streaks(y,n,t){
    for(let i=0;i<n;i++)rect(r(194)-40,y+r(50),3+r(53),1,t)
  }
  function ridge(pts,color,rough=3){
    const arr=[]
    for(let i=1;i<pts.length;i++){
      const [x,y]=pts[i-1],[X,Y]=pts[i]
      for(let j=x;j<X;j++)arr.push([j,y+(Y-y)*(j-x)/(X-x)+rough*(rand()-.5+sin(j*.37)*.5)])
    }
    poly(color,...arr,[W,H],[0,H])
    return arr
  }
  function pine(x,y,h,t){
    rect(x-1,y-h,2,h,t)
    for(let i=1;i<h;i+=1+rand()*2){
      const w=i*.18*(.52+rand()*.65)
      poly(t,[x,y-h+i-5],[x+w,y-h+i+3],[x,y-h+i+2],[x-w,y-h+i+5])
    }
  }
  function reflection(y,t,shimmer){
    const source=document.createElement('canvas')
    source.width=W;source.height=H;source.getContext('2d').drawImage(canvas,0,0)
    for(let j=y;j<H;j++){
      const jitter=round((rand()-.5)*(3+(j-y)*.16))
      c.drawImage(source,0,round(y-1-(j-y)*1.04),W,1,jitter,j,W,1)
    }
    rect(0,y,W,H-y,vert(y,H,t+'48',t+'df','080912'))
    for(let i=0;i<380;i++)rect(r(W),y+r(H-y),1+r(15),1,shimmer+'56')
  }

  // Common details for the atlas
  function pose(x,y,s,fn){
    c.save();c.translate(x,y);c.scale(s,s);fn();c.restore()
  }
  function gem(x,y,w,h,t){
    poly(t,[x,y-h],[x+w,y],[x,y+h],[x-w,y])
  }
  function clouds(y,n,t,s=1){
    for(let i=0;i<n;i++){
      const x=r(W),h=y-22+r(46),w=(11+r(39))*s
      oval(x,h,w,1+w*.045,t)
      for(let j=0;j<8;j++){
        const d=(rand()-.5)*w*1.52
        oval(x+d,h,w*.14+r(4),(.5+rand()*.45)*(w*.26-abs(d)*.24),t)
      }
    }
  }
  function sparkles(y,n,t,deep=145){
    for(let j=0;j<n;j++){let x=r(W),h=y+r(deep);if(j%12===0)shine(x,h,1.35,t);else rect(x,h,1+r(2),1,t+['a7','ea','66'][r(3)])}
  }
  function standing(x,y,h,t){
    rect(x-1,y-h,3,h,t);disk(x,y-h,h*.15,t);path(t,2,[x-2,y],[x,y-h*.6],[x+2,y])
  }
  function flags(x,y,s,t,hi){
    pose(x,y,s,()=>{
      rect(-1,0,2,43,'372139');gem(0,0,2,5,hi)
      poly(t,[1,4],[12,3],[24,7],[37,5],[27,11],[31,14],[19,15],[9,12],[0,14])
      path(hi,.9,[1,4],[12,3],[24,7],[37,5])
    })
  }
  function fire(x,y,n,o='ff5719',b='ffb64f'){
    glow(x,y-n,n*4,o,.52)
    for(let i=0;i<34;i++){
      let d=(rand()-.5)*n
      const h=rand()*(n*2-abs(d)*2)
      poly(i%2?o:b,[x+d-1,y],[x+d-h*.07,y-h*.6],[x+d+h*.05,y-h],[x+d+2,y])
    }
    glow(x,y,n*1.2,b,1)
  }
  function block(x,y,w,h,t1,t2){
    rect(x,y,w,h,t1);poly(t2,[x,y],[x+w,y],[x+w-2,y+2],[x+2,y+2],[x+2,y+h],[x,y+h])
  }
  function rope(x,y,X,Y,bow,t,b=1){arc(t,b,x,y,(x+X)/2,(y+Y)/2+bow*2,X,Y)}
  function pair(fn){for(let d of [-1,1]){c.save();c.scale(d,1);fn(d);c.restore()}}
  function curtain(y,col){rect(0,y,W,H-y,vert(y,H,col+'00',col))}


  if(region==='Freljord'){
    const ink='0a1125',ice='87eaff'
    rect(0,0,W,H,vert(0,390,'090d26','132d59','316b95','a1cce1','557cac'))
    for(let j=0;j<3;j++)for(let x=0;x<W;x++){
      const dx=east?x+168:x,y=130+28*sin(dx*.037+j*.36)+34*cos(dx*.013)+j*12+sin(dx*.11)*6
      const a=['6c96ff','36f7ce','51fcda'][j]
      const h=50+r(59)
      path(vert(y-h,y+5,a+'00',a+'32',a+['80','ea','7b'][j],a+'00'),1.7,[x+19,y-h],[x,y])
    }
    stars(246,219,'ceefff')
    if(!east){
      glow(51,84,38,'bad9ff',.51);disk(51,84,15,'e5f7ff');disk(57,78,15,'233c67')
      shine(78,57,2.4,'e0fcff')
    }
    function peak(x,y,w,h,t){
      const rock=vert(y,y+h,t,'537aa5'),snow=vert(y,y+h*.54,'d0eeff','639ac8')
      poly(rock,[x-w,y+h],[x-w*.41,y+h*.49],[x-w*.25,y+h*.42],[x,y],[x+w*.21,y+h*.28],[x+w*.41,y+h*.4],[x+w,y+h])
      poly(snow,[x-w*.54,y+h*.62],[x-w*.25,y+h*.42],[x,y],[x+w*.27,y+h*.32],[x+w*.09,y+h*.2],[x+w*.05,y+h*.39],[x-w*.09,y+h*.22],[x-w*.22,y+h*.62],[x-w*.24,y+h*.46])
      poly('10254d91',[x,y],[x+w*.10,y+h*.47],[x+w*.05,y+h*.43],[x+w*.38,y+h*.88],[x+w*.47,y+h*.75],[x+w*.9,y+h],[x+w,y+h],[x+w*.41,y+h*.4],[x+w*.21,y+h*.28])
      for(let j=0;j<55;j++){let k=rand()*.61+.18,d=rand()*k*.67,l=5+r(13);path('a0dfff51',.7,[x-w*d,y+h*k],[x-w*d-l*.35,y+h*k+l])}
    }
    for(let x=0;x<220;x+=26)peak(x,186+r(54),46,115,'6c94b0')
    peak(east?38:81,east?173:159,71,160,'284776');peak(east?135:10,185,69,137,'1c3761')
    clouds(276,18,'c0e0fc2b')
    ridge([[0,278],[37,305],[77,312],[115,298],[169,272]],'243c64')
    for(let i=0;i<86;i++){const x=r(W),y=319-abs(x-80)*.37;pine(x,y,7+r(22),'1b3454')}
    rect(0,318,W,222,vert(318,475,'77a6c4','345d88','09132a'))
    for(let i=0;i<220;i++)rect(r(W),317+r(130),1+r(19),1,'b6dafe5e')
    if(!east){
      for(let i=0;i<3;i++){
        const x=99+i*22
        poly('1b2b48',[x,320],[x+4,277-r(22)],[x+7,280],[x+9,322]);rect(x,301,7,5,'ffdca1')
      }
      ridge([[0,320],[72,331],[118,358],[170,383]],'1b2b4a')
      for(let i=0;i<32;i++)pine(r(46),325+r(20),18+r(69),'142841')
      function lodge(x,y,s){pose(x,y,s,()=>{
        rect(-33,-39,64,39,'14223b')
        for(let i=-29;i<30;i+=8){rect(i,-29,3,18,'df8141');glow(i,-20,7,'ff9444',.6)}
        poly(ink,[-46,-32],[-8,-67],[9,-88],[7,-68],[45,-32],[22,-35],[0,-58],[-23,-31])
        path('bfdcee',3,[-46,-32],[-10,-61],[6,-81])
        path('7196ba',3,[45,-32],[9,-63],[-8,-84]);path('0d1729',6,[-43,-27],[-7,-58],[10,-80],[7,-89])
        path(ink,6,[43,-27],[7,-58],[-10,-80],[-7,-89])
        rect(-10,-35,20,36,ink);rect(-6,-30,12,30,'ffa950');glow(0,-16,23,'ff9644',.75)
        gem(0,-46,5,7,'e6b465');gem(0,-46,3,5,ink)
        for(let i=0;i<7;i++)rect(-17-i,-2+i*3,34+i*2,2,'91bedd')
      })}
      lodge(101,336,.43);lodge(61,350,1.02)
      for(let x of [19,95]){rect(x,325,2,37,ink);fire(x,328,5)}
    }else{
      ridge([[0,407],[80,364],[113,345],[169,305]],'172942')
      for(let i=0;i<21;i++)pine(146+r(24),337+r(20),32+r(100),'112141')
      pose(108,363,1,()=>{
        poly('172a49',[-37,0],[-27,-32],[-19,-122],[0,-145],[22,-115],[30,-36],[44,0])
        poly('38638c',[-37,-2],[-27,-32],[-19,-122],[0,-145],[-10,-111],[-14,-42])
        path('bdeaff',2.4,[-20,-119],[0,-145],[14,-126]);path('5687af',2,[0,-138],[17,-113],[25,-46])
        for(let s of [1,-1])path('597d96',2,[s*24,-28],[s*18,-48],[s*12,-58],[s*12,-102],[0,-121])
        glow(0,-78,34,'27c6ff',.8,1.6)
        pair(()=>{path(ice,2,[0,-117],[8,-90],[0,-65],[7,-54],[0,-34]);path(ice,2,[0,-78],[12,-93],[9,-102])})
        path('ddfdff',2,[0,-110],[0,-42]);shine(0,-78,3,'7affff')
      })
      for(let i=0;i<19;i++){const x=53+r(109),y=379-abs(60-x)*.31+r(17),s=7+r(26);gem(x,y,6,s,'377f9f');poly('99e6fa',[x-6,y],[x,y-s],[x,y+3])}
    }
    for(let j=0;j<3;j++){
      const y=380+j*36,d=(east?-1:1)*12
      const arr=ridge([[0,y-2*d],[53,y-d],[117,y+1.4*d],[169,y+1.6*d]],vert(y-27,y+30,'446492','0b1630'),4)
      path('97ccea',1.25,...arr)
      for(let i=0;i<14;i++){const x=east?135+r(44):r(38);pine(x,y+47,r(115),j?'0b1229':'142341')}
    }
    sparkles(183,180,'d6faff',304);curtain(422,'080913')
  }


  if(region==='Noxus'){
    const ink='100d18',metal='34202a'
    rect(0,0,W,H,vert(0,380,'100e17','461121','b22828','f68c46','521421'))
    for(let i=0;i<38;i++)glow(r(W),r(253),9+r(59),'330e19',.58,.44)
    if(!east){
      glow(64,117,87,'ef341a',.91)
      ring(64,117,33,'ff4027',6);disk(64,117,31,'250e1a')
      ring(64,117,32,'ff9962',1.8);shine(36,134,3,'ff7236')
    }
    streaks(96,36,'390e2260');clouds(154,12,'4f132276')
    birds(east?93:7,151,7,ink);birds(east?24:87,191,8,ink)
    for(let i=0;i<3;i++){
      const p=i?'491726':'78202a'
      for(let x=0;x<183;x+=7){
        const y=233+42*i+r(63)
        rect(x,y,10,102,p);poly(p,[x,y],[x+10,y-34-r(16)],[x+10,y])
        rect(x+2,y+5,1,6,'db5531')
      }
    }
    function turret(x,y,h,w){
      pose(x,y,1,()=>{
        poly(ink,[-w*1.52,h],[-w,0],[-w*1.3,-w*2],[0,-w*.5],[w*1.28,-w*2],[w,0],[w*1.5,h])
        poly('321423',[0,h],[0,-w*.5],[w*1.28,-w*2],[w,0],[w*1.5,h])
        path('9f3430',1,[-w*1.3,-w*2],[0,-w*.45],[w*1.3,-w*2])
        for(let i=-1;i<=1;i++)for(let j=7;j<h;j+=22)rect(w*i*.55,j,1,6+r(9),r(2)?'ff5d2f':'a62b29')
        gem(0,-w,1,6,'ffc069')
      })
    }
    rect(0,345,168,195,vert(345,432,metal,ink))
    if(!east){
      turret(64,176,175,15)
      poly(ink,[55,158],[63,97],[74,158]);gem(64,142,1.3,25,'c83323')
      for(let d of [-1,1]){
        turret(64+d*27,211,148,11);turret(64+d*48,258,109,9)
        path(ink,6,[64+d*27,224],[64,209],[64,237],[64+d*48,268])
        flags(62+d*49,210,.56,'ae151f','ea5a33')
      }
      turret(64,247,99,19)
      rect(0,301,142,73,ink)
      for(let i=0;i<140;i+=7)rect(i,295,4,8,ink)
      path('af3329',2,[0,302],[47,302],[64,282],[81,302],[150,302])
      poly(vert(295,371,'651527','fa4825','ffad48'),[45,368],[49,318],[64,299],[79,318],[83,368])
      for(let i=-2;i<3;i++)rect(63+i*5,317-6+abs(i)*4,2,43-abs(i)*6,ink)
      glow(64,355,36,'ff541b',.85)
      for(let j=0;j<20;j++){rect(40-j,356+j*3,48+j*2,3,metal);rect(40-j,356+j*3,48+j*2,1,'b63b2c')}
      for(let x of [30,98]){rect(x-4,328,8,66,ink);fire(x,329,8)}
    }else{
      turret(40,284,100,14);turret(149,219,185,20)
      for(let i=0;i<2;i++)rope(-4,i*6+64,167,i*6+24,63,ink,2)
      for(let i=0;i<29;i++){let t=i/28;ring(t*168,64-40*t+252*t*(1-t),3,ink,1.6)}
      rect(101,76,6,300,ink);gem(104,75,7,22,ink)
      path('9e4943',1.5,[98,75],[104,53],[110,75])
      rect(52,119,107,6,ink);rect(52,119,107,1,'ae5651')
      for(let x=66;x<146;x+=13)rect(x,116,7,19,'4c1d27')
      poly(grad(63,0,145,0,'550d19','bf1424','8c0b21','bb1825','4b0d1b'),[63,127],[144,127],[144,265],[136,297],[131,270],[126,313],[122,288],[103,325],[87,299],[83,275],[76,310],[64,285])
      path('df5834',1,[69,128],[69,268],[104,316],[137,265],[137,128])
      pose(104,203,1,()=>{
        gem(0,2,23,48,'460e17')
        pair(()=>{
          poly('ebae78',[1,-41],[7,-29],[4,8],[21,-16],[25,-32],[24,-3],[6,20],[0,42],[1,9])
          poly('cf7950',[10,4],[26,1],[19,12],[12,11],[8,22])
        });gem(0,1,3,12,'fff4bf')
      })
      const raven=(x,y,s)=>pose(x,y,s,()=>{poly(ink,[-2,1],[-12,-11],[-28,-16],[-16,-6],[-23,-6],[-12,0],[-4,2],[-1,8],[4,6],[1,1],[16,-6],[10,-6],[22,-18],[9,-13],[0,-3]);disk(0,-2,2,ink)})
      raven(52,155,.53);raven(74,76,.84);raven(40,92,.35)
      rect(0,365,168,158,ink)
      for(let x of [64,142]){block(x-9,353,18,43,ink,metal);poly(ink,[x-16,336],[x+16,336],[x+6,362],[x-6,362]);fire(x,337,17)}
    }
    for(let i=0;i<41;i++){
      const x=r(W),y=405+r(89),h=29+r(76)
      standing(x,y,27,ink);path(ink,2,[x,y],[x+9,y-h]);gem(x+9,y-h,3,8,ink)
    }
    ridge([[0,417],[78,437],[169,408]],'090a11',8);curtain(400,'09090b');sparkles(279,162,'ff7733',220)
  }


  if(region==='Demacia'){
    rect(0,0,W,H,vert(0,370,'15264c','407fb8','9bd1e7','ffdeab','567aa4'))
    const blue='15376a',gold='f7c769',tow='314771'
    clouds(111,13,'fff3d94b');clouds(184,23,'ffeccd68');clouds(203,9,'fff6d8ad')
    if(!east){glow(103,147,51,'ffdb87',.9);disk(103,147,16,'fff5ca');shine(103,147,9,'fff8dc')}
    for(let i=0;i<5;i++){const x=east?109-i*28:103+i*27;poly('fff9c828',[x,115],[x+5,114],[x-85,340],[x-121,350])}
    birds(east?77:12,113,8,'274067')
    for(let x=0;x<180;x+=13){let y=223+r(40);rect(x,y,11,101,'788bb0');poly('5c78a6',[x-2,y],[x+5,y-34],[x+13,y])}
    function tower(x,y,w,b){
      const ivory=grad(x-w,0,x+w,0,'506897','a3b7ce','f8eaca','ffefd3')
      rect(x-w,y,w*2,b-y,ivory)
      poly(blue,[x-w-3,y],[x-w*.5,y-w*1.6],[x,y-w*4],[x+w*.43,y-w*1.74],[x+w+3,y])
      poly('3462a2',[x,y-w*4],[x+1,y],[x+w+3,y])
      path(gold,1,[x-w-3,y],[x,y-w*4],[x+w+3,y])
      rect(x-w-3,y,2*w+6,3,gold);rect(x-w-2,y+4,2*w+4,2,'80613b')
      for(let i=-1;i<=1;i++){let u=x+i*w*.6;rect(u-1,y+14,2,w*1.7,blue);gem(u,y+15,1.3,4,blue)}
      rect(x-w-1,y+w*2+18,2*w+2,3,'bd8b52')
      gem(x,y-w*4,2,7,gold)
    }
    for(let x=0;x<184;x+=19)tower(x,239+r(39),5+r(3),370)
    if(!east){
      flags(61,62,.93,blue,gold);tower(61,157,17,352)
      for(let x of [30,92]){flags(x,143,.62,blue,gold);tower(x,203,10,321)}
      for(let x of [8,111])tower(x,237,8,325)
      tower(61,239,21,355)
    }else{
      tower(46,235,12,362);tower(160,176,11,345)
      flags(159,108,.8,blue,gold)
      pose(102,229,1,()=>{
        rect(-10,-51,20,169,'4f6689');rect(-6,-51,13,170,'fae1ac')
        gem(0,-54,9,47,'efd395');gem(0,-55,4,35,'fff3d2')
        pair(()=>{
          for(let j=0;j<6;j++){
            const l=60-5*j,h=-95+j*16
            poly(j%2?'ebd4a3':'fff4d5',[9,4+j*5],[l-19,h+34],[l,h],[l-5,h+34],[16,21+j*5])
            path('ae8858',1.5,[l,h],[l-5,h+34],[16,21+j*5])
          }
        })
        poly('f0b858',[-25,-15],[0,-30],[25,-15],[19,19],[0,41],[-19,19])
        poly(blue,[-21,-13],[0,-25],[21,-13],[16,16],[0,35],[-16,16])
        gem(0,2,8,28,gold);gem(0,2,4,18,'fffadb');shine(0,2,4,'fff1aa')
        rect(-32,50,64,7,gold);rect(-29,57,58,27,tow)
      })
    }
    for(let y of [302,354]){
      rect(0,y,169,10,'d6c798');rect(0,y,169,2,'fff2b2')
      for(let i=0;i<180;i+=4)rect(i,y-5,1,5,blue)
      for(let i=0;i<180;i+=54){
        rect(i,y+10,9,108,tow);rect(i+6,y+10,3,106,'d0b998')
        arc(tow,9,i+4,y+59,i+30,y-31,i+58,y+59);arc(gold,1.4,i+4,y+54,i+30,y-36,i+58,y+54)
      }
    }
    reflection(381,'20315b','ffe9b7')
    for(let j=0;j<74;j++){const d=r(62),x=east?168-d:d,y=383+d*1.87+r(45)
      pine(x,y,15+r(91),j%3?'192b46':'26405a')
    }
    for(let i=0;i<32;i++){const d=r(91),x=east?168-d:d,y=399+d+r(42);oval(x,y,17,12,'111b30');for(let j=0;j<9;j++)rect(x+r(26)-13,y+r(7)-10,r(4),2,r(3)?'a7894b':'ffdd84')}
    curtain(397,'080e1a')
  }


  if(region==='Bilgewater'){
    const ink='13101d',hull='31212a',ropeC='331924'
    rect(0,0,W,H,vert(0,378,'10172b','305064','698682','f49a54','ec6140'))
    clouds(58,18,'13203765');clouds(139,15,'33485891');clouds(190,14,'f6a14a55')
    if(!east){glow(94,231,69,'ff9746',.72);disk(94,231,32,'ffdc8a');streaks(200,24,'ac454348')}
    birds(61,99,8,ink);birds(92,151,5,ink)
    for(let i=0;i<32;i++){
      const x=r(171),y=269+r(71)
      rect(x,y,1,100,'6b3130');rect(x-9,y+8,18,1,'6b3130')
      poly('673533ad',[x-9,y+10],[x+8,y+10],[x+12,y+27],[x-8,y+26])
    }
    function lantern(x,y,n){glow(x,y,5*n,'ff7533',.76);rect(x-n,y-n*1.6,n*2,n*3,'ffad4d');rect(x-1,y-n*1.3,2,n*2,'fff39c');rect(x-n-1,y-n*1.9,n*2+2,1,ink)}
    if(!east){
      pose(64,352,1,()=>{
        for(let x of [-23,21]){
          let y=x<0?-221:-167
          path(ink,3,[x,0],[x-5,y]);flags(x-5,y-23,.68,'a93522','eb8e53')
          for(let d of [-1,1])rope(x-4,y,x+d*41,-23,14,ink,.8)
          rope(-28,-209,16,-167,17,ink)
          for(let j=0;j<(x<0?3:2);j++){
            let a=x-4+j,b=y+18+j*48,w=16+j*6
            path(hull,3,[a-w-6,b],[a+w+6,b+1])
            const sail=grad(a-w,0,a+w,0,'73302b','af482e','8a3428','451d24')
            poly(sail,[a-w,b+1],[a+w,b+1],[a+w+6,b+22],[a+w+4,b+40],[a,b+35],[a-w-1,b+38],[a-w+4,b+19])
            path('e5783e',1,[a-w,b+1],[a+w,b+1],[a+w+6,b+22],[a+w+4,b+40])
            if(j===1&&x<0){
              disk(a+2,b+16,7,'e9cb8c');rect(a-2,b+20,8,5,'e9cb8c')
              for(let d of [-1,1]){disk(a+2+d*3,b+16,2,hull);path('f6cf84',1.8,[a+2+d*10,b+24],[a+2-d*10,b+31])}
            }
          }
        }
        path(hull,2,[34,-27],[82,-61])
        rect(-57,-56,31,34,hull)
        poly(ink,[-64,-54],[-33,-45],[-20,-30],[23,-27],[61,-49],[43,-13],[28,0],[-45,0])
        path('d28a43',2,[-60,-48],[-35,-42],[-21,-28],[23,-25],[61,-48])
        path('85412b',2,[-54,-25],[-20,-12],[24,-11],[51,-26])
        for(let i=0;i<11;i++){let x=i*9-47;rect(x,-18-(x*x*.005),4,4,'ff9c4a')}
        for(let x=-54;x<-32;x+=7)lantern(x,-49,1.8)
        lantern(48,-45,2)
      })
    }else{
      for(let j=0;j<13;j++){
        let x=38+r(106),y=334-j*11,w=11+r(15)
        rect(x+3,y+22,3,342-y,ink);rect(x+w-4,y+22,3,342-y,ink);rect(x,y,w,42,'462329');poly(ink,[x-4,y],[x+w*.43,y-17],[x+w+5,y])
        for(let a=3;a<w-1;a+=6)rect(x+a,y+5,3,7,r(2)?'ffb254':'e16427')
      }
      poly(hull,[82,291],[96,137],[119,137],[140,292])
      poly('1a1725',[110,137],[119,137],[140,292],[117,292])
      rect(95,99,25,38,ink);rect(99,108,17,22,'ffda7a')
      poly(ink,[85,101],[108,76],[129,101]);gem(108,76,2,14,'d69b58')
      poly(grad(0,0,110,0,'ffd65e00','fff4a777'),[7,92],[106,112],[106,124],[0,166])
      rect(85,134,45,6,ink);rect(87,133,40,1,'d18b4e')
      glow(105,117,43,'ffa73e',.86);shine(107,117,4,'fff1a1')
      for(let i=0;i<5;i++){rect(100,155+i*21,4,11,'c46432');rect(102,155+i*21,2,9,'ffd569')}
      for(let i=0;i<8;i++){let x=34+i*19;rect(x,301+r(12),5,55,ink)}
      rect(26,304,152,8,hull)
      pose(117,365,1,()=>{
        arc('10333b',18,-61,-7,-43,-85,8,-99)
        arc('10333b',14,8,-99,53,-111,48,-164)
        arc('16333b',9,48,-164,39,-194,22,-172)
        arc('15323d',4,22,-172,14,-154,32,-161)
        for(let i=0;i<26;i++){let t=i/26;disk(-55+61*t*t,-10-137*t+52*t*t,2,'ca714d')}
      })
      for(let i=0;i<4;i++){let x=48+31*i;rect(x,277,2,43,ink);lantern(x,281,2)}
    }
    reflection(355,'0d3043','f48844')
    for(let j=0;j<3;j++)rope(-12,10+j*3,181,east?51:7,j===0?36:20,ink,j+1)
    for(let j=0;j<9;j++){let t=(j+1)*.1;lantern(-12+t*193,12+t*(east?41:-3)+144*t*(1-t),1.3)}
    for(let i=0;i<10;i++){
      let x=east?182-i*11:-14+i*11,y=393+i*12
      rect(x-6,y-23,13,121,ink);oval(x,y-23,7,3,'73503c')
      if(i)rope(x+(east?11:-11),y-23,x,y-10,5,'a65d3b',2)
      if(i===2)lantern(x,y-31,3)
    }
    curtain(427,'090b15')
  }


  if(region==='Targon'){
    rect(0,0,W,H,vert(0,420,'0c0a23','2d1857','6253a2','ea93b2','433d84'))
    for(let i=0;i<210;i++){
      const x=r(168),y=(east?150:60)+x*(east?-.55:.63)+r(72)-38
      glow(x,y,6+r(24),['649ffe','bc6af5','ff9cdf'][r(3)],.19,.75)
    }
    stars(470,291,'ddedff')
    const purple='251b4c'
    function constellation(x,y,s){
      pose(x,y,s,()=>{let pts=[[0,0],[4,23],[21,37],[16,58],[-9,52],[-26,37],[-20,18],[4,23]]
        path('eac8ff99',.7,...pts)
        pts.forEach(([a,b],i)=>shine(a,b,i%2?1:1.75,'dcdfff'))
      })
    }
    constellation(east?119:40,52,.84)
    if(east){
      for(let h of [62,54,30])ring(101,206,h,'f9d5ff78',1)
      for(let j=0;j<20;j++){const [x,y]=at(101,206,54,tau*j/20);disk(x,y,j%5?1:3,'ffdcad')}
      glow(101,205,64,'d9b8ff',.61)
      disk(101,206,42,'fcf1fc');disk(113,196,40,vert(150,241,'3d276c','7255ac','9e82cf'))
      shine(79,237,5,'ffe6fc');gem(101,200,5,13,'ffebce')
      path('f3d9ff',.8,[101,270],[101,345])
    }else{
      glow(63,142,38,'7fb3ff',.84);rect(62,11,2,208,vert(11,217,'829fff00','bde8ff','fffeff'))
      shine(63,131,7,'e1fbff')
      path('d8d1ff6a',1,[63,162],[20,103],[62,131],[121,92],[63,162])
      for(let [x,y] of [[121,92],[20,103]])shine(x,y,1.6,'fff1f4')
    }
    for(let i=0;i<18;i++){
      let x=i*11,y=239+r(78);poly('50447e',[x-36,357],[x,y],[x+28,368]);poly('39285e',[x-36,357],[x,y],[x+3,356])
    }
    if(!east){
      ridge([[0,292],[23,278],[37,221],[43,226],[62,167],[73,212],[79,202],[102,286],[130,322],[170,316]],vert(166,355,'292250','161434','755392'),4)
      poly('584c91',[63,166],[68,211],[62,244],[81,224],[107,323],[68,265],[46,293],[58,235],[49,211])
      for(let i=0;i<22;i++){let h=182+r(116),x=62-(h-170)*.26+r(10);path('93b3fb',1,[x,h],[x-6,h+23])}
      poly('b2dcff',[62,160],[44,226],[58,205],[63,176],[68,194])
      shine(62,166,4,'c3ebff')
      for(let i=0;i<5;i++)arc('dcb8ff9c',.8,53-i*5,189+i*20,111+i*2,192+i*21,81+i*4,216+i*20)
    }else{
      for(let x of [68,133]){
        poly('181333',[x-14,380],[x-7,309],[x-11,278],[x-4,267],[x-1,299],[x+11,359],[x+11,377])
        path('f9c5e1',1.4,[x-4,268],[x,310],[x+8,349])
        gem(x-4,288,2,7,'ffaadf')
      }
      gem(101,320,5,16,'ffd1f2');shine(101,319,2,'ffe0ff')
    }
    for(let j=0;j<70;j++)glow(r(170),328+r(47),20+r(29),'e397ef',.31,.32)
    const X=east?101:61
    ridge([[0,384],[X-29,361],[X-13,351],[X+13,348],[X+43,373],[170,380]],vert(350,480,'2b2050','0b0c1e'),3)
    if(!east){for(let j=0;j<4;j++){let x=[10,31,86,106][j],y=346+r(58);gem(x,y,7,38,starTint());gem(x,y,1,16,"bacbff");shine(x,y-38,1.9,"a9c7ff")}}
    function starTint(){return vert(306,413,"735db0","19132d")}
    if(east)for(let i=0;i<37;i++){
      let y=350+i*2+i*i*.103,w=6+i*.72,x=X+sin(i*.18)*i*.67
      rect(x-w,y,w*2,1+i*.054,i%2?'907bc4':'604c9e');rect(x-w,y,w*.55,1,'ffcaef')
    }
    for(let i=0;i<40;i++){const x=r(W),y=398+r(112)
      if(abs(x-X)>29){gem(x,y,3+r(4),12+r(23),'302351');path('8876d7',.8,[x,y-12],[x-3,y+3])}}
    sparkles(302,70,'fce1fc',177);curtain(432,'0a0a13')
  }


  if(region==='Shadow Isles'){
    const ink='080f1c',t='4bfcd4'
    rect(0,0,W,H,vert(0,414,'080d1a','1c2847','286357','489e89','0d3439'))
    for(let i=0;i<98;i++)glow(r(171),74+r(292),17+r(42),i%3?'122344':'05181d',.32,.42)
    if(!east){
      glow(61,140,75,'6dffe1',.58);disk(61,140,24,'9ce3ce')
      streaks(128,28,'28506391');birds(31,130,7,ink)
    }
    for(let i=0;i<26;i++){const x=r(168),y=196+r(126);poly('183644',[x-13,392],[x-6,y+23],[x,y-18],[x+5,y+32],[x+8,392])}
    function spire(x,y,s){
      pose(x,y,s,()=>{
        rect(-9,0,18,154,ink);poly(ink,[-14,2],[-7,-18],[0,-68],[7,-18],[14,2])
        for(let a of [-7,7])gem(a,-3,3,31,ink)
        for(let a of [-4,0,4])gem(a,23,1.2,17,'389485')
        rect(-12,47,24,4,'143844');rect(-12,51,24,2,ink)
      })
    }
    if(!east){
      spire(64,234,1.25);spire(94,256,.93);spire(30,257,1.1)
      rect(37,278,56,95,ink);poly(ink,[26,284],[64,241],[103,284])
      ring(64,270,11,'448d82',2)
      for(let i=0;i<8;i++)path('44a58a',1,[64,270],at(64,270,11,i*tau/8))
      glow(64,270,22,t,.45)
      poly(vert(295,357,'114844',t),[51,359],[51,314],[64,292],[77,314],[77,358])
      for(let d of [-1,1])path('255056',2,[64+d*17,358],[64+d*17,310],[64,288])
      glow(64,344,41,t,.63)
    }else{
      const wood='0a101e'
      for(let j=0;j<8;j++){
        let x=128+r(49),y=60+r(212);path(wood,4,[172,y+36],[x,y],[x-29,y+2],[x-38,y-15]);path(wood,2,[x-20,y+4],[x-36,y+11],[x-46,y+6])
      }
      path(ink,13,[173,306],[146,203],[154,150],[135,119],[96,128],[52,105]);path(ink,5,[127,120],[103,86],[78,80],[61,55])
      path(ink,3,[82,117],[51,124],[38,107])
      for(let i=0;i<12;i++)ring(92,126+i*5,3,ink,1.8)
      pose(92,226,1,()=>{
        glow(0,2,66,t,.61)
        ring(0,-37,8,ink,4)
        poly(ink,[-31,-21],[0,-36],[31,-21],[21,12],[25,28],[0,49],[-25,28],[-21,12])
        poly('1fae8a',[-21,-17],[0,-25],[21,-17],[15,17],[0,30],[-15,17])
        poly('8ffff3',[-5,17],[-11,3],[-1,-14],[0,0],[8,-6],[10,10],[3,18])
        glow(0,0,23,t,.83);shine(0,5,4,'ceffef')
        pair(()=>{path(ink,3,[19,-18],[9,-1],[11,22]);path('5eab9a',1.5,[0,-33],[29,-21],[24,-9]);gem(23,21,3,21,ink)})
        gem(0,44,4,16,ink)
      })
    }
    for(let j=0;j<150;j++)glow(r(W),317+r(66),9+r(32),'3bdeae',.33,.33)
    reflection(366,'0a2e3b','27b193')
    for(let i=0;i<45;i++){
      let x=r(168),y=377+r(107)
      if(abs(x-78)<37&&y<444)continue
      pose(x,y,.42+rand(),()=>{
        c.rotate((rand()-.5)*.51);rect(-5,-28,10,35,ink);rect(-11,-20,22,6,ink)
        path('1d4543',1,[-5,-20],[-5,-28],[4,-28])
      })
    }
    for(let j=0;j<9;j++){
      const x=r(162),y=283+r(182)
      arc('48eacc9c',.85,x,y,x-13,y+10,x+6,y+23)
      glow(x,y,10,t,.7);gem(x,y,2,5,'b1fff1')
    }
    for(let d of [-1,1]){
      const x=d<0?5:162
      path(ink,11,[x,476],[x-6*d,381],[x+d,288],[x-11*d,225],[x-8*d,110],[x+10*d,35])
      for(let i=0;i<9;i++){
        const y=95+r(284);path(ink,2,[x,y],[x-19*d,y-24],[x-16*d,y-51],[x-28*d,y-60])
      }
    }
    curtain(419,'070b15');sparkles(226,67,'42dab8',217)
  }


  if(region==='Ixtal'){
    const teal='083533',aqua='61ffcb',gold='f6b750'
    rect(0,0,W,H,vert(0,402,'0d2833','349881','dbe491','71c581','1e7661'))
    for(let i=0;i<38;i++){const x=r(W),y=166+r(136)
      oval(x,y+47,12+r(25),81,'2e77508c')
      for(let j=0;j<12;j++)oval(x+r(26)-13,y-17-r(21),3+r(12),4+r(10),'3c885480')
    }
    for(let i=0;i<7;i++){
      const x=r(207)-22
      poly('fffda328',[x,52],[x+10,47],[x-76,384],[x-123,376])
    }
    glow(east?74:109,136,68,'fff8ad',.76)
    birds(77,122,6,teal)
    function stair(x,y,n){
      for(let j=0;j<n;j++){
        const w=17+4*j
        block(x-w,y+j*10,2*w,10,'185849','bdab57')
        for(let i=0;i<w*2;i+=10)rect(x-w+i,y+j*10+4,2,4,'0a3835')
        rect(x-7-j,y+j*10,14+2*j,10,'549266')
        rect(x-7-j,y+j*10,14+2*j,2,'e6cb69')
      }
    }
    if(!east){
      stair(62,207,14)
      block(44,175,36,32,'1d5545',gold)
      rect(53,187,17,20,teal);rect(39,171,45,7,'346947')
      rect(38,171,46,2,gold)
      ring(62,158,13,gold,3);gem(62,158,4,13,'fff787');shine(62,158,2.4,'fffaa2')
      for(let x of [25,100]){block(x-5,240,10,101,teal,gold);gem(x,235,5,16,gold);gem(x,235,2,8,aqua)}
    }else{
      stair(103,291,6)
      pose(102,223,1,()=>{
        glow(0,0,66,'f5fe6b',.5)
        for(let d of [-1,1]){
          block(43*d-6,-37,14,145,'17604b','bc984d')
          gem(d*43,-43,7,18,gold)
        }
        ring(0,0,49,teal,15);ring(0,0,54,gold,3);ring(0,0,44,'ffdf64',2)
        for(let j=0;j<24;j++){
          c.rotate(tau/24);gem(0,49,2.4,j%3===0?10:4,'dba346');if(j%3===0)gem(0,49,1.4,6,aqua)
        }
        disk(0,0,42,'1f835e');disk(0,0,36,'0e524b')
        for(let i=0;i<3;i++){c.rotate(tau/3)
          path(['d4f765','ff9854','71eefb'][i],3,[0,-29],[22,10],[2,2],[0,-29])}
        glow(0,0,24,aqua,.79);shine(0,0,4,'e0ff9a')
      })
    }
    function leaves(x,y,s,t,l){
      pose(x,y,s,()=>{
        for(let i=0;i<8;i++){
          c.rotate(tau/8+(rand()-.5)*.51);const h=10+r(18)
          poly(t,[0,0],[-7,-h*.6],[1,-h],[4,-h*.58])
          path(l,.6,[0,0],[0,-h*.8])
        }
      })
    }
    for(let i=0;i<84;i++){let x=r(168),y=334+r(33)-abs(74-x)*.48;leaves(x,y,.4+rand()*.28,r(2)?teal:'286836','69a64e')}
    for(let x of (east?[54,132]:[26,88])){
      rect(x,309,14,104,vert(309,402,'6ee6ac','a0ffe0','22b1a3'));for(let i=0;i<13;i++)rect(x+r(15),314+r(32),1,40+r(34),'e4ffd989')
      glow(x+7,397,28,'89ffe0',.87,.4)
    }
    reflection(397,'074448','55d8ad')
    for(let j=0;j<9;j++){
      const x=r(127),y=r(90)+41;rope(x-35,-9,x+34,8,y,teal,1.8)
      for(let i=0;i<12;i++){
        const t=i/12;oval(x-35+69*t,-9+17*t+y*4*t*(1-t),2,4,'195137')
      }
    }
    for(let i=0;i<66;i++){
      let x=r(173),y=56+r(44)-sin(x*.018)*41
      leaves(x,y,.68+rand(),i%3?'104335':'0a3030','21633b')
    }
    for(let i=0;i<60;i++){
      let x=r(176),y=416+r(95)-abs(x-80)*.89
      if(abs(x-80)<28)continue
      leaves(x,y,.74+rand()*.64,i%2?'0e3932':'072127','397144')
      if(i%4===0)leaves(x,y-11,.33,'e45526','ffd43c')
    }
    sparkles(263,72,'e1ff65',219);curtain(402,'07121b')
  }


  if(region==='The Void'){
    const ink='09081a',hot='f360ff'
    rect(0,0,W,H,vert(0,440,'09091d','230c49','460967','2a155d','0a0c1b'))
    stars(258,424,'ed8bff')
    const X=east?100:67,Y=209
    for(let i=0;i<95;i++){
      const a=rand()*tau,d=22+r(112),x=X+cos(a)*d,y=Y+sin(a)*d*1.4
      glow(x,y,11+r(33),i%2?'9826ff':'cc1e9b',.2,.72)
    }
    for(let i=0;i<63;i++){
      let a=rand()*tau,b=55+r(72),x=X+cos(a)*b,y=Y+sin(a)*b*1.5
      path('d164ff47',.55,[X,Y],[x,y])
      if(i%2===0)pose(x,y,.43+rand(),()=>{c.rotate(a);gem(0,0,8,3,ink);path('bf5de2',1,[-7,0],[0,2],[5,1])})
    }
    function tendril(x,y,angle,n,b){
      let l=[],u=[],f=[]
      for(let i=0;i<=n;i++){
        let a=angle+i*.067,w=b*pow(1-i/n,1.26)
        l.push(at(x,y,w,a+PI/2));u.push(at(x,y,w,a-PI/2));f.push(at(x,y,w*.55,a-PI/2))
        x+=cos(a)*3.1;y+=sin(a)*3.1
      }
      poly(ink,...l,...u.slice().reverse());path('b134cd',1.9,...u);path('74239c',1,...f)
      for(let j=0;j<n;j+=4)path('331455',2,l[j],u[j+1]||u[j])
    }
    if(!east){
      pose(X,Y,1,()=>{
        glow(0,0,76,'fc4cff',.88)
        pair(()=>{poly(ink,[0,-107],[15,-70],[53,-56],[45,-29],[65,-9],[38,24],[48,48],[18,57],[0,108]);path('df45e3',2,[0,-96],[22,-47],[47,-45],[36,-22],[57,0],[24,33],[33,41],[4,72])})
        poly('f190ff',[-52,-3],[-25,-23],[0,-28],[27,-24],[52,-3],[26,22],[0,28],[-22,20])
        disk(0,-1,28,'7610a8');ring(0,-1,25,'e04bff',2)
        for(let i=0;i<34;i++)path('ff9bec',1,at(0,-1,15,tau*i/34),at(0,-1,19+r(5),tau*i/34))
        glow(0,-1,28,'ff68c7');gem(0,-1,10,28,'25062f');gem(0,-1,3,15,'ff79f7');shine(-12,-11,2.5,'fff6ff')
      })
      tendril(-4,331,-.53,39,19);tendril(0,75,-.65,44,12)
    }else{
      glow(X,Y,59,'ed3cff',.82,2.65)
      for(let i=0;i<8;i++){
        const x=59+r(89),y=94+r(210);path('fd9eff9c',.8,[X,Y],[x,y],[x-11,y-22],[x+r(41)-20,y-52])
      }
      for(let j=0;j<3;j++){
        const w=[41,30,14][j],h=[144,125,93][j]
        poly(['b020dc','ff9cfc','1a0735'][j],[X+8,Y-h],[X+w,Y-29],[X+w*.6,Y+28],[X-5,Y+h],[X-w,Y+18],[X-w*.65,Y-30])
      }
      gem(X,Y,4,45,'ff4ef5');shine(X,Y,6,'ffe4ff')
      tendril(180,281,2.46,63,29);tendril(169,90,3.8,53,24)
    }
    for(let i=0;i<41;i++){
      let x=r(168),y=352+r(88),h=r(65)+14
      if(east&&abs(x-X)<32)y+=49
      poly(ink,[x-9,y+91],[x-13,y+11],[x+7,y-h],[x+9,y+18],[x+10,y+98])
      path(i%2?'6225a3':'aa37c9',1,[x-12,y+6],[x+7,y-h],[x,y+1])
    }
    for(let i=0;i<11;i++){let x=r(168),y=407+r(69);glow(x,y,16,hot,.43);gem(x,y,2,7,hot)}
    sparkles(133,75,'f593ff',292);curtain(414,'08081a')
  }


  if(region==='Bandle City'){
    const ink='13152c',bark='45273f',leaf='335041'
    rect(0,0,W,H,vert(0,456,'181533','6262a0','e1a6a7','ffc463','a6b550','174b45'))
    glow(83,190,84,'ffe293',.78)
    for(let i=0;i<28;i++){
      let x=r(176),y=r(220)
      path('66517866',4+r(6),[x,378],[x-8,207],[x+16,y]);disk(x+16,y,8+r(36),'765e8777')
    }
    function bush(x,y,s,hue){
      for(let j=0;j<21;j++){
        const a=rand()*tau,d=rand()*s
        disk(x+d*cos(a),y+d*sin(a)*.64,s*.26+3,hue)
      }
      for(let j=0;j<34;j++){const a=r(s*2)-s;oval(x+a,y-s*.61+r(7)+abs(a)*.23,1+r(3),1,'b6ed7444')}
    }
    function cap(x,y,s,body='d6494e'){
      pose(x,y,s,()=>{
        poly('f0c386',[-10,27],[-7,-6],[7,-6],[11,28])
        oval(0,0,29,8,'8f324d')
        poly(body,[-30,0],[-24,-12],[-12,-23],[5,-26],[20,-17],[30,0])
        oval(0,-6,28,8,body)
        for(let [a,b,z] of [[-13,-15,4],[5,-18,5],[19,-7,4],[-20,-5,2],[0,-5,3]])oval(a,b,z,z*.8,'ffe9a8')
      })
    }
    for(let j=0;j<10;j++)bush(r(W),257+r(74),24,'647a44')
    if(!east){
      path(bark,41,[8,372],[47,276],[10,161],[58,49],[32,-31])
      path(bark,21,[25,186],[69,123],[108,103],[126,65])
      for(let i=0;i<6;i++)bush(74+i*17,76+r(21),17,'414445')
      function house(x,y,s,roof){
        pose(x,y,s,()=>{
          rect(-26,-52,53,52,'f0bb72');rect(14,-46,10,45,'ca7648')
          rect(-28,-26,56,4,bark);rect(-26,-5,54,5,bark)
          disk(0,-11,11,bark);rect(-11,-11,22,10,bark);rect(-7,-12,14,12,'693349');disk(4,-8,1.3,'ffdc69')
          cap(0,-69,1.06,roof)
          rect(-32,-63,64,16,'d58649')
          for(let a of [-15,15]){
            disk(a,-40,9,'8f4340');disk(a,-40,6,'ffcf64')
            glow(a,-40,18,'ff9216',.81)
            path(bark,1.5,[a,-47],[a,-33]);rect(a-7,-41,14,1,bark)
          }
          rect(-37,-2,74,7,bark)
          for(let i=0;i<7;i++)rect(-30+10*i,-11,2,12,bark)
          rect(-35,-12,70,2,bark)
          disk(0,-55,8,bark);disk(0,-55,6,'fff294');glow(0,-55,16,'ffc22e',.68)
        })
      }
      house(90,208,.64,'9057b7');house(53,311,1.11,'e05847')
      rope(87,207,146,238,16,bark,3);rope(87,198,146,229,16,bark,1)
      for(let i=0;i<7;i++){const t=i/7;rect(87+t*59,197+t*31+64*t*(1-t),1,12,bark)}
      for(let j=0;j<9;j++){rect(36-j*2,316+j*5,35,3,bark);rect(36-j*2,316+j*5,35,1,'da9959')}
    }else{
      path(bark,32,[178,342],[138,248],[145,131],[105,80],[130,-18])
      path(bark,14,[142,155],[67,124],[48,53])
      glow(101,258,73,'68ffde',.87)
      oval(101,260,44,66,'213b40');oval(101,260,36,59,'86fff2')
      oval(101,260,32,55,vert(203,304,'28a78e','67edd4','ffd95b'))
      for(let j=0;j<8;j++){
        let a=j*PI/4
        bush(101+44*cos(a),260+67*sin(a),14,'517a39')
      }
      for(let j=0;j<70;j++){
        const a=j*.18,d=j*.41;disk(101+cos(a)*d,260+sin(a)*d*1.6,1,'e8ffe9')
      }
      shine(101,260,5,'ffe8b3')
      for(let i=0;i<7;i++){const x=52+r(91),h=125+r(52);rect(x,120,1,h-120,bark);gem(x,h,3,7,'ffc73c');glow(x,h,15,'ffab35',.89)}
    }
    ridge([[0,353],[46,345],[111,322],[169,306]],vert(322,459,'84943c','174038','132834'),3)
    for(let i=0;i<121;i++){let x=r(168),y=367+r(65)-x*.33;disk(x,y,1+r(4),['f88072','ffe35d','ac98ff','71c96a'][r(4)])}
    for(let j=0;j<31;j++)bush(r(169),41+r(45),20+r(19),j%3?'263447':'244b48')
    for(let j=0;j<26;j++)bush(r(169),442+r(49),27,j%3?'17373c':'102a39')
    for(let [x,y,s] of [[21,377,.42],[110,388,.79],[62,418,.44],[128,364,.4],[36,411,.65]]){
      const X=east?x:168-x;glow(X,y,25,'ffc435',.44);cap(X,y,s,east?'c54e45':'b3507f')
    }
    sparkles(85,112,'ffdc6b',385);curtain(409,'0d0f1d')
  }


  if(region==='Ionia'){
    rect(0,0,W,H,vert(0,385,'141126','2e2259','7253a6','eda0b5','8583cf','2e2857'))
    const ink='130f2c',shadow='241539'
    const mx=east?104:76,my=east?132:107
    glow(mx,my,77,'f99cdc',.44);glow(mx,my,44,'ffd3e7',.36)
    stars(148,185,'ffd9fc')
    if(east)disk(mx,my,24,vert(my-24,my+24,'fff1dd','ffc9f0','ffa0c7'))
    else{
      path(grad(102,64,62,102,'ffc1dd00','ffdce8'),1.1,[102,64],[62,102]);shine(62,102,2.1,'ffddf7')
      for(const [x,y,n] of [[85,116,2.5],[98,90,1.5],[42,136,2],[36,109,1.25]])lamp(x,y,n)
    }
    streaks(96,26,'f9d6ff4b');streaks(140,32,'ffbfe638')
    birds(east?48:76,east?143:129,6,'3b2962')
    function karst(x,y,w,b){
      const rock=vert(y,y+150,b,'7865ab','a289cb')
      poly(rock,[x-w*1.6,y+146],[x-w*.72,y+63],[x-w*.62,y+29],[x-w*.42,y+12],[x-w*.16,y+3],[x+w*.1,y-1],[x+w*.44,y+19],[x+w*.53,y+58],[x+w*.83,y+74],[x+w*1.3,y+147])
      for(let j=0;j<20;j++){
        const a=x+r(w)-w*.5
        rect(a,y+8+abs(a-x)*2+r(17),r(2)+1,r(62),'f5aec11f')
      }
      for(let j=0;j<9;j++)pine(x+r(12)-5,y+5,4+r(11),b)
    }
    for(let i=0;i<10;i++)karst(i*18,164+r(48),16+r(30),'75559b')
    for(let [x,y,w] of [[-5,92,42],[32,162,20],[135,132,27],[155,108,33],[58,221,22],[96,211,20]])karst(x,y,w,'49377d')
    for(let i=0;i<59;i++)glow(r(W),229+r(55),13+r(45),'bb9cef',.25,.25)
    function fall(x,y,w){
      rect(x,y,w,194,vert(y,y+180,'ecdfff','9fc6fb','9979e500'))
      for(let i=0;i<w*2;i++)rect(x+r(w),y+r(78),1,15+r(53),'e4ccff5b')
      glow(x+w*.5,y+119,w*1.9,'94dfff',.47,3)
    }
    function lamp(x,y,n){
      glow(x,y,6*n,'ff5895',.7)
      oval(x,y,n,n*1.32,'f3517e');oval(x,y,n*.74,n*1.23,'ffac80');oval(x,y,n*.35,n,'fff1ba')
      rect(x-n*.63,y-n*1.37,n*1.26,1,shadow);rect(x-n*.63,y+n*1.15,n*1.26,1,shadow)
      rect(x,y+n*1.4,1,n*1.6,'e85a87')
    }
    function temple(x,y,s){
      c.save();c.translate(x,y);c.scale(s,s)
      path('301939',1.5,[0,-126],[0,-78]);disk(0,-118,2,'efa9ae');shine(0,-126,2,'ffb2b4')
      for(let j=3;j>=0;j--){
        const w=34-j*5,h=-j*23
        rect(-.51*w,h-20,w*1.02,23,shadow)
        for(let i=1;i<w-2;i+=4)rect(i-w*.5,h-13,2,7,r(4)?'ffb779':'9c4a71')
        rect(-w*.68,h-4,w*1.36,2,'b84965')
        for(let i=-w*.64;i<w*.7;i+=5)rect(i,h-8,1,8,ink)
        poly(ink,[-w,h-24],[-w*.7,h-21],[-w*.3,h-27],[0,h-(j===3?42:32)],[w*.32,h-27],[w*.72,h-21],[w,h-24],[w*.85,h-18],[w*.62,h-15],[-w*.62,h-15],[-w*.87,h-18])
        arc('ba73ae',1.6,-w,h-25,-w*.75,h-15,0,h-(j===3?42:31))
        arc('ef94b5',1,w,h-25,w*.75,h-15,0,h-(j===3?42:31))
        if(j<3){lamp(-w*.76,h-14,1.8);lamp(w*.76,h-14,1.8)}
      }
      c.restore()
    }
    if(!east){
      temple(59,274,1.03)
      ridge([[0,230],[20,262],[53,272],[86,272],[102,286],[123,323],[169,340]],vert(260,380,shadow,'332660','7160a3'),6)
      fall(84,276,12);fall(98,283,3);fall(23,265,6)
      for(let i=0;i<34;i++){const x=r(37);pine(x,257+x*.5,12+r(56),shadow)}
      for(let j=0;j<4;j++)arc(ink,3,j*-5,388+j*3,61,305+j*4,170,363+j*2)
      arc('a15185',2,-4,372,62,289,170,347)
      for(let i=0;i<=168;i+=8){
        const t=i/168,y=(1-t)*(1-t)*372+2*t*(1-t)*289+t*t*347
        rect(i,y-1,2,20,ink);if(!(i%32))lamp(i,y-3,2)
      }
      reflection(393,'31265e','bd8bfc')
    }else{
      temple(85,263,.38)
      ridge([[0,256],[36,279],[96,261],[134,225],[169,217]],vert(235,390,'433071','9a73b5','322356'),5)
      fall(22,270,11);fall(128,235,5)
      for(let i=0;i<25;i++)pine(129+r(40),257+r(45),r(90)+12,'1d173c')
      const X=98
      for(const d of [-1,1]){
        const x=X+d*32
        path('32142f',8,[x,253],[x+5*d,388]);path('ae4261',2,[x-d*2,253],[x+3*d,380])
        rect(x-6,265,12,4,ink);rect(x-6+4*d,345,12,31,ink)
        rect(x-6+4*d,343,12,3,'d47479')
        rect(X+d*50,251,1,22,'351b38');lamp(X+d*50,278,5)
      }
      arc('28112e',3,41,244,99,277,155,244)
      rect(49,265,100,6,'401831');rect(50,265,98,2,'bf4e62')
      arc('38162d',11,39,237,98,261,157,237)
      arc('b24563',3,39,239,98,263,157,239)
      arc(ink,7,33,228,98,257,163,228);arc('e18bb1',1.6,33,224,98,253,163,224)
      rect(91,245,14,24,ink);path('fdac84',1,[98,246],[104,256],[98,266],[92,256],[98,246]);shine(98,256,2,'ffab83')
      arc(ink,1,66,270,97,304,130,270)
      for(let j=0;j<5;j++){let x=74+j*12;rect(x,287-Math.pow((x-98)/7,2),1,7,'ffc58a')}
      glow(98,327,35,'ff9ad9',.48)
      for(let i=0;i<3;i++){let x=98+(i-1)*11,y=301+(i%2)*18;shine(x,y,1.65,'ffded6')}
    }
    for(const d of [-1,1]){
      const x=d<0?0:168
      ridge([[0,d===1?476:311],[70,east?396:474],[105,east?389:495],[169,d===1?324:532]],vert(340,500,'271843','0b0c1a'),5)
      for(let i=0;i<23;i++){
        const o=r(57)
        pine(x-o*d,365+o*.91+r(52),12+r(69),'18112d')
      }
    }
    if(east){
      for(let i=0,y=370;y<542;i++){
        const h=3+Math.floor(i*.51),w=30+i*3.2
        rect(96-w,y,w*2,h,'141126');rect(96-w,y,w*2,h*.33,vert(370,527,'945a93','241939'))
        for(let j=0;j<5;j++)rect(96-w+r(w*2),y,6+r(9),1,'e1a2e954')
        y+=h
      }
    }
    function branch(x,y,dir,sc){
      c.save();c.translate(x,y);c.scale(sc*dir,sc)
      path(ink,12,[-4,62],[5,26],[4,2],[29,-11]);path(ink,6,[18,-7],[44,-11],[65,-30],[93,-25]);path(ink,3,[41,-10],[67,-4],[96,-14],[106,-25]);path(ink,2,[12,6],[32,3],[53,10],[66,5])
      for(const [a,b,n] of [[5,9,16],[31,-12,21],[59,-27,22],[92,-28,13],[104,-21,14],[88,-11,11],[65,-5,9],[45,6,9],[18,10,9],[6,22,12]]){
        for(let i=0;i<n*4;i++){
          const dx=(rand()-.5)*n*2,dy=(rand()-.5)*n
          oval(a+dx,b+dy,1+r(5),1+r(3),['3a1c4c','632459','9c386e','ca5189','ec81ad'][Math.max(0,Math.min(4,Math.floor(1.7+rand()*2-dy/n*4)))])
        }
        for(let i=0;i<12;i++)rect(a+r(n*2)-n,b+r(n),1+r(2),1,'ed78ad')
      }
      c.restore()
    }
    branch(east?168:0,east?68:51,east?-1:1,1.1)
    branch(east?168:0,446,east?-1:1,.68)
    for(let j=0;j<53;j++){
      const x=r(W),y=56+r(425)
      path(j%4?'f18cb9':'ffd0e3',1.5,[x,y],[x+1+r(3),y-1-r(2)])
      if(!(j%7))glow(x,y,6,'ff78af',.65)
    }
    for(let j=0;j<7;j++)lamp(35+r(99),410+r(89),1+r(2))
  }


  if(region==='Zaun'){
    const steel='10202a',edge='326668',black='090f19',orange='f4ae6e',lime='aeff95',cyan='5ef7d0',pink='ff5baf'
    const metal=(x,w)=>grad(x,0,x+w,0,'0b141f','285454','346162','182d37','080f19')
    function pipe(x,y,w,b){
      rect(x,y,w,b-y,metal(x,w))
      rect(x+1,y,1,b-y,'476957')
      for(let j=y;j<b;j+=36+r(35)){
        rect(x-1,j,w+2,5,black);rect(x-1,j+1,w+2,2,edge)
        dot(x+1,j+1,'8f9975')
      }
    }
    function neon(t,d,...pts){
      path(t+'39',d*5,...pts);path(t+'61',d*2.7,...pts);path(t,d,...pts);path('fff4e98e',d*.38,...pts)
    }
    function walk(y,thick=1){
      rect(0,y,W,3*thick,black)
      for(let i=0;i<176;i+=13){rect(i,y-9,1,10,black);path(black,2,[i,y+3],[i+7,y+10],[i+13,y+3])}
      rect(0,y-9,W,1,black);rect(0,y+10,W,2,steel)
    }
    function cable(x,y,X,Y,sag,count=0){
      const pts=[]
      for(let i=0;i<=36;i++){
        const a=i/36,xx=mix(x,X,a),yy=mix(y,Y,a)+sag*a*(1-a)*4
        pts.push([xx,yy])
        if(count>0&&i%count===1){rect(xx,yy,1,4,steel);rect(xx-1,yy+3,2,3,orange);glow(xx,yy+4,6,'ffa347',.5)}
      }
      path('0a141c',.95,...pts)
    }
    function block(x,y,w,t,t2){
      rect(x,y,w,420,t);rect(x-1,y,w+2,3,t2)
      rect(x+w-4,y,3,400,t2)
      rect(x+3,y-11,4,11,t);rect(x+5,y-23,1,12,t)
      for(let k=6;k<260;k+=9){
        if(!r(4))rect(x-1,y+k+4,w+2,2,t2)
        for(let i=2;i<w-3;i+=4)if(!r(3))rect(x+i,y+k,2,2+r(4),r(4)?t2:'f6bc6880')
      }
    }
    function stack(x,y,w){
      poly(metal(x-w,w*2),[x-w*.5,y],[x+w*.5,y],[x+w,360],[x-w,360])
      for(let d=0;d<120;d+=18){rect(x-w*.74,y+d,w*1.48,4,steel);rect(x-w*.74,y+d,w*1.48,1,'4c7865')}
      rect(x-w*.6,y+5,w*1.2,3,lime);glow(x,y+5,18,'97ff63',.53)
      for(let j=0;j<65;j++){
        const i=j/65,k=x-38*i+sin(i*10)*6*i
        disk(k+r(9)-4,y-j-5,3+i*13+rand()*5,'50c7890e')
      }
    }
    function vat(x,y,w,h){
      const b=y+h
      oval(x,y,w/2,w/4,metal(x-w/2,w));pipe(x-w*.12,y-w*.43,w*.24,y-w*.15)
      rect(x-w/2,y,w,h,metal(x-w/2,w))
      rect(x-w*.37,y+12,w*.74,h-25,vert(y,b,'18363a','46ae65','143739'))
      const fill=grad(x-w*.37,0,x+w*.37,0,'32634c','5dbd68','b4fc77','78e279','36a872','275945')
      rect(x-w*.37,y+26,w*.74,h-42,fill);rect(x-w*.37,y+25,w*.74,2,'d9ffa0')
      rect(x-w*.26,y+16,3,h-36,'c0ffafae')
      for(let i=0;i<44;i++)ring(x-w*.31+rand()*w*.62,y+20+r(h-40),.5+rand()*1.7,'deffc0b0',.7)
      for(let i=-1;i<=1;i+=2){
        rect(x+i*w*.22,y+10,2,h-20,steel)
        pipe(x+i*w*.47-2,y+7,5,b+8)
      }
      for(const off of [0,8,h-16,h-5]){
        rect(x-w/2-3,y+off,w+6,6,steel);rect(x-w/2-3,y+off,w+6,1,'62917c')
        for(let u=0;u<w;u+=6)dot(x-w/2+u,y+off+2,'92ad77')
      }
      glow(x,y+h/2,w*1.1,'97ff39',.28,1.52)
    }
    rect(0,0,W,H,vert(0,410,'0e1426','154354','158376','7ad590','588571','232436'))
    for(let i=0;i<75;i++)glow(r(168),r(300),14+r(38),'63e4ab',.08)
    for(let i=0;i<24;i++)block(r(185)-11,102+r(105),7+r(14),'1c605ad0','307d6bcc')
    for(let i=0;i<9;i++)block(i*22-10,174+r(86),19+r(14),'1e4643','337769')
    glow(87,190,115,'92ff9e',.38)
    walk(east?187:144)
    if(!east){
      stack(74,76,15);stack(48,103,10);stack(103,125,8)
      block(-9,55,42,black,edge);block(20,178,65,steel,edge);block(125,215,37,steel,'3b4e45')
      pipe(9,24,16,480);pipe(63,159,9,330);pipe(82,199,6,358)
      for(let i=0;i<3;i++){arc(steel,7,10,161+i*9,53,134+i*9,54,208+i*9);arc('467571',2,10,158+i*9,53,131+i*9,54,205+i*9)}
      vat(52,192,50,112);vat(105,251,29,79)
      walk(312)
      block(0,337,88,black,'24413b');block(95,388,65,steel,'504335')
      for(let i=0;i<7;i++)rect(36+i*6,346,3,13,orange)
      glow(51,351,26,'ff7f2c',.57)
      pipe(3,194,16,526);pipe(22,333,10,501)
      cable(0,60,172,80,41);cable(0,64,172,100,35)
      cable(0,289,172,226,51,3)
      for(const a of [104,116])rect(a,323,2,94,black)
      for(let y=323;y<410;y+=6)rect(104,y,12,1,black)
      cable(0,341,175,380,62)
    }else{
      stack(47,108,10);stack(72,81,12)
      block(84,166,35,steel,edge);block(131,27,42,black,'10373e')
      stack(105,103,8)
      block(67,222,70,black,'1f473e')
      pipe(136,0,9,442);pipe(151,3,15,479)
      cable(-10,22,155,70,83);cable(-10,22,155,63,79);cable(-10,66,156,117,65,4)
      // Steel ventilation fan against a backlit inspection window.
      const x=104,y=253
      disk(x,y,36,black);ring(x,y,34,'426459',2)
      disk(x,y,30,'24cab7');glow(x,y,56,'35ffd1',.58)
      for(let a=0;a<tau-.1;a+=tau/7){
        poly(steel,[x,y],at(x,y,13,a-.07),at(x,y,29,a+.2),at(x,y,30,a+.72),at(x,y,17,a+.76))
      }
      ring(x,y,28,black,2);disk(x,y,8,black);ring(x,y,6,edge,2);disk(x,y,3,cyan)
      for(let j=-20;j<=20;j+=5)rect(x-21,y+j,42,1,'1f4a4788')
      walk(305);block(44,349,69,steel,'304b49')
      block(110,312,58,'141b28','3a3536')
      // Crooked neon sign over the lower market.
      c.save();c.translate(115,170);c.rotate(-.11)
      rect(-19,-24,38,53,black);rect(-20,-26,40,2,'395164')
      for(const u of [-8,7]){
        neon(pink,2,[u-4,-10],[u+4,-2]);neon(pink,2,[u+4,-10],[u-4,-2])
      }
      neon(cyan,1.6,[-13,3],[-8,10],[0,14],[9,9],[13,3])
      for(let j=-7;j<=7;j+=4)rect(j,10-abs(j)*.42,1,4,cyan)
      glow(0,-6,36,'ff1896',.4);c.restore()
      cable(0,273,168,285,58,4);cable(2,286,168,281,64)
      pipe(125,320,11,499);pipe(138,294,17,491)
      for(let j=0;j<4;j++){rect(81,352+5*j,29,2,'f99c42');glow(98,355+5*j,18,'ee7131',.22)}
      walk(389,2)
      cable(0,362,168,397,39,3)
    }
    rect(0,340,W,200,vert(340,505,'19122600','1b132866','080b19'))
    for(let i=0;i<21;i++){
      const x=r(W),y=427+r(92)
      rect(x,y,2+r(18),130,'080c15')
      if(i%2)rect(x+1,y+4,1+r(6),2,r(3)?orange:cyan)
    }
    for(let i=0;i<84;i++)dot(r(W),170+r(310),r(3)?'aaff9780':'ffad6099')
  }


  if(region==='Piltover'){
    const dark='172439',navy='172d44',gold='e6b16b',lit='ffdf9a',brass='a56842',stone='b9a692',glass='54c9e8'
    function turret(x,y,n,b){
      const wall=grad(x-n,0,x+n,0,'534156','8f705c','e0b773','947055','3b4554')
      rect(x-n,y,n*2,b-y,wall)
      for(let j=-n+2;j<=n-2;j+=4){
        rect(x+j,y,2,b-y,navy)
        for(let l=y+3;l<b-4;l+=10)if(r(3))rect(x+j,l,1,4,r(2)?lit:glass)
      }
      for(let j=y;j<b;j+=22){
        rect(x-n-2,j,n*2+4,3,dark);rect(x-n-2,j,n*2+4,1,gold)
      }
      poly(navy,[x-n-2,y],[x,y-n*2.7],[x+n+2,y])
      path(gold,1,[x-n-2,y],[x,y-n*2.7],[x-3,y])
      path(lit,.8,[x,y-n*2.7],[x,y-n*3.5])
      dot(x,y-n*3.5,lit)
    }
    function dome(x,y,a){
      oval(x,y,a,a*.97,grad(x-a,0,x+a,0,'af8257','337483','1e4c67','122135'))
      for(let j=-.94;j<1;j+=.46)arc(gold,.95,x,y-a,x+j*a,y-a*.62,x+j*a,y)
      rect(x-a-3,y,a*2+6,3,brass);rect(x-a-3,y,a*2+6,1,lit)
      rect(x-2,y-a-2,4,4,gold);rect(x,y-a-13,1,13,gold);dot(x,y-a-13,'ffebac')
    }
    function hall(x,y,a){
      rect(x-a,y,a*2,139,grad(x-a,0,x+a,0,'987157','d6b985','8f6755','30384b'))
      for(let j=x-a+2;j<x+a-2;j+=7){
        rect(j,y+5,4,95,navy)
        for(let k=0;k<8;k++)rect(j+1,y+7+11*k,2,6,r(3)?'ffd079':'3883a6')
      }
      for(let j=0;j<4;j++){
        rect(x-a-3,y+22*j,a*2+6,5,dark);rect(x-a-3,y+22*j,a*2+6,1.5,gold)
      }
    }
    function bridge(y,x,d){
      for(let j=x-4*d;j<W+2*d;j+=d){
        const off=j+d*.5
        rect(j-3,y,6,97,dark)
        arc(dark,7,j,y+34,off,y-15,j+d,y+34)
        arc(gold,1.2,j,y+33,off,y-15,j+d,y+33)
        for(let i=1;i<d;i+=4)rect(j+i,y,1,9+22*pow((i-d*.5)/(d*.5),2),navy)
        rect(j-4,y+29,9,3,gold);rect(j-5,y+33,11,3,brass)
        rect(j-1,y-11,2,12,navy);shine(j,y-11,1.8,'ffbb47')
      }
      rect(0,y-1,W,7,dark);rect(0,y-1,W,1.5,gold);rect(0,y+3,W,1,'7b5b4b')
      for(let j=0;j<W;j+=4)rect(j,y-4,1,4,navy)
      rect(0,y-5,W,1,brass)
    }
    function airship(x,y,a){
      c.save();c.translate(x,y);c.rotate(-.16);c.scale(a,a)
      poly(navy,[20,0],[39,-17],[37,-3],[31,2],[38,15],[18,10])
      poly(gold,[30,-9],[38,-14],[33,-7],[27,-5])
      oval(0,0,33,12,vert(-12,10,'ffdf98','cc8d51','76504d','233b4d'))
      for(const j of [-23,-12,0,12,23]){
        const f=12*sqrt(1-j*j/(33*33))
        arc(navy,1.8,j,-f,j-6,0,j,f);arc(lit,.65,j-1,-f,j-7,0,j-1,f)
      }
      path(brass,1,[-30,4],[-7,19],[15,17],[25,7]);path(navy,1,[-21,9],[-6,19],[9,9])
      poly(navy,[-14,15],[15,15],[11,20],[-8,20])
      rect(-7,16,15,1,glass);rect(-9,19,17,1,gold)
      glow(13,17,6,'5ddaff',.74);c.restore()
    }
    rect(0,0,W,H,vert(0,342,'101a34','214467','4d86a3','b0bec1','ffd399','b46340'))
    stars(77,102)
    glow(east?55:96,220,123,'fff2af',.64)
    for(let i=0;i<13;i++){
      const x=r(210)-15,y=56+r(168)
      for(let j=0;j<9;j++)oval(x+r(38),y+r(8),r(15)+5,r(6)+1,'f6ecb018')
      rect(x-14,y+8,r(76)+15,1,'ffdca75a')
    }
    birds(east?66:76,72,5,'333950')
    for(let j=0;j<2;j++){
      const fill=j?'5a6374':'948886'
      for(let i=0;i<26;i++){
        const x=r(167),y=168+r(108)+j*48,w=4+r(6)
        rect(x-w,y,w*2,228,fill)
        poly(fill,[x-w,y],[x,y-12-r(26)],[x+w,y])
        rect(x,y-38,1,41,fill)
        rect(x-w-2,y+5,2*w+4,3,fill)
        for(let z=0;z<9;z++)rect(x-2,y+10+r(60),1,3,lit)
      }
    }
    glow(80,251,91,'fed18f',.36)
    if(!east){
      airship(110,116,.58)
      turret(9,148,13,376);turret(122,250,10,392)
      hall(89,286,23);dome(89,286,20)
      turret(64,213,22,392)
      for(const v of [-1,1])turret(64+v*20,182,5,316)
      hall(64,193,20)
      turret(64,143,12,191)
      dome(64,139,15);rect(63,80,2,48,gold);shine(64,81,3.8,'74edff')
      poly(navy,[40,156],[64,140],[88,156],[88,212],[40,212])
      for(const side of [-1,1]){
        rect(63+side*22,157,2,54,gold)
        poly(brass,[64+side*26,203],[64+side*14,218],[64+side*22,241])
      }
      // Astronomical clock and inlaid face.
      const x=64,y=181
      disk(x,y,25,dark);ring(x,y,24,gold,2);disk(x,y,20,'f5cb78');ring(x,y,17,navy)
      for(let j=0;j<12;j++){const a=j*tau/12;path(navy,1.6,at(x,y,14,a),at(x,y,19,a))}
      path(dark,2,[54,173],[x,y],[70,168]);disk(x,y,3,navy);disk(x,y,1.5,glass)
      glow(x,y,31,'ffc253',.22)
      rect(39,212,51,3,gold);rect(40,217,48,3,brass)
      turret(29,276,12,403);hall(7,321,42);dome(7,321,39)
      bridge(340,31,54)
    }else{
      airship(91,109,1.12);airship(51,159,.39)
      turret(123,181,9,334);turret(145,223,13,356);turret(54,245,8,400)
      hall(98,246,30);dome(98,246,28)
      for(let i=0;i<3;i++){const x=77+i*21;rect(x-2,252,4,32,brass);rect(x-3,251,6,2,gold)}
      bridge(292,98,46)
      hall(153,327,34);dome(153,327,33)
      // Crystal and winged brass cradle at the canal entrance.
      rect(104,322,8,59,navy)
      poly(glass,[108,268],[117,288],[108,310],[99,288])
      poly('b2f6ff',[108,268],[106,288],[108,310],[99,288])
      for(let s of [-1,1]){
        poly(brass,[108+s*20,281],[108+s*5,302],[108,324],[108+s*18,310])
        path(lit,2,[108+s*20,281],[108+s*5,302],[108,318])
      }
      glow(108,288,31,'00beff',.46);shine(105,285,3,'bfffff')
      bridge(364,15,62)
    }
    reflection(388,'142a45','ffbb60')
    for(let j=0;j<23;j++){
      const x=r(160),y=390+r(55)
      rect(x,y,2+r(17),1,r(2)?'ffcf76a0':'57c6edc0')
    }
    const sign=east?-1:1,edge=east?168:0
    poly('101a2b',[edge,361],[edge+sign*50,415],[edge+sign*53,446],[edge+sign*108,486],[edge+sign*145,540],[edge,540])
    for(let k=0;k<4;k++){
      const x=edge+sign*(18+22*k),y=402+k*27
      rect(x-2,y,4,72,'111825');rect(x-5,y+5,10,4,brass)
      if(!k){rect(x-1,y-35,2,39,navy);rect(x-4,y-42,8,13,gold);glow(x,y-37,25,'ffbb47',.69);rect(x-2,y-40,4,9,lit)}
      path(gold,1,[x,y+3],[x+sign*22,y+30])
    }
  }


  if(region==='Shurima'){
    rect(0,0,W,H,vert(0,370,'0e1020','301328','672337','cb4b36','fe9743','ec9c57'))
    stars(178,168,'ffcf9c')
    for(let i=0;i<200;i++){
      const x=r(210)-32,y=102+r(130)
      rect(x,y,r(39)+3,1,r(2)?'ffb56321':'3a13201c')
    }
    const ink='170e19',stone='361724'
    function pyramid(x,y,w,b){
      poly(b,[x-w,y+w*.85],[x,y],[x+w*1.1,y+w*.85])
      poly('37132466',[x-w,y+w*.85],[x,y],[x-w*.19,y+w*.85])
      path('ffbb73',1,[x,y],[x+w*1.1,y+w*.85])
      for(let j=7;j<w*.83;j+=5)rect(x-j*1.1,y+j,j*2.35,1,'63223444')
    }
    function spire(x,y,w,h,b){
      const o=w*.6
      poly(b,[x-w,y+h],[x-o,y+o*2.8],[x,y],[x+o,y+o*2.8],[x+w,y+h])
      poly('0e0a1a99',[x-w,y+h],[x-o,y+o*2.8],[x,y],[x+1,y+o*2.9],[x+1,y+h])
      poly('bc6136',[x-o,y+o*2.8],[x,y],[x+o,y+o*2.8],[x,y+o*3.4])
      path('ffba55',1.25,[x,y],[x+o,y+o*2.8],[x+w,y+h])
      if(w>6)for(let a=y+o*5;a<y+h-5;a+=11)path('cf6637',1,[x-3,a-2],[x,a+2],[x+3,a-2],[x,a+5],[x-3,a-2])
      rect(x-w-2,y+h-5,2*w+4,5,b)
    }
    function banner(x,y,s,d){
      c.save();c.translate(x,y);c.scale(d*s,s)
      rect(-1,0,2,170,ink);poly('ef9043',[-2,3],[0,-7],[2,3])
      poly(vert(0,70,'cb2e25','701126'),[1,5],[20,5],[28,10],[45,13],[60,8],[42,23],[48,25],[31,32],[17,28],[7,32],[14,27],[0,32])
      path('ff7750',1,[0,6],[20,6],[28,11],[46,14])
      path('ed844a',1.5,[9,8],[15,17],[9,27],[3,17],[9,8])
      c.restore()
    }
    if(!east){
      const x=67,y=161
      glow(x,y,105,'fc7539',.8);glow(x,y,62,'ffb43c',.84)
      for(let i=0;i<24;i++){
        const a=i/24*tau
        poly(i%3?'ffbf5533':'ffdb7b55',at(x,y,34,a-.034),at(x,y,i%3?63:116,a),at(x,y,34,a+.034))
      }
      disk(x,y,42,'7d3624');ring(x,y,44,'ffc75c',1);ring(x,y,40,'fdb442',3)
      ring(x,y,35,'e88330',5);ring(x,y,29,'ffdb68',3);ring(x,y,25,'f0a143',1)
      for(let i=0;i<16;i++){
        const a=i/16*tau
        poly('642322',at(x,y,32,a),at(x,y,40,a-.11),at(x,y,i%4?46:57,a),at(x,y,40,a+.11))
        path('ffd174',1,at(x,y,31,a),at(x,y,i%4?46:57,a),at(x,y,39,a+.11))
        if(i%2===0)poly('ffc367',at(x,y,12,a),at(x,y,23,a-.15),at(x,y,34,a),at(x,y,23,a+.15))
      }
      glow(x,y,35,'fff16a',1);ring(x,y,16,'ffe977',2);disk(x,y,12,'fff4bf');shine(x,y,8,'ffffd8')
      glow(x,220,53,'ffb929',.56,1.8);rect(x-1,y,2,133,'ffe985')
      birds(14,206,6,'632135')
    }else{
      glow(52,221,94,'ffb62e',.69);birds(35,128,6,'1e1020')
    }
    for(let j=0;j<25;j++)spire(j*8,241+r(26),2+r(4),64,'ae4731')
    pyramid(14,220,90,'ae482f');pyramid(133,222,72,'92332d')
    for(let j=0;j<21;j++)spire(j*9,260+r(15),3+r(4),64,'84332a')
    if(!east){
      for(let j=0;j<14;j++){
        let w=15+j*3.9,h=244+j*5
        rect(67-w,h,w*2,5,'5d2126')
        rect(67,h,w,4,'a84429');rect(67-w,h,w*2,1,'eb7631')
        rect(62-j*.56,h,10+j*1.12,5,'ffb644')
      }
      spire(48,213,4.5,50,'6d2323');spire(86,213,4.5,50,'6d2323')
      rect(53,231,28,12,'592023');rect(51,228,32,4,'672023')
      rect(64,232,6,12,'ffc434');shine(67,238,3.8,'ffe781')
      for(let j=0;j<6;j++)spire(8+j*24,273+r(29),6,48,'521e23')
    }
    for(let i=0;i<5;i++){
      const y=304+i*26
      const arr=Array.from({length:24},(_,j)=>[j*8,y+12*sin(j*.26+i*2.8)+((i%2?j:24-j)-12)*1.12])
      const pts=ridge(arr,vert(y-15,y+50,['f69845','c6522c','983529','6b2430','381725'][i],'311426'),.86)
      path('ff98446b',1.35,...pts)
    }
    if(east){
      // A weathered basalt guardian facing the sun disk.
      spire(47,251,7,89,'6a2523')
      poly(ink,[84,214],[104,189],[110,170],[142,150],[144,182],[168,224],[180,395],[93,385],[84,333],[72,254])
      poly(stone,[112,183],[132,178],[153,209],[119,251],[87,213])
      for(let j=0;j<5;j++)path(j%2?'893d2b':'cb7436',2,[87-j,201+j*5],[108-j,226+j*6],[142+j*2,193+j*6])
      poly(ink,[118,106],[135,64],[146,39],[146,107],[140,116],[158,198],[143,202],[117,187],[119,162],[101,168],[75,166],[64,153],[65,148],[90,139],[97,121],[104,116],[105,56],[113,85])
      poly('4c2025',[120,110],[138,71],[142,60],[136,101])
      poly('4d2229',[98,121],[115,116],[131,127],[108,148],[72,154],[90,143])
      poly('2c1822',[105,145],[127,125],[125,154],[110,160],[76,160])
      path('e99149',1.5,[144,46],[121,101],[114,111],[101,116],[94,132],[88,139],[64,148],[65,154])
      path('b25a38',1,[106,59],[104,111]);path('b3502e',1,[68,158],[90,162],[106,158])
      poly('ff6935',[98,131],[113,125],[103,134])
      glow(105,131,12,'ff1900',.98);shine(105,130,1.7,'ffcb56')
      path('d98644',4,[98,123],[108,110],[123,112],[134,123],[138,151],[149,192])
      path('b56736',2,[100,117],[106,104],[128,106],[140,121],[143,149],[155,190])
      glow(139,122,10,'ff7420',.72);disk(138,121,6,'703126');ring(138,121,6,'fab453',1.7);disk(138,121,2,'ffae3c')
      poly('80372a',[82,240],[102,256],[93,292],[80,270]);path('ef9a51',1,[82,240],[102,256],[93,292])
      poly('ee5c2c',[84,249],[97,258],[92,278],[84,266])
      path(ink,23,[140,242],[129,297],[63,273])
      path('81362a',2,[136,221],[118,280],[64,261])
      rect(63,214,5,157,'1f101c');rect(63,214,1,156,'f59341')
      ring(65,207,10,'602324',4);ring(65,207,10,'f0a945',1)
      path('fc9f49',2,[65,189],[69,207],[65,225],[61,207],[65,189]);shine(65,207,2.4,'ff8243')
      for(let j=0;j<4;j++){rect(57,263+j*5,18,5,ink);rect(57,263+j*5,11,1,'b64929')}
      for(let j=0;j<4;j++)path('a54b2b',3,[79+j*5,266+j*2],[77+j*5,290+j*2])
      for(let j=0;j<7;j++){rect(78-j*4,331+j*8,140,8,ink);rect(78-j*4,331+j*8,140,1,'743127')}
      banner(149,300,1,-1)
    }else{
      spire(12,252,11,127,'2c1420');spire(121,274,9,83,'421621')
      banner(29,304,.78,1);banner(109,340,.53,1)
    }
    ridge([[0,east?515:368],[46,east?462:403],[83,434],[120,east?390:449],[169,east?359:509]],vert(365,536,'291323','0b0b14'),5)
    for(let i=0;i<98;i++){
      const x=r(176),y=383+(east?168-x:x)*.87+r(82),w=r(15)+1
      poly('100d19',[x-w,y],[x,y-w*.78],[x+w,y-w*.28],[x+w*1.2,y+w*.5],[x-w,y+w])
      path('9f392860',1,[x-w,y],[x,y-w*.78],[x+w,y-w*.28])
    }
    for(let i=0;i<97;i++){
      const x=r(W),y=251+r(266)
      rect(x,y,1+r(3),1,'ff9346')
      if(i%4===0)glow(x,y,7,'ff521c',.7)
    }
  }



  // Leave the interior edge quiet where the scenery meets the champion view.
  const pix=c.getImageData(0,0,W,H),buf=pix.data
  const mask=[0,8,2,10,12,4,14,6,3,11,1,9,15,7,13,5]
  for(let y=0;y<H;y++)for(let x=0;x<W;x++){
    const i=4*(y*W+x),inset=east?x:W-1-x,a=clamp(inset/58),s=a*a*(3-2*a)
    const v=(cover?1:s)*(.88+.12*clamp(y/59))*clamp((H-y)/54)
    const q=(mask[(y%4)*4+x%4]+.5)/16
    for(let k=0;k<3;k++){
      const base=k===2?11:9
      const value=buf[i+k]*.92
      buf[i+k]=mix(base,Math.floor(value/15+q)*15,v)
    }
    buf[i+3]=255
  }
  c.putImageData(pix,0,0)
}

