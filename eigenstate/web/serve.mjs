import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { readFile, unlink, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '..');
const port = Number(process.env.PORT || 8080);
const reportPath = path.join(root, 'eigenstate-report.json');
const examplePath = path.join(root, 'examples', 'kepler_period.es');
const maxBodyBytes = 16 * 1024;
let runInProgress = false;

const assets = new Map([
  ['/', ['index.html', 'text/html; charset=utf-8']],
  ['/styles.css', ['styles.css', 'text/css; charset=utf-8']],
  ['/app.js', ['app.js', 'text/javascript; charset=utf-8']],
]);

function send(res, status, body, type = 'application/json; charset=utf-8') {
  res.writeHead(status, {
    'content-type': type,
    'cache-control': 'no-store',
    'x-content-type-options': 'nosniff',
    'referrer-policy': 'no-referrer',
  });
  res.end(body);
}

function json(res, status, value) {
  send(res, status, JSON.stringify(value));
}

async function readBody(req) {
  const parts = [];
  let length = 0;
  for await (const part of req) {
    length += part.length;
    if (length > maxBodyBytes) throw Object.assign(new Error('Design source exceeds 16 KiB'), { status: 413 });
    parts.push(part);
  }
  return Buffer.concat(parts).toString('utf8');
}

async function runEvaluator(source) {
  const tempPath = path.join(tmpdir(), `eigenstate-${process.pid}-${Date.now()}.es`);
  await writeFile(tempPath, source, 'utf8');
  await unlink(reportPath).catch(() => {});

  return new Promise((resolve) => {
    const child = spawn('cargo', ['run', '--quiet', '--locked', '--', tempPath], {
      cwd: root,
      env: process.env,
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    let stdout = '';
    let stderr = '';
    let settled = false;
    const timer = setTimeout(() => {
      child.kill('SIGKILL');
      finish({ status: 504, error: 'Evaluator exceeded the 15 second request limit' });
    }, 15_000);

    function finish(result) {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      unlink(tempPath).catch(() => {});
      resolve(result);
    }

    child.stdout.setEncoding('utf8');
    child.stderr.setEncoding('utf8');
    child.stdout.on('data', (chunk) => { stdout = (stdout + chunk).slice(-8_000); });
    child.stderr.on('data', (chunk) => { stderr = (stderr + chunk).slice(-8_000); });
    child.on('error', (error) => finish({ status: 503, error: `Could not start Cargo: ${error.message}` }));
    child.on('close', async (code) => {
      let report = null;
      try {
        report = JSON.parse(await readFile(reportPath, 'utf8'));
      } catch {
        // Startup or report-write failures may occur before an evidence report exists.
      }
      if (code === 0 && report) {
        finish({ status: 200, report, stdout: stdout.trim() });
      } else if (report) {
        finish({ status: 422, report, error: stderr.trim() || 'One or more candidates failed their declared constraints' });
      } else {
        finish({ status: 400, error: stderr.trim() || stdout.trim() || `Evaluator exited with code ${code}` });
      }
    });
  });
}

const server = createServer(async (req, res) => {
  const url = new URL(req.url, `http://${req.headers.host || 'localhost'}`);
  if (req.method === 'GET' && url.pathname === '/api/example') {
    try {
      send(res, 200, await readFile(examplePath, 'utf8'), 'text/plain; charset=utf-8');
    } catch (error) {
      json(res, 500, { error: error.message });
    }
    return;
  }

  if (req.method === 'POST' && url.pathname === '/api/run') {
    if (runInProgress) {
      json(res, 429, { error: 'An evaluation is already running; try again shortly.' });
      return;
    }
    runInProgress = true;
    try {
      const source = await readBody(req);
      const result = await runEvaluator(source);
      const { status, ...payload } = result;
      json(res, status, payload);
    } catch (error) {
      json(res, error.status || 500, { error: error.message });
    } finally {
      runInProgress = false;
    }
    return;
  }

  if (req.method === 'GET' && assets.has(url.pathname)) {
    const [filename, contentType] = assets.get(url.pathname);
    try {
      send(res, 200, await readFile(path.join(here, filename)), contentType);
    } catch (error) {
      json(res, 500, { error: error.message });
    }
    return;
  }

  json(res, 404, { error: 'Not found' });
});

server.listen(port, '0.0.0.0', () => {
  console.log(`Eigenstate Orbit Lab listening on 0.0.0.0:${port}`);
});
