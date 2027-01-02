"""Run a release smoke build against isolated local pages. Requires psutil."""
import argparse
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import psutil


class LocalPage(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path == '/gmail':
            self.server.mail_loads += 1
        body = b'''<!doctype html><title>Local inbox</title><main></main><script>
        const list = document.querySelector('main');
        for (let i=0; i<1000; i++) {
            const item=document.createElement('article');
            item.textContent='Local message '+i; list.append(item);
        }
        </script>'''
        self.send_response(200)
        self.send_header('Content-Type', 'text/html')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def sample(root):
    ws = commit = count = 0
    for proc in [root, *root.children(recursive=True)]:
        try:
            info = proc.memory_info()
        except psutil.NoSuchProcess:
            continue
        ws += info.rss
        commit += info.private
        count += 1
    return dict(processes=count, ws_mib=round(ws / 2**20, 2), commit_mib=round(commit / 2**20, 2))


def measure(exe, port, compact):
    with tempfile.TemporaryDirectory(prefix='deck-bench-', ignore_cleanup_errors=True) as tmp:
        env = {k: v for k, v in os.environ.items() if not k.startswith('SOCIALDECK_')}
        env.update(TEMP=tmp, TMP=tmp, SOCIALDECK_TEST_ID=str(time.time_ns()),
                   SOCIALDECK_MAIL_ENTRY_MODE='gmail-primary', SOCIALDECK_LOCAL_PORT=str(port),
                   SOCIALDECK_GLASS_TRANSITION='liquid-glass')
        if compact:
            env['SOCIALDECK_COMPACT'] = '1'
        app = subprocess.Popen([exe, 'gmail-perf'], stdout=subprocess.PIPE, text=True, env=env)
        root = psutil.Process(app.pid)
        data = {'warm_ms': [], 'samples': []}
        stage = ['startup', time.monotonic()]
        timer = threading.Timer(130, app.kill)
        timer.start()

        def sampler():
            while app.poll() is None:
                name, start = stage
                try:
                    point = sample(root)
                except psutil.NoSuchProcess:
                    break
                data['samples'].append(dict(stage=name, seconds=round(time.monotonic()-start, 2), **point))
                time.sleep(.5)

        worker = threading.Thread(target=sampler)
        worker.start()
        try:
            for line in app.stdout:
                if not line.startswith('MAIL '):
                    continue
                key, value = line.strip()[5:].split('=')
                if key == 'idle':
                    stage[:] = [value, time.monotonic()]
                elif key == 'warm_ms':
                    data[key].append(float(value))
                else:
                    data[key] = float(value)
            if app.wait() or data.get('restored') != 1 or len(data['warm_ms']) != 20:
                raise RuntimeError('incomplete Gmail run')
        finally:
            timer.cancel()
            if app.poll() is None:
                app.kill()
                app.wait()
            worker.join()
        times = sorted(data['warm_ms'])
        summary = dict(cold=data['cold_ms'], warm=round(statistics.median(times), 3),
                       p95=times[math.ceil(.95*len(times))-1], resume=data['resume_ms'])
        for name in ['gmail', 'rail']:
            points = [p for p in data['samples'] if p['stage'] == name and 15 <= p['seconds'] < 22]
            if len(points) < 5:
                raise RuntimeError('missing steady-state samples')
            summary[name] = {k: round(statistics.median(p[k] for p in points), 2)
                             for k in ['processes', 'ws_mib', 'commit_mib']}
        summary['peak'] = {k: max(p[k] for p in data['samples']) for k in ['ws_mib', 'commit_mib']}
        print(summary, flush=True)
        data['summary'] = summary
        return data


def startup(exe, port, tmp, test_id):
    env = {k: v for k, v in os.environ.items() if not k.startswith('SOCIALDECK_')}
    env.update(TEMP=tmp, TMP=tmp, SOCIALDECK_TEST_ID=test_id,
               SOCIALDECK_ENV_MODE='shared', SOCIALDECK_LOCAL_PORT=str(port),
               SOCIALDECK_GLASS_TRANSITION='liquid-glass',
               SOCIALDECK_PERF=str(time.time_ns() // 1_000_000))
    with subprocess.Popen([exe, 'startup-probe'], env=env, stdout=subprocess.PIPE, text=True) as app:
        try:
            output, _ = app.communicate(timeout=55)
        except subprocess.TimeoutExpired:
            app.kill()
            raise
        if app.returncode:
            raise RuntimeError(f'probe exited with {app.returncode}: {output}')
    data = {}
    for line in output.splitlines():
        if line.startswith('PERF '):
            key, value = line[5:].split('=', 1)
            data[key] = json.loads(value)
    data['page_ms'] = data['first_site_completed_ms'] - data['first_site_nav_start_ms']
    if len(data['preferences_ms']) != 30:
        raise RuntimeError('incomplete IPC sample')
    print('shell', data['shell_ms'], 'ready', data['first_site_completed_ms'],
          'page', data['page_ms'], 'ipc', statistics.median(data['preferences_ms']), flush=True)
    # Avoid measuring a second launch blocked by an exiting browser process.
    start = time.monotonic()
    children = [p for p in psutil.process_iter(['ppid', 'name'])
                if p.info['ppid'] == app.pid and p.info['name'] == 'msedgewebview2.exe']
    _, alive = psutil.wait_procs(children, timeout=15)
    if alive:
        raise RuntimeError('WebView2 cleanup timeout')
    data['child_exit_ms'] = round((time.monotonic() - start) * 1000)
    return data


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe', type=Path)
    parser.add_argument('report', type=Path)
    parser.add_argument('--runs', type=int, default=1)
    parser.add_argument('--startup', action='store_true', help='shared first launch and reuse with 30 IPC requests each')
    parser.add_argument('--compact', action='store_true')
    parser.add_argument('--sites', action='store_true', help='run the five-site PowerShell benchmark using the same loopback fixture')
    parser.add_argument('--software', action='store_true', help='compare software rendering in the five-site test only')
    args = parser.parse_args()
    if args.startup and (args.sites or args.compact or args.software or b'startup-probe' not in args.exe.read_bytes()):
        parser.error('--startup requires a startup-probe smoke build and no other modes')
    if args.software and not args.sites:
        parser.error('--software requires --sites')
    if args.sites and args.compact:
        parser.error('--sites requires all five views to stay loaded')
    if b'MAIL cold_ms=' not in args.exe.read_bytes():
        parser.error('expected a Social Deck smoke build with the gmail-perf driver')
    if args.runs < 1 or args.report.suffix.lower() != '.json':
        parser.error('provide a positive run count and a JSON report path')
    with ThreadingHTTPServer(('127.0.0.1', 0), LocalPage) as httpd:
        threading.Thread(target=httpd.serve_forever, daemon=True).start()
        if args.startup:
            runs = []
            with tempfile.TemporaryDirectory(prefix='deck-startup-') as tmp:
                for _ in range(args.runs):
                    test_id = str(time.time_ns())
                    pair = {}
                    for phase in ('fresh', 'reuse'):
                        pair[phase] = startup(args.exe.resolve(), httpd.server_port, tmp, test_id)
                    runs.append(pair)
                    args.report.write_text(json.dumps(runs, indent=2), encoding='utf-8')
                httpd.shutdown()
            raise SystemExit(0)
        if args.sites:
            env = {k: v for k, v in os.environ.items() if not k.startswith('SOCIALDECK_')}
            env.update(SOCIALDECK_LOCAL_PORT=str(httpd.server_port),
                       SOCIALDECK_GLASS_TRANSITION='liquid-glass',
                       SOCIALDECK_ENV_MODE=os.environ.get('SOCIALDECK_ENV_MODE', 'isolated'))
            if args.software:
                env['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'] = '--disable-gpu'
            script = Path(__file__).with_name('performance.ps1')
            result = subprocess.run(['pwsh', '-NoProfile', '-File', str(script), '-IncludeMuse',
                                     '-Exe', str(args.exe.resolve()), '-Runs', str(args.runs),
                                     '-ReportPath', str(args.report.resolve())], env=env)
            httpd.shutdown()
            raise SystemExit(result.returncode)
        runs = []
        for _ in range(args.runs):
            httpd.mail_loads = 0
            runs.append(measure(args.exe.resolve(), httpd.server_port, args.compact))
            if httpd.mail_loads != 1:
                raise RuntimeError(f'expected one Gmail page load, got {httpd.mail_loads}')
            args.report.write_text(json.dumps(runs, indent=2), encoding='utf-8')
        httpd.shutdown()
