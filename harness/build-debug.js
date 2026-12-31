// node build-debug.js <scripts folder> <out folder> [k01 k16 ...] : builds the debug version of the missions
// Each one keeps its debug lines, logs every change to an objective, and can be steered while it runs (live.js).
const fs = require('fs'), path = require('path'), { spawn } = require('child_process');
const { logEnding } = require('./hook.js'), { addLive } = require('./live.js');
const [, , scripts, out, ...only] = process.argv;
const all = Array.from({ length: 25 }, (_, i) => 'k' + String(i + 1).padStart(2, '0'));
const todo = (only.length ? only : all).map(m => m.toLowerCase());
const run = (cmd, args, cwd) => new Promise(done => {
  const p = spawn(cmd, args, { cwd, stdio: ['ignore', 'pipe', 'pipe'] });
  let text = '';
  p.stdout.on('data', d => text += d); p.stderr.on('data', d => text += d);
  const timer = setTimeout(() => p.kill(), 60000);
  p.on('error', e => { clearTimeout(timer); done([1, String(e)]); });
  p.on('close', code => { clearTimeout(timer); done([code, text]); });
});

// Only whole statements are changed, never a call inside an expression.
function logObjectives(source) {
  const wrap = (name, label) => {
    const call = new RegExp('(^|[;\\s])(' + name + '\\s*\\(([^;"]|"[^"]*")*\\)\\s*;)', 'gim');
    source = source.replace(call, (whole, before, statement, _l, at) => {
      const lead = source.slice(0, at + before.length).trimEnd();
      if (/(:=|[(+,=])$/.test(lead)) return whole;
      const args = split(statement.slice(statement.indexOf('(') + 1, statement.lastIndexOf(')')));
      if (args.length < 3) return whole;
      return `${before}begin debug("${label} " + ${args[1]} + "=" + ${args[2]}); ${statement} end`;
    });
  };
  wrap('shipSetObjectiveState', 'OBJECTIVE');
  wrap('ShipAddObjective', 'OBJECTIVE TEXT');
  return source;
}
function split(text) {
  const parts = ['']; let depth = 0, quoted = false;
  for (const c of text) {
    if (c === '"') quoted = !quoted;
    if (!quoted && c === '(') depth++;
    if (!quoted && c === ')') depth--;
    if (!quoted && c === ',' && depth === 0) parts.push(''); else parts[parts.length - 1] += c;
  }
  return parts.map(p => p.trim());
}

async function build(m) {
  const dir = path.join(out, 'build', m), src = path.join(dir, m + 'x.ssw');
  fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(dir, { recursive: true });
  const [bad, why] = await run('node', [path.join(__dirname, '..', 'tools', 'preprocess.js'), path.join(scripts, m, m + '.ssl'), src, '-D__DEBUG', ...(m === 'k12' ? ['-fixes=k12'] : [])]);
  if (bad) return `${m}: could not read the source. ${why.split('\n').find(l => /Error/.test(l)) || ''}`;
  const source = fs.readFileSync(src, 'latin1').replace(/\r\n/g, '\n');
  fs.writeFileSync(src, addLive(logEnding(logObjectives(source), 'LIVE')).replace(/\n/g, '\r\n'), 'latin1');
  const [, text] = await run(path.join(scripts, 'compile.exe'), [m + 'x.ssw'], dir);
  const made = path.join(dir, m + 'x.int');
  if (!fs.existsSync(made)) return `${m}: did not build. ${text.split('\n').find(l => /error!/i.test(l))?.trim() || ''}`;
  fs.copyFileSync(made, path.join(out, m.toUpperCase() + 'X.INT'));
  fs.rmSync(dir, { recursive: true, force: true });
}

(async () => {
  fs.mkdirSync(out, { recursive: true });
  const queue = [...todo], failed = [];
  await Promise.all([1, 2, 3, 4].map(async () => { while (queue.length) { const f = await build(queue.shift()); if (f) failed.push(f); } }));
  console.log(`built ${todo.length - failed.length} of ${todo.length} missions`);
  failed.sort().forEach(f => console.log('  ' + f));
})();
