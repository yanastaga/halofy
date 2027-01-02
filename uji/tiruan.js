// Spotify tiruan untuk uji: Web API + login di 8990, Soloist (WebSocket) di 8991. Semua data karangan.
const http=require("http"),crypto=require("crypto"),fs=require("fs");
const G=[...Array(34).keys()].map(i=>"http://127.0.0.1:8993/"+i+".png");
const AR=["Nova Hale","Paper Comets","Velvet Orbit","June Arcade","Solène Mar","Low Tide Club","Kairo Vance","The Night Bakery","Ivory Static"];
const AL=["Glass Season","Slow Neon","Violet Hours","Golden Static","Ember Line","Deep Garden","Blue Rooms","Afterglow","White Signal","Dune Letters","Cold Water","Orchid FM","Second Sunset","Tidal Memory","Moon Over Nine","Yellow River Road","Copper Sky","Greenhouse","Indigo Loops","Fever Bloom","Quiet Planets","Honey Dusk","Northern Wire"];
const TR=["Glass Season","Slow Neon","Midnight Postcards","Runaway Satellite","Ember Line","Greenhouse Hearts","Blue Rooms","Afterglow Drive","White Signal","Dune Letters","Hold the Skyline","Orchid FM","Second Sunset","Tidal Memory","Moon Over Nine","Yellow River Road","Copper Sky","Wildflower Radio","Indigo Loops","Fever Bloom","Quiet Planets","Honey Dusk","Northern Wire","Paper Lanterns","Soft Machines","Velvet Avenue","Halfway to June","Static Garden","Silver Tongue","Lighthouse"];
const tgl=n=>new Date(Date.now()-n*864e5).toISOString().slice(0,10);
const id=(p,i)=>(p+String(i)).padEnd(22,"x").slice(0,22);
const im=i=>[{url:G[i%G.length],width:300,height:300}];
const artis=i=>({uri:"spotify:artist:"+id("Ar",i),id:id("Ar",i),name:AR[i%9],type:"artist",images:im(9+i%9),genres:["indie"]});
const album=i=>({uri:"spotify:album:"+id("Al",i%23),id:id("Al",i%23),name:AL[i%23],type:"album",images:im(i%23),artists:[artis(i%9)],release_date:i%5==4?tgl(i%23):(2010+i%14)+"-05-0"+(i%9+1),album_type:["album","single","album","single"][i%23%4],total_tracks:[10,1,12,6][i%23%4]});
let lagu=i=>({uri:"spotify:track:"+id("Tr",i),id:id("Tr",i),name:TR[i%30],type:"track",duration_ms:180000+i*700,explicit:i%5==0,artists:[artis(i%9),artis((i+1)%9)],album:album(i)});
const st={pl:{},suka:[...Array(130).keys()],log:[],ga:0};
const plb=(k,n,d,own,l)=>st.pl[id("Pl",k)]={name:n,description:d,public:true,owner:own?"saya":"orang",l};
plb(1,"Late Night Drive","Neon, rain and empty roads. For the long way home.",1,[0,7,3,12,16,1,21,14,25,18,6,10]);plb(2,"Soft Focus","Quiet songs for deep work.",1,[...Array(30).keys()].map(i=>(i*7+4)%30));plb(3,"Sunday Kitchen","",1,[9,15,21,5,17,26]);plb(4,"Glass & Gold","",1,[2,8,11,19,23,28]);plb(5,"Gym but Pretty","",0,[4,13,22,27]);
const pl=k=>{const p=st.pl[k];return{uri:"spotify:playlist:"+k,id:k,name:p.name,description:p.description,public:p.public,type:"playlist",images:p.sampul?im(5):im({1:23,2:18,3:9,4:27,5:4}[k[2]]??5),owner:{id:p.owner,display_name:p.owner=="saya"?"You":"June"},snapshot_id:"v"+p.l.join("").length+p.l.join(""),items:{total:p.l.length}}};
const nu=u=>parseInt(u.split(":")[2].slice(2),10);
const hal=(l,q,f,m=50)=>{const o=+(q.get("offset")||0),n=Math.min(+(q.get("limit")||20),m);return{total:l.length,offset:o,limit:n,items:l.slice(o,o+n).map(f)}};
// ---- pemutar
const S={masuk:!!process.env.MASUK,aktif:!!process.env.MASUK,main:false,i:0,l:[],ctx:null,pos:0,at:Date.now(),vol:70,acak:false,ulang:"off",ant:[]};
const ws=new Set();
const pos=()=>S.main?S.pos+Date.now()-S.at:S.pos;const tandai=p=>{S.pos=p;S.at=Date.now()};
const ent=(u,ty,n,x={})=>({uri:u,entity_type:ty,decorations:{identity:{name:n},...x}});
const etr=i=>{const t=lagu(i);return ent(t.uri,"track",t.name,{visual_identity:{cover:[{url:t.album.images[0].url,size:"default"}]},parent:{entity:ent(t.album.uri,"album",t.album.name)},creators:t.artists.map(a=>({entity:ent(a.uri,"artist",a.name)})),playback:{duration_ms:t.duration_ms,content_ratings:[]}})};
const ps=()=>({position_ms:pos(),timestamp_ms:Date.now(),speed:S.main?1:0});
const snap=()=>({type:"playback_state",status:S.l.length?(S.main?"playing":"paused"):"idle",item:S.l.length?etr(S.l[S.i]):{uri:"",entity_type:"",decorations:{}},context:S.ctx?ent(S.ctx,"playlist",(st.pl[S.ctx.split(":")[2]]||{name:"Album"}).name):ent("spotify:webapi:abc","unknown",""),position:ps(),volume:S.vol,is_active:S.aktif,options:{shuffle:S.acak,repeat:S.ulang,playback_speed:1,modes:{}},available_actions:{}});
const auth=()=>({type:"auth_state",logged_in:S.masuk,is_active:S.aktif,device_name:"Halofy"});
const fr=(o,op=1)=>{const b=Buffer.from(typeof o=="string"?o:JSON.stringify(o));const h=b.length<126?Buffer.from([0x80|op,b.length]):b.length<65536?Buffer.from([0x80|op,126,b.length>>8,b.length&255]):null;return Buffer.concat([h,b])};
const siar=o=>ws.forEach(s=>s.write(fr(o)));const semua=()=>{siar(snap());siar({type:"position_sync",position:ps()})};
const mulai=(l,i,c)=>{S.acak=false;S.l=l;S.i=i;S.ctx=c;S.main=true;S.aktif=true;tandai(0);semua()};
const lanjut=()=>{if(S.ant.length){S.l.splice(S.i+1,0,S.ant.shift())}S.i=(S.i+1)%S.l.length;tandai(0);semua()};
setInterval(()=>{if(S.main&&S.l.length&&pos()>lagu(S.l[S.i]).duration_ms)lanjut()},500);
function cmd(c,s){st.log.push("ws "+c.command+(c.uri?" "+c.uri:"")+("enabled"in c?" "+c.enabled:"")+("volume"in c?" "+c.volume:"")+("position_ms"in c?" "+c.position_ms:""));
 const bls=o=>s.write(fr(o));const u=c.uri;
 if(c.command=="get_auth_state")return bls(auth());if(!S.masuk)return bls({type:"error",message:"command requires authentication"});
 if(c.command=="get_state")return bls(snap());
 if(c.command=="get_queue"){const a=S.ant.map(i=>[i,"queue"]).concat(S.l.slice(S.i+1).map(i=>[i,"context"])).slice(0,c.limit||999);return bls({type:"queue_changed",previous:[],upcoming:a.map(([i,k],n)=>({uid:"x"+n,source:k,item:n<6?etr(i):{uri:"spotify:track:"+id("Tr",i),entity_type:"track",decorations:{}}}))})}
 bls({type:"command_result",command:c.command});
 if(c.command=="play"){if(!u){tandai(pos());S.main=true;S.at=Date.now();S.aktif=true;semua()}else if(u.includes(":track:"))mulai([nu(u),50,51,52],0,null);else if(u.includes(":playlist:")){const p=st.pl[u.split(":")[2]];if(p&&p.l.length)mulai([...p.l],0,u)}else mulai([3,26,49],0,u)}
 if(c.command=="pause"){tandai(pos());S.main=false;semua()}
 if(c.command=="skip_next")lanjut();if(c.command=="skip_prev"){S.i=Math.max(0,S.i-1);tandai(0);semua()}
 if(c.command=="seek"){tandai(c.position_ms);siar({type:"position_sync",position:ps()})}
 if(c.command=="set_volume"){S.vol=c.volume;siar({type:"volume_changed",volume:S.vol})}
 if(c.command=="set_shuffle"){S.acak=c.enabled;siar({type:"options_changed",options:snap().options})}
 if(c.command=="set_repeat_track"){S.ulang=c.enabled?"track":S.ulang=="track"?"off":S.ulang;siar({type:"options_changed",options:snap().options})}
 if(c.command=="set_repeat_context"){S.ulang=c.enabled?"context":S.ulang=="context"?"off":S.ulang;siar({type:"options_changed",options:snap().options})}
 if(c.command=="add_to_queue")S.ant.push(nu(u));if(c.command=="activate"){S.aktif=true;siar({type:"device_changed",is_active:true,device_name:"Halofy"})}}
