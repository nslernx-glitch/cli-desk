const fs = require('fs');
fs.mkdirSync('ui/vendor', { recursive: true });
for (const f of ['@xterm/xterm/lib/xterm.js', '@xterm/xterm/css/xterm.css', '@xterm/addon-fit/lib/addon-fit.js'])
  fs.copyFileSync('node_modules/' + f, 'ui/vendor/' + f.split('/').pop());
