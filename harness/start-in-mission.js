// node start-in-mission.js <main.int> <mission.int> <out> : a menu script that starts one mission straight away
const fs=require('fs');const b=fs.readFileSync(process.argv[2]);const n=b.readUInt32BE(42),P=46+n*24,isz=b.readUInt32BE(P);
const SP=P+4+isz+4,ssz=b.readUInt32BE(SP);let slot;let q=SP+4;while(q<SP+4+ssz){const l=b.readUInt16BE(q);if(!l||l===0xffff)break;const s=b.toString('latin1',q+2,q+2+l).replace(/\0+$/,'');if(s==='Unable to load mission.')slot=q+2;q+=2+l}
if(!slot)throw 'no slot';const m=process.argv[3];if(m.length>22)throw 'name too long';b.fill(0,slot,slot+24);b.write(m,slot,'latin1');const sref=slot-SP;
const e=46+29*24;const o=b.readUInt32BE(e+16);const want=Buffer.from('802b','hex');if(!b.subarray(o,o+2).equals(want))throw 'PlayIntroMovies not where expected';
const cut=o+2;
const parts=[];const w=x=>{const t=Buffer.alloc(2);t.writeUInt16BE(x);parts.push(t)},i=(v,op=0xc001)=>{const t=Buffer.alloc(6);t.writeUInt16BE(op);t.writeUInt32BE(v,2);parts.push(t)};
// replace the call to ShowSplashScreen: 
const at=b.length;const back=at+6+2+6+6+6+2;i(back);w(0x800d);i(sref,0x9001);i(1);i(35);w(0x8005);w(0x801a);i(0);w(0x800d);w(0x8019);w(0x802a);w(0x8029);w(0x800c);w(0x801c);
b.writeUInt16BE(0xc001,cut);b.writeUInt32BE(at,cut+2);b.writeUInt16BE(0x8004,cut+6); // jump
fs.writeFileSync(process.argv[4],Buffer.concat([b,...parts]));console.log('PlayIntroMovies at',o,'cut',cut,'new code at',at,'string ref',sref)
