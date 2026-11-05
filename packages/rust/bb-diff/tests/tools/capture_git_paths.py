import json
from pathlib import Path
import subprocess
import sys

root = Path(sys.argv[1]).resolve()
fixtures = Path(sys.argv[2]).resolve()
root.mkdir(parents=True, exist_ok=False)
fixtures.mkdir(parents=True, exist_ok=True)
names = ['space name.txt', 'quote" space.txt', 'tab\t space.txt', 'trailing space.txt ', 'юни space.txt']
operations = ['modify', 'add', 'delete', 'rename']
content = ''.join(f'line {i}\n' for i in range(20))
metadata = {'git_version': subprocess.check_output(['git', '--version'], text=True).strip(), 'cases': []}
for index, name in enumerate(names):
    for op_index, operation in enumerate(operations):
        number = index * len(operations) + op_index
        repo = root / str(number)
        repo.mkdir()
        def git(*args):
            return subprocess.check_output(['git', '-c', 'user.name=BB fixture', '-c', 'user.email=fixture@example.invalid', '-c', 'commit.gpgsign=false', '-c', 'core.hooksPath=/dev/null', '-c', 'core.autocrlf=false', '-c', 'core.quotePath=true', *args], cwd=repo)
        git('init', '--quiet', '--template=', '--initial-branch=fixture')
        old = f'old {name}' if operation == 'rename' else name
        new = f'new {name}' if operation == 'rename' else name
        if operation != 'add':
            (repo / old).write_text(content)
            git('add', '--', old)
        git('commit', '--quiet', '--allow-empty', '-m', 'fixture base')
        if operation == 'delete':
            (repo / old).unlink()
        elif operation == 'rename':
            (repo / old).rename(repo / new)
            (repo / new).write_text(content.replace('line 10\n', 'changed 10\n'))
        else:
            (repo / new).write_text(content.replace('line 10\n', 'changed 10\n'))
        git('add', '-A')
        argv = ['diff', '--cached', '--no-color', '--no-ext-diff', '--no-textconv', '--src-prefix=a/', '--dst-prefix=b/', '--find-renames=50%']
        patch = git(*argv)
        (root / f'{number}.patch').write_bytes(patch)
        (fixtures / f'{number}.hex').write_text(patch.hex() + '\n')
        metadata['cases'].append({'index': number, 'operation': operation, 'old': None if operation == 'add' else old, 'new': None if operation == 'delete' else new, 'argv': ['git', *argv], 'hex': patch.hex()})
(root / 'producer.json').write_text(json.dumps(metadata, ensure_ascii=False, indent=2) + '\n')
print(json.dumps({'git_version': metadata['git_version'], 'cases': len(metadata['cases']), 'root': str(root)}, ensure_ascii=False))