const w=http.createServer();w.on("upgrade",(r,s)=>{s.write("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: "+crypto.createHash("sha1").update(r.headers["sec-websocket-key"]+"258EAFA5-E914-47DA-95CA-C5AB0DC85B11").digest("base64")+"\r\n\r\n");ws.add(s);s.on("close",()=>ws.delete(s));s.on("error",()=>ws.delete(s));
 s.write(fr(auth()));const asli=s.write.bind(s);if(S.masuk){const b=fr(snap());asli(b.subarray(0,70));const tahan=[];s.write=x=>tahan.push(x);setTimeout(()=>{s.write=asli;asli(b.subarray(70));tahan.forEach(x=>asli(x))},15)}setTimeout(()=>s.writable&&s.write(fr("p",9)),40);s.on("end",()=>s.end());
 let b=Buffer.alloc(0);s.on("data",d=>{b=Buffer.concat([b,d]);for(;;){if(b.length<6)return;let n=b[1]&127,h=2;if(n==126){n=b.readUInt16BE(2);h=4}if(b.length<h+4+n)return;const m=b.subarray(h,h+4),x=Buffer.from(b.subarray(h+4,h+4+n).map((c,i)=>c^m[i%4]));const op=b[0]&15;b=b.subarray(h+4+n);if(op==1)cmd(JSON.parse(x),s);if(op==10)st.pong=(st.pong||0)+1}})});
