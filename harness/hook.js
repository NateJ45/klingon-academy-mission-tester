// Ways to add our own procedures to a mission's preprocessed source.
const count = (t, find) => t.split(find).length - 1;

// Has the mission call `name` when the briefing is over. The missions have two ways of saying that.
function addStart(t, name, seconds) {
  const flag = '   Mission_BriefingComplete := TRUE;', start = `   AddTimeDelayCallback(${name}, ${seconds});`;
  if (count(t, flag) === 1) t = t.replace(flag, flag + '\n' + start);
  else {
    const body = /^\s*procedure OnMissionBriefingComplete\s+begin\b(?:\s*variable\s+begin\b.*?\bend\b|\s*variable\b[^;]*;)*/gmis;
    const n = (t.match(body) || []).length;
    if (n !== 1) throw Error(`found the end of the briefing ${n} times, expected once`);
    t = t.replace(body, m => m + '\n' + start);
  }
  const first = /^\s*procedure OnMissionBriefingComplete;/mi;
  if (!first.test(t)) throw Error('found no place to announce ' + name);
  return t.replace(first, m => `${m}\nprocedure ${name};\nvariable Live_bOver := FALSE;`);
}

// Says in the log whether the mission was passed, and remembers that it is over. In the source this is the SetMissionPass macro.
const logEnding = (t, word) => t.replace(/bMissionPassed := \((TRUE|FALSE)\);/g,
  (m, v) => `begin ${m} Live_bOver := TRUE; debug("${word} mission ${v === 'TRUE' ? 'passed' : 'failed'}"); end`);

// The mission's own values: everything declared outside a procedure, after the part all missions share.
function values(t) {
  const shared = t.search(/^critical procedure Ship_LoadPlayer\([^;)]*\)\s*begin\b/mi);
  if (shared < 0) throw Error('found no shared part');
  const words = [...t.matchAll(/"[^"\n]*"|\/\/.*|\/\*[\s\S]*?\*\/|[A-Za-z_]\w*|:=|[^\s\w]/g)].filter(m => !/^\/[/*]/.test(m[0]));
  const names = [];
  let depth = 0, parens = 0;
  for (let i = 0; i < words.length; i++) {
    const w = words[i][0].toLowerCase();
    if (w === '(') parens++;
    else if (w === ')') parens--;
    else if (w === 'procedure') depth = 0;
    else if (w === 'begin') depth++;
    else if (w === 'end') depth--;
    else if (w === 'variable' && depth === 0 && parens === 0) {
      const block = words[i + 1][0].toLowerCase() === 'begin';
      const last = block ? 'end' : ';';
      if (block) i++;
      // a name comes first on its line or after a semicolon, and some lines have no semicolon at all
      for (let first = true; words[++i][0].toLowerCase() !== last; first = words[i][0] === ';') {
        const between = t.slice(words[i - 1].index + words[i - 1][0].length, words[i].index);
        const name = first || (block && between.includes('\n'));
        if (name && words[i].index > shared && words[i + 1][0] !== '[') names.push(words[i][0]);
      }
    }
  }
  return [...new Set(names)];
}
module.exports = { addStart, logEnding, values };
