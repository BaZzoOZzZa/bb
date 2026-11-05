import fcntl
import json
import os
from pathlib import Path
import pty
import select
import signal
import struct
import subprocess
import sys
import termios
import time

root = Path(sys.argv[1]).resolve()
root.mkdir(parents=True, exist_ok=True)
if any(root.iterdir()):
    raise SystemExit('evidence directory must be empty')
version = subprocess.check_output(['/usr/bin/revdiff', '--version'], text=True).strip()
results = []
for name in ['fixture.txt', 'a:12', 'a:12-34', 'a:12:34']:
    case = root / name.replace(':', '%3A')
    case.mkdir(exist_ok=True)
    subprocess.run(['git', 'init', '--quiet', '--template=', '--initial-branch=fixture'], cwd=case, check=True)
    (case / name).write_text('same\nold\ncontext\nend\n')
    subprocess.run(['git', 'add', '--', name], cwd=case, check=True)
    subprocess.run(['git', '-c', 'user.name=BB fixture', '-c', 'user.email=fixture@example.invalid', '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null', 'commit', '--quiet', '-m', 'fixture base'], cwd=case, check=True)
    (case / name).write_text('same\nnew\ncontext\nend\n')
    source = f'## {name} (file-level)\nfile note\n'
    source += f'\n## {name}:2 (-)\nold note\n\n## {name}:2 (+)\nnew note\n\n## {name}:3-4 ( )\ncontext note\n ## heading\n  ## indent\n'
    (case / 'input.md').write_text(source)
    argv = ['/usr/bin/revdiff',  '--annotations=input.md', '--output=output.md', '--history-dir=history', '--no-colors', '--no-mouse']
    pid, fd = pty.fork()
    if pid == 0:
        os.chdir(case)
        os.environ['TERM'] = 'xterm-256color'
        os.execv(argv[0], argv)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack('HHHH', 40, 120, 0, 0))
    deadline = time.monotonic() + 15
    started = time.monotonic()
    transcript = bytearray()
    quit_sent = False
    status = None
    while time.monotonic() < deadline:
        if not quit_sent and time.monotonic() - started > 2:
            os.write(fd, b'q')
            quit_sent = True
        ready, _, _ = select.select([fd], [], [], 0.1)
        if ready:
            try:
                chunk = os.read(fd, 65536)
                if chunk:
                    transcript.extend(chunk)
                    if b'\x1b[6n' in chunk:
                        os.write(fd, b'\x1b[1;1R')
            except OSError:
                pass
        done, status = os.waitpid(pid, os.WNOHANG)
        if done:
            break
    else:
        os.kill(pid, signal.SIGTERM)
        _, status = os.waitpid(pid, 0)
    os.close(fd)
    (case / 'terminal.log').write_bytes(transcript)
    output = (case / 'output.md').read_text() if (case / 'output.md').exists() else None
    screen = transcript.decode(errors='replace')
    semantic = all(note in screen for note in ['file: file note', 'old note', 'new note', 'context note'])
    results.append({'file': name, 'notes_visible': semantic, 'argv': argv, 'exit': os.waitstatus_to_exitcode(status), 'input': source, 'output': output})
print(json.dumps({'version': version, 'cases': results}, ensure_ascii=False, indent=2))
if any(r['exit'] != 0 or r['output'] != r['input'] or not r['notes_visible'] for r in results):
    sys.exit(1)