w.listen(8991,"127.0.0.1");
// ---- Web API
let izin="A0",segar="R0",tantang="",putar=0;
http.createServer((r,o)=>{let b=[];r.on("data",x=>b.push(x));r.on("end",async()=>{const raw=Buffer.concat(b).toString(),u=new URL(r.url,"http://x"),q=u.searchParams,p=u.pathname;
 const j=(v,k=200,h={})=>{o.writeHead(k,{"Content-Type":"application/json",...h});o.end(v===undefined?"":JSON.stringify(v))};const e=(k,m,reason)=>j({error:{status:k,message:m,reason}},k);
 if(p=="/uji"){const c=q.get("c");if(c=="masuk"){S.masuk=true;S.aktif=true;siar(auth())}if(c=="keluar"){S.masuk=false;siar(auth())}if(c=="batas")st.batas=+q.get("n");if(c=="gagal")st.gagal=1;if(c=="lambat")st.lambat=+q.get("n");if(c=="macet")st.macet=+q.get("n");if(c=="basi")izin="kedaluwarsa";if(c=="cabut"){izin="x";segar="x"}if(c=="putus")ws.forEach(s=>s.destroy());if(c=="bersih")st.log=[];return j({log:st.log,pl:Object.fromEntries(Object.entries(st.pl).map(([k,v])=>[k,{...v,l:v.l.slice(0,14)}])),suka:st.suka.slice(0,4),S:{...S,l:S.l.slice(0,5),pos:pos()},pong:st.pong,ws:ws.size})}
 if(p=="/authorize"){tantang=q.get("code_challenge");st.scope=q.get("scope");o.writeHead(302,{Location:q.get("redirect_uri")+"?code=KODE&state="+(q.get("palsu")||q.get("state"))});return o.end()}
 if(p=="/api/token"){const f=new URLSearchParams(raw);st.log.push("token "+f.get("grant_type"));
  if(f.get("grant_type")=="authorization_code"){const s=crypto.createHash("sha256").update(f.get("code_verifier")).digest("base64url");if(s!==tantang||f.get("code")!="KODE")return j({error:"invalid_grant"},400)}else if((segar=="x"||!/^R\d+$/.test(f.get("refresh_token"))))return j({error:"invalid_grant"},400);
  putar++;izin="A"+putar;segar="R"+putar;return j({access_token:izin,refresh_token:segar,token_type:"Bearer",expires_in:3600,scope:""})}
 st.log.push(r.method+" "+r.url.slice(0,190)+(raw?" "+raw.slice(0,150):""));
 if(r.headers.authorization!=="Bearer "+izin)return e(401,"The access token expired");
 if(st.lambat&&(r.method!="GET"||p.includes("/items")))await new Promise(z=>setTimeout(z,st.lambat));
 if(st.macet&&r.method=="GET"&&p.includes("/items")){st.macet--;return e(500,"macet")}
 if(st.gagal&&r.method!="GET"){st.gagal=0;return e(403,"Sengaja gagal")}
 if(st.batas>0){st.batas--;return j({error:{status:429,message:"Too many requests"}},429,{"Retry-After":"1"})}
 const a=p.replace("/v1/","").split("/"),J=raw&&r.headers["content-type"]=="application/json"?JSON.parse(raw):{};
if(p=="/v1/episodes")return j({episodes:q.get("ids").split(",").map(x=>{const i=+x.slice(2).replace(/x+$/,"");return{uri:"spotify:episode:"+x,id:x,name:"Episode "+(30-i),type:"episode",duration_ms:9e5+i*6e4,release_date:tgl(i*7),images:im(i),show:{uri:"spotify:show:"+id("Sh",1),name:"Liner Notes"}}})});
 if(p=="/v1/me")return j({id:"saya",display_name:"You",product:"premium",images:im(3)});
 if(a[0]=="search"){const k=q.get("type").split(","),n=+q.get("limit"),m=+q.get("offset"),r_={};if(n>10)return e(400,"Invalid limit");const F={track:lagu,artist:artis,album,playlist:i=>i%3==1?null:pl(id("Pl",i%3+1)),show:i=>({uri:"spotify:show:"+id("Sh",i),name:"Show "+i,publisher:"Pub",type:"show",images:im(i),description:"d"}),episode:i=>({uri:"spotify:episode:"+id("Ep",i),name:"Episode "+i,type:"episode",duration_ms:9e5,images:im(i)})};k.forEach(t=>r_[t+"s"]={total:99,items:[...Array(n).keys()].map(i=>F[t](i+(m&&m-3)+20))});return j(r_)}
 if(a[0]=="me"&&a[1]=="playlists"){if(r.method=="POST"){const k=id("Pl",9+Object.keys(st.pl).length);if("description"in J&&!J.description)return e(400,"empty description");st.pl[k]={name:J.name,description:J.description||"",public:J.public,owner:"saya",l:[]};return j(pl(k),201)}return j(hal(Object.keys(st.pl),q,pl))}
 if(p=="/v1/me/albums")return j(hal([1,4,7],q,i=>({added_at:"2026-1"+(i%3)+"-01T00:00:00Z",album:album(i)})));if(p=="/v1/me/shows")return j(hal([1],q,i=>({added_at:"2026-12-20T00:00:00Z",show:{uri:"spotify:show:"+id("Sh",i),name:"Liner Notes",publisher:"The Night Bakery",images:im(i)}})));
 if(p=="/v1/me/following")return j({artists:{items:[0,2,5,6].map(artis),cursors:{after:null}}});
 if(p=="/v1/me/tracks")return j(hal(st.suka,q,i=>({added_at:tgl(i)+"T01:00:00Z",track:lagu(i)})));
 if(p=="/v1/me/library/contains")return j(q.get("uris").split(",").map(u=>u.includes(":track:")?st.suka.includes(nu(u)):u.includes(":playlist:")?!!st.pl[u.split(":")[2]]:false));
 if(p=="/v1/me/library"){for(const u of q.get("uris").split(",")){if(u.includes(":track:")){st.suka=st.suka.filter(x=>x!=nu(u));if(r.method=="PUT")st.suka.unshift(nu(u))}else if(r.method=="DELETE")delete st.pl[u.split(":")[2]]}return j()}
 if(p=="/v1/me/top/tracks")return j({items:[...Array(50).keys()].map(lagu)});if(p=="/v1/me/top/artists")return j({items:[...Array(9).keys()].map(artis)});
 if(p=="/v1/me/player/recently-played")return j({items:[7,12,18,23].map(i=>({track:lagu(i)}))});
 if(p=="/v1/me/player/devices")return j({devices:[...(S.masuk?[{id:"alat123",name:"Halofy",type:"Speaker",is_active:S.aktif,volume_percent:S.vol}]:[]),{id:"hp1",name:"HP uji",type:"Smartphone",is_active:!S.aktif,volume_percent:50}]});
 if(p=="/v1/me/player/play"){if(q.get("device_id")!="alat123")return e(404,"Device not found","NO_ACTIVE_DEVICE");if(J.context_uri){const k=J.context_uri.split(":");if(k[1]=="playlist"&&!st.pl[k[2]])return e(404,"Resource not found");const l=k[1]=="playlist"?[...st.pl[k[2]].l]:[3,26,49];const i=l.findIndex(x=>lagu(x).uri==J.offset.uri);mulai(l,Math.max(0,i),J.context_uri)}else mulai(J.uris.map(nu),J.offset?.position||0,null);o.writeHead(204);return o.end()}
 if(p=="/v1/me/player"){S.aktif=J.device_ids[0]=="alat123";siar({type:"device_changed",is_active:S.aktif});o.writeHead(204);return o.end()}
 if(a[0]=="playlists"){const P=st.pl[a[1]];if(!P)return e(404,"Resource not found");if(!a[2]){if(r.method=="GET")return j(pl(a[1]));if("description"in J&&!J.description)return e(400,"empty description");Object.assign(P,J);return j()}
  if(a[2]=="images"){st.log.push("gambar "+r.headers["content-type"]+" "+raw.length+" "+raw.slice(0,4));P.sampul=1;return j(undefined,202)}
  if(r.method=="GET")return j(hal(P.l,q,i=>({added_at:tgl(400-i)+"T01:00:00Z",item:lagu(i)}),100));
  if(P.owner!="saya")return e(403,"forbidden");
  if(r.method=="POST"){P.l.splice(J.position??P.l.length,0,...J.uris.map(nu));return j({snapshot_id:"s"},201)}
  if(r.method=="DELETE"){const h=J.items.map(x=>nu(x.uri));P.l=P.l.filter(x=>!h.includes(x));return j({snapshot_id:"s"})}
  if(r.method=="PUT"){const n=J.range_length||1,x=P.l.splice(J.range_start,n);P.l.splice(J.insert_before-(J.insert_before>J.range_start?n:0),0,...x);return j({snapshot_id:"s"})}}
 if(a[0]=="albums"&&a[1]){const l=[3,26,49,72];if(a[2])return j(hal(l,q,lagu));return j({...album(nu("::"+a[1])),tracks:{total:4,items:l.map(i=>{const t=lagu(i);delete t.album;return t})}})}
 if(a[0]=="artists"&&a[2]=="albums"){const i=nu("::"+a[1]);return j(hal([...Array(23).keys()].filter(k=>k%9==i%9||k<12),q,album,10))}
 if(a[0]=="shows"&&a[2])return j(hal([...Array(30).keys()],q,i=>({uri:"spotify:episode:"+id("Ep",i),id:id("Ep",i),name:"Episode "+(30-i)+": Notes on Quiet Records",type:"episode",duration_ms:9e5+i*6e4,release_date:tgl(i*7),description:"A talk about records.",images:im(i),resume_point:{fully_played:i==2,resume_position_ms:i==1?3e5:0}})));
 if(q.get("ids")){const F={tracks:lagu,albums:album,artists:artis}[a[0]];if(F)return j({[a[0]]:q.get("ids").split(",").map(x=>F(nu("::"+x)))})}
 e(404,"tidak ada "+p)})}).listen(8990,"127.0.0.1",()=>console.log("siap"));

