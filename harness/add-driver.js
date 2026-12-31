// node add-driver.js <preprocessed mission source> <test steps> <out> : adds a test to a mission
// A test is a .txt file in the game's script language, or a .live file with one simple command per line.
const fs = require('fs');
const { addStart, logEnding } = require('./hook.js');
const { addLive } = require('./live.js');
const [, , src, steps, out] = process.argv;
let t = logEnding(fs.readFileSync(src, 'latin1').replace(/\r\n/g, '\n'), 'KATEST');
if (/\.live$/i.test(steps)) t = addLive(t);
else t = addStart(t, 'Test_Tick', 3) + '\n' + fs.readFileSync(steps, 'latin1').replace(/\r\n/g, '\n');
fs.writeFileSync(out, t.replace(/\n/g, '\r\n'), 'latin1');
