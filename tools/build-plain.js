// node build-plain.js <scripts folder> <out folder> [-fixes] [k01 k16 ...] : builds missions for `ka-tools play` and `explore`
// Each mission gets a folder with its compiled script and plain.ssw, which holds the variable names.
const fs = require('fs'), path = require('path'), { spawn } = require('child_process');
const args = process.argv.slice(2), fixed = args.includes('-fixes');
const [scripts, out, ...only] = args.filter(a => a !== '-fixes');
if (!out) { console.log('node build-plain.js <scripts folder> <out folder> [-fixes] [k01 k16 ...]'); process.exit(2); }
const all = Array.from({ length: 25 }, (_, i) => 'k' + String(i + 1).padStart(2, '0'));
const todo = (only.length ? only : all).map(m => m.toLowerCase());
const run = (cmd, args, cwd) => new Promise(done => {
  const p = spawn(cmd, args, { cwd, stdio: ['ignore', 'ignore', cmd === 'node' ? 'inherit' : 'ignore'], timeout: 60000 });
  p.on('error', () => done(1)); p.on('close', done);
});
async function build(name) {
  const dir = path.join(out, name), up = name.toUpperCase();
  const main = [up + '.SSL', name + '.ssl'].map(f => path.join(scripts, up, f)).find(f => fs.existsSync(f));
  if (!main) return `${name}: no source`;
  fs.mkdirSync(dir, { recursive: true });
  const target = path.join(dir, name + 'x.int');
  fs.rmSync(target, { force: true });
  // mission 12 doesn't compile without its fix
  const patch = (fixed || name === 'k12') && fs.existsSync(path.join(__dirname, '..', 'fixes', name + '.js'));
  await run('node', [path.join(__dirname, 'preprocess.js'), main, path.join(dir, 'plain.ssw'), '-D__DEBUG', ...(patch ? ['-fixes=' + name] : [])]);
  fs.copyFileSync(path.join(dir, 'plain.ssw'), path.join(dir, name + 'x.ssw'));
  await run(path.resolve(scripts, 'compile.exe'), [name + 'x.ssw'], dir);
  fs.rmSync(path.join(dir, name + 'x.ssw'));
  return fs.existsSync(target) ? `${name}: ready${patch ? ', with fixes' : ''}` : `${name}: does not compile`;
}
(async () => {
  const waiting = [...todo];
  const work = async () => { while (waiting.length) console.log(await build(waiting.shift())); };
  await Promise.all(Array.from({ length: 6 }, work));
})();
