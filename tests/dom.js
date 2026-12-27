// Loads the body of index.html into jsdom.
import { readFileSync } from 'node:fs';

export function loadBody() {
  const html = readFileSync(process.cwd() + '/index.html', 'utf8');
  const body = html.slice(html.indexOf('<body>') + 6, html.indexOf('<script'));
  document.body.innerHTML = body;
}
