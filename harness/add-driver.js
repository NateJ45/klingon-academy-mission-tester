// node add-driver.js <preprocessed mission source> <test steps> <out> : adds a test to a mission
const fs=require('fs');const [,,src,drv,out]=process.argv;let t=fs.readFileSync(src,'latin1').replace(/\r\n/g,'\n');
const once=(what,find)=>{const n=t.split(find).length-1;if(n!==1)throw Error(`${what}: found "${find}" ${n} times, expected once`)};
// The test starts when the briefing is over. The missions have two ways of saying that.
const flag='   Mission_BriefingComplete := TRUE;',start='   AddTimeDelayCallback(Test_Tick, 3);';
if(t.includes(flag)){once('hook',flag);t=t.replace(flag,flag+'\n'+start)}
else{
  const body=/^procedure OnMissionBriefingComplete\s+begin\b(?:\s*variable[^;]*;)*/gm;const n=(t.match(body)||[]).length;
  if(n!==1)throw Error(`hook: found the end of the briefing ${n} times, expected once`);
  t=t.replace(body,m=>m+'\n'+start);
}
// say in the log whether the mission was passed; in the source this is the SetMissionPass macro
t=t.replace(/bMissionPassed := \((TRUE|FALSE)\);/g,(m,v)=>`${m} debug("KATEST mission ${v==='TRUE'?'passed':'failed'}");`);
const d=['procedure Mission_FinishBriefing;','procedure OnMissionBriefingComplete;'].find(d=>t.includes(d));once('declaration',d);
t=t.replace(d,d+'\nprocedure Test_Tick;');
fs.writeFileSync(out,(t+'\n'+fs.readFileSync(drv,'latin1').replace(/\r\n/g,'\n')).replace(/\n/g,'\r\n'),'latin1');