// ---- lirik karangan
const L=["The city folds its lights away","I trace your name on frosted panes","A thousand little suns at play","All melting slowly into rain","And we were only passing through","But every color looked like you","It's a glass season","Everything shines before it breaks","It's a glass season","So hold me softly, for both our sakes","Turn the skyline upside down","Let the river wear the crown","I'll be the echo, you be the sound","It's a glass season","Everything shines before it breaks"];
const sy=L.map((x,i)=>{const s=3+i*4.2;return`[00:${"0".repeat(s%60<10?1:0)}${(s%60).toFixed(2)}] ${x}`.replace("[00:",`[0${Math.floor(s/60)}:`)}).join("\n");
http.createServer((r,o)=>{const u=new URL(r.url,"http://x"),h={trackName:"Glass Season",artistName:"Nova Hale",albumName:"Glass Season",id:1,duration:180,instrumental:false,plainLyrics:L.join("\n"),syncedLyrics:sy};
 const c=/glass/i.test(u.search);o.writeHead(c||u.pathname.includes("search")?200:404,{"Content-Type":"application/json"});o.end(JSON.stringify(u.pathname.includes("search")?(c?[h]:[]):(c?h:{})))}).listen(8992,"127.0.0.1");
// Cover karangan: gradasi dengan beberapa lingkaran, dibuat langsung sebagai PNG.
const zlib=require("zlib"),crc=b=>{let c=~0;for(const x of b){c^=x;for(let k=0;k<8;k++)c=c>>>1^(c&1?0xedb88320:0)}return~c>>>0};
const kep=(n,b)=>{const d=Buffer.concat([Buffer.from(n),b]),o=Buffer.alloc(d.length+8);o.writeUInt32BE(b.length,0);d.copy(o,4);o.writeUInt32BE(crc(d),d.length+4);return o};
const rona=(h,l)=>[0,8,4].map(n=>{const k=(n+h/30)%12;return 255*(l-.42*Math.max(-1,Math.min(k-3,9-k,1)))});
const png=i=>{const N=300,p=Buffer.alloc(N*(N*3+1));const a=rona(i*47%360,.34),b=rona((i*47+70)%360,.58),c=rona((i*47+160)%360,.66);
 for(let y=0;y<N;y++)for(let x=0;x<N;x++){const z=(x+y)/N/2,r=Math.hypot(x-150-60*Math.sin(i),y-150-50*Math.cos(i*2)),q=r<96&&(r/16|0)%2==0?.75:0;for(let k=0;k<3;k++)p[y*(N*3+1)+1+x*3+k]=Math.max(0,Math.min(255,(a[k]*(1-z)+b[k]*z)*(1-q)+c[k]*q))}
 const h=Buffer.alloc(13);h.writeUInt32BE(N,0);h.writeUInt32BE(N,4);h[8]=8;h[9]=2;return Buffer.concat([Buffer.from("89504e470d0a1a0a","hex"),kep("IHDR",h),kep("IDAT",zlib.deflateSync(p)),kep("IEND",Buffer.alloc(0))])};
const simp={};http.createServer((r,o)=>{const i=parseInt(r.url.slice(1),10)||0;o.writeHead(200,{"Content-Type":"image/png"});o.end(simp[i]??=png(i))}).listen(8993,"127.0.0.1");
