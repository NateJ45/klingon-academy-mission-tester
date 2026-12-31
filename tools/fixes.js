// node tools/fixes.js <scripts folder> <mission> <out folder> : writes fixed copies of the mission's files
// Your scripts folder is only read. Used by preprocess.js too, with -fixes=<mission>.
const fs = require('fs'), path = require('path');

const load = mission => {
  if (!/^k\d\d$/i.test(mission)) throw Error('not a mission name: ' + mission);
  const file = path.join(__dirname, '..', 'fixes', mission.toLowerCase() + '.js');
  if (!fs.existsSync(file)) throw Error('there are no fixes for ' + mission);
  return require(file);
};

// The part of the file an edit may touch: one procedure's body, or the whole file.
function range(text, edit) {
  if (!edit.procedure) return [0, text.length];
  const start = text.search(new RegExp('^procedure\\s+' + edit.procedure + '\\b[^;]*\\bbegin', 'im'));
  if (start < 0) throw Error(`${edit.file} has no procedure ${edit.procedure}`);
  const next = text.slice(start + 1).search(/^procedure\s/im);
  return [start, next < 0 ? text.length : start + 1 + next];
}

function applyTo(name, text, fixes) {
  const crlf = text.includes('\r\n');
  text = text.replace(/\r\n/g, '\n');
  for (const fix of fixes) for (const edit of fix.edits) {
    if (edit.file.toLowerCase() !== name.toLowerCase()) continue;
    const [from, to] = range(text, edit);
    const at = [];
    for (let i = text.indexOf(edit.find, from); i >= 0 && i < to; i = text.indexOf(edit.find, i + 1)) {
      const line = text.slice(text.lastIndexOf('\n', i) + 1, i);
      if (!line.includes('//')) at.push(i);
    }
    if (at.length !== 1) throw Error(`${fix.name}: found "${edit.find}" ${at.length} times in ${name}, expected once`);
    const end = at[0] + edit.find.length;
    const indent = text.slice(text.lastIndexOf('\n', at[0]) + 1).match(/^[ \t]*/)[0];
    const note = `// Fix: ${fix.name}\n`, tab = s => s.replace(/\n/g, '\n' + indent);
    const added = edit.replace
      ?? (edit.addBefore ? tab(`${note}${edit.addBefore}\n`) + edit.find : edit.find + tab(`\n${note}${edit.add}`));
    text = text.slice(0, at[0]) + added + text.slice(end);
  }
  return crlf ? text.replace(/\n/g, '\r\n') : text;
}

module.exports = { load, applyTo };

if (require.main === module) {
  const [, , scripts, mission, out] = process.argv;
  if (!out) { console.error('node tools/fixes.js <scripts folder> <mission> <out folder>'); process.exit(2); }
  const fixes = load(mission);
  const inside = path.relative(path.resolve(scripts), path.resolve(out));
  if (!inside.startsWith('..') && !path.isAbsolute(inside)) throw Error('choose an out folder outside your scripts folder');
  const folder = path.join(scripts, fs.readdirSync(scripts).find(f => f.toLowerCase() === mission.toLowerCase()) ?? mission);
  const names = new Set(fixes.flatMap(f => f.edits.map(e => e.file.toLowerCase())));
  const found = fs.readdirSync(folder).filter(f => names.has(f.toLowerCase()));
  if (found.length !== names.size) throw Error('missing a file in ' + folder);
  fs.mkdirSync(out, { recursive: true });
  for (const f of found) {
    fs.writeFileSync(path.join(out, f), applyTo(f, fs.readFileSync(path.join(folder, f), 'latin1'), fixes), 'latin1');
    console.log('wrote', path.join(out, f));
  }
  for (const f of fixes) console.log(`${f.name}: ${f.about}`);
}
