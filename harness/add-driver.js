// node add-driver.js <preprocessed mission source> <test steps> <out> : adds a test to a mission
const fs=require('fs');const [,,src,drv,out]=process.argv;let t=fs.readFileSync(src,'latin1').replace(/\r\n/g,'\n');
const hook='   Mission_BriefingComplete := TRUE;';if(t.split(hook).length!==2)throw 'hook found '+(t.split(hook).length-1);
t=t.replace(hook,hook+'\n   AddTimeDelayCallback(Test_Tick, 3);');
const d='procedure Mission_FinishBriefing;';if(t.split(d).length!==2)throw 'decl '+(t.split(d).length-1);
t=t.replace(d,d+'\nprocedure Test_Tick;');
fs.writeFileSync(out,(t+'\n'+fs.readFileSync(drv,'latin1').replace(/\r\n/g,'\n')).replace(/\n/g,'\r\n'),'latin1');
