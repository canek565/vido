const fs = require('node:fs');
const path = require('node:path');

function bump(dir, kind = 'patch', write = false) {
  const index = ['major', 'minor', 'patch'].indexOf(kind);
  if (index < 0) throw Error('Expected patch, minor or major');
  const targets = [
    ['Cargo.toml', /(^\[package\]\r?\nname = "vido"\r?\nversion = ")([\d.]+)"/m],
    ['Cargo.lock', /(^name = "vido"\r?\nversion = ")([\d.]+)"/m],
    ['NOTICE.txt', /(^Vido )([\d.]+) /],
  ].map(([name, pattern]) => {
    const file = path.join(dir, name);
    const text = fs.readFileSync(file, 'utf8');
    const match = pattern.exec(text);
    if (!match) throw Error('Missing version in ' + name);
    return {file, text, version: match[2], start: match.index + match[1].length};
  });
  const current = targets[0].version;
  if (targets.some(t => t.version !== current)) throw Error('Version mismatch');
  const parts = current.split('.').map(Number);
  parts[index]++;
  parts.fill(0, index + 1);
  const next = parts.join('.');
  if (!require('./src/update.cjs').newer('v' + next, current)) throw Error('Invalid version');
  if (write) {
    for (const name of ['README.md', 'linux/README.md']) {
      const file = path.join(dir, name);
      if (!fs.existsSync(file)) continue;
      const text = fs.readFileSync(file, 'utf8');
      const updated = text.replace(/(releases\/download\/(?:linux-)?v|vido_)(\d+\.\d+\.\d+)(?=\/|_amd64\.deb)/g,
        (match, prefix, version) => version === current ? prefix + next : match);
      if (updated !== text) fs.writeFileSync(file, updated);
    }
    for (const {file, text, start} of targets) {
      fs.writeFileSync(file, text.slice(0, start) + next + text.slice(start + current.length));
    }
  }
  return next;
}

if (require.main === module) {
  const args = process.argv.slice(2);
  const write = args.at(-1) === '--write';
  if (write) args.pop();
  if (args.length > 1) throw Error('Usage: node version.cjs [patch|minor|major] [--write]');
  console.log(bump(__dirname, args[0], write));
}
module.exports = bump;
