// node command-numbers.js <scripts folder> <ka.exe> <work folder> <out.tsv> : lists every script command
// The names come from compile.exe. One tiny script per command gives its number and arguments.
// The function behind each number comes from ka.exe 1.0.2.
const fs = require('fs'), path = require('path'), { spawn } = require('child_process');
const [, , scripts, game, work, out] = process.argv;
const exe = path.resolve(scripts, 'compile.exe');
const b = fs.readFileSync(exe);

// the compiler fills its name table with: push id, push name, call
const pe = b.readUInt32LE(0x3c), count = b.readUInt16LE(pe + 6), opt = pe + 24, base = b.readUInt32LE(opt + 28);
const first = opt + b.readUInt16LE(pe + 20);
const sections = Array.from({ length: count }, (_, i) => first + i * 40)
  .map(s => ({ at: b.readUInt32LE(s + 12) + base, size: b.readUInt32LE(s + 16), file: b.readUInt32LE(s + 20) }));
function text(address) {
  const s = sections.find(s => address >= s.at && address < s.at + s.size);
  if (!s) return '';
  const from = address - s.at + s.file, to = b.indexOf(0, from);
  return b.toString('latin1', from, to);
}
const names = new Set();
for (let i = 0; i + 11 < b.length; i++) {
  if (b[i] !== 0x68 || b[i + 5] !== 0x68 || b[i + 10] !== 0xe8 || b.readUInt32LE(i + 6) > 0xffff) continue;
  const name = text(b.readUInt32LE(i + 1));
  if (/^[a-z_]\w{1,40}$/i.test(name)) names.add(name);
}

let serial = 0;
function compile(body) {
  const name = 't' + serial++, file = path.join(work, name);
  fs.writeFileSync(file + '.ssw', `procedure start; procedure start begin variable x; ${body} end`);
  return new Promise(done => {
    const p = spawn(exe, [name + '.ssw'], { cwd: work, stdio: ['ignore', 'pipe', 'pipe'] });
    let said = ''; p.stdout.on('data', d => said += d); p.stderr.on('data', d => said += d);
    const timer = setTimeout(() => p.kill(), 10000);
    p.on('close', () => {
      clearTimeout(timer);
      let code = null;
      if (/error!/i.test(said) === false && fs.existsSync(file + '.int')) code = fs.readFileSync(file + '.int');
      for (const e of ['.ssw', '.int']) fs.rmSync(file + e, { force: true });
      done({ code, error: (said.match(/Error! *(.*)/i) || [])[1] || '' });
    });
  });
}
const PUSH = [0xc001, 0x9001, 0x9801, 0xa001];
function numbers(code) {
  const n = code.readUInt32BE(42); let p = Infinity; const found = [];
  for (let i = 0; i < n; i++) { const v = code.readUInt32BE(46 + i * 24 + 16); if (v) p = Math.min(p, v); }
  while (p < code.length - 1) { const op = code.readUInt16BE(p); p += 2; if (PUSH.includes(op)) p += 4; else found.push(op); }
  return found;
}
async function learn(name, plain) {
  const last = [];
  for (const value of [true, false]) for (const filler of ['0', '"a"', 'start']) {
    for (let args = 0; args <= 24; args++) {
      const call = name + (args ? `(${Array(args).fill(filler).join(',')})` : '');
      const { code, error } = await compile(value ? `x := ${call};` : `${call};`);
      if (code) {
        const op = numbers(code).filter(o => o >= 0x8060 && !plain.has(o));
        if (op.length === 1) return { name, number: op[0], args, value };
        last.push(op.length ? 'several numbers' : 'no number (a constant or keyword)'); break;
      }
      last.push(error);
      if (args > 0 && !/['"]?[,(]['"]? *expected/.test(error)) break;
    }
  }
  return { name, error: last.at(-1), constant: last.includes('no number (a constant or keyword)') };
}
// ka.exe links each command with: mov edx, function; mov ecx, number; call registerScriptCommand
function functions(file) {
  const g = fs.readFileSync(file), at = 0x400000, register = 0x4B8D10, found = {};
  const pe = g.readUInt32LE(0x3c), opt = pe + 24, first = opt + g.readUInt16LE(pe + 20); // the first section holds the code
  const start = g.readUInt32LE(first + 12) + at, size = g.readUInt32LE(first + 16), from = g.readUInt32LE(first + 20);
  for (let i = from + 20; i < from + size - 5; i++) {
    if (g[i] !== 0xe8 || i - from + start + 5 + g.readInt32LE(i + 1) !== register) continue;
    let number, address;
    for (let j = i - 5; j >= i - 20; j--) {
      const v = g.readUInt32LE(j + 1);
      if (number === undefined && g[j] === 0xb9 && v >= 0x8000 && v < 0x8300) number = v;
      if (address === undefined && g[j] === 0xba && v >= start && v < start + size) address = v;
    }
    if (number !== undefined && address !== undefined) found[number] = address;
  }
  return found;
}
(async () => {
  const behind = functions(game);
  fs.mkdirSync(work, { recursive: true });
  const plain = new Set(numbers((await compile('x := 0;')).code));
  const todo = [...names], done = [];
  await Promise.all(Array.from({ length: 8 }, async () => { while (todo.length) done.push(await learn(todo.shift(), plain)); }));
  done.sort((a, b) => (a.number ?? 1e9) - (b.number ?? 1e9) || a.name.localeCompare(b.name));
  const ok = done.filter(d => d.number), hex = (n, w) => n.toString(16).toUpperCase().padStart(w, '0');
  fs.writeFileSync(out, [
    '# Every script command: its number in a compiled script, its arguments, and the function behind it in ka.exe 1.0.2.',
    '# Names come from the compiler, so they are in small letters. No address means the released game has no function for it.',
    '# number\tname\targuments\tgives a value\taddress',
    ...ok.map(d => [hex(d.number, 4), d.name, d.args, d.value ? 'yes' : 'no', behind[d.number] ? hex(behind[d.number], 8) : ''].join('\t')),
  ].join('\n') + '\n');
  console.log(`${names.size} names: ${ok.length} commands, ${done.filter(d => d.constant).length} constants, ${done.filter(d => !d.number && !d.constant).length} not worked out`);
  console.log(`${ok.filter(d => behind[d.number]).length} have a function in ka.exe`);
})();
