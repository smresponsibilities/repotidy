"""Research-only synthetic fixtures; no network or user repository access."""
import hashlib
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import tempfile


def run(root):
    env = {k: v for k, v in os.environ.items() if not k.startswith(('GIT_', 'GH_'))}
    env.update(GIT_CONFIG_NOSYSTEM='1', GIT_CONFIG_GLOBAL=os.devnull,
               GIT_TERMINAL_PROMPT='0', GIT_OPTIONAL_LOCKS='0', LC_ALL='C')
    repo = root / 'repo'
    repo.mkdir()
    def git(*args, cwd=repo, data=None, check=True):
        return subprocess.run(['git', '-c', 'core.fsmonitor=false', '-c', 'core.hooksPath='+os.devnull, *args], cwd=cwd, env=env, input=data, capture_output=True, check=check)
    results = {}
    def record(name, condition):
        results[name] = bool(condition)
        assert condition, name
    def commit(msg, content):
        (repo/'code.txt').write_text(content, encoding='utf-8')
        git('add', 'code.txt'); git('commit', '-qm', msg)
        return git('rev-parse', 'HEAD').stdout.strip()
    git('init', '-q', '-b', 'main'); git('config', 'user.name', 'Fixture'); git('config', 'user.email', 'fixture@example.invalid')
    base = commit('base', 'x=0\n')
    git('switch', '-qc', 'feature'); commit('one', 'x=1\n'); head = commit('two', 'x=2\n')
    git('switch', '-q', 'main'); git('merge', '--squash', 'feature'); git('commit', '-qm', 'squash')
    record('squash_not_ancestor', git('merge-base', '--is-ancestor', head.decode(), 'main', check=False).returncode == 1)
    record('squash_equal_tree', git('rev-parse', 'feature^{tree}').stdout == git('rev-parse', 'main^{tree}').stdout)
    git('switch', '-q', 'feature'); commit('later', 'x=3\n')
    record('later_commit_changes_tree', git('rev-parse', 'feature^{tree}').stdout != git('rev-parse', 'main^{tree}').stdout)
    git('switch', '-qc', 'spacing-a', base.decode()); a = commit('spaces a', 'x= 1\n')
    git('switch', '-qc', 'spacing-b', base.decode()); b = commit('spaces b', 'x=  1\n')
    def patch_id(oid):
        patch = git('show', '--format=', oid.decode()).stdout
        return git('patch-id', '--stable', data=patch).stdout.split()[0]
    record('patch_id_whitespace_collision', patch_id(a) == patch_id(b) and git('rev-parse', a.decode()+'^{tree}').stdout != git('rev-parse', b.decode()+'^{tree}').stdout)
    git('switch', '-q', 'main'); worktree = root/'linked worktree'
    git('worktree', 'add', '-q', '-b', 'linked', str(worktree)); git('worktree', 'lock', '--reason', 'fixture', str(worktree))
    (worktree/'untracked file').write_text('local only')
    record('locked_worktree_visible', b'locked fixture\x00' in git('worktree', 'list', '--porcelain', '-z').stdout)
    record('untracked_visible', b'? untracked file\x00' in git('status', '--porcelain=v2', '-z', cwd=worktree).stdout)
    bundle = root/'all.bundle'; git('bundle', 'create', str(bundle), '--all'); git('bundle', 'verify', str(bundle))
    restored = root/'restored.git'; git('clone', '-q', '--mirror', str(bundle), str(restored))
    def refs(cwd):
        return git('for-each-ref', '--format=%(refname) %(objectname)', 'refs/heads', 'refs/tags', cwd=cwd).stdout
    record('restored_refs_match', refs(repo) == refs(restored)); git('fsck', '--full', cwd=restored)
    record('bundle_excludes_untracked', b'untracked file' not in git('ls-tree', '-r', 'refs/heads/linked', cwd=restored).stdout)
    db = root/'ledger.db'; c = sqlite3.connect(db); c.execute('PRAGMA journal_mode=WAL'); c.execute('PRAGMA wal_autocheckpoint=0'); c.execute('PRAGMA foreign_keys=ON')
    c.executescript('CREATE TABLE upstream(id TEXT PRIMARY KEY); CREATE TABLE workspace(id TEXT PRIMARY KEY, upstream_id TEXT REFERENCES upstream(id), retired INTEGER NOT NULL DEFAULT 0); CREATE TABLE recipe(id TEXT PRIMARY KEY, upstream_id TEXT REFERENCES upstream(id)); INSERT INTO upstream VALUES ("u"); INSERT INTO workspace VALUES ("old","u",0); INSERT INTO recipe VALUES ("rule","u");')
    with c:
        c.execute('UPDATE workspace SET retired=1 WHERE id="old"'); c.execute('INSERT INTO workspace VALUES ("new","u",0)')
    record('recipe_survives_tombstone', c.execute('SELECT upstream_id FROM recipe').fetchone() == ('u',))
    record('workspace_ids_distinct', c.execute('SELECT count(*) FROM workspace').fetchone() == (2,))
    try:
        with c: c.execute('DELETE FROM upstream WHERE id="u"')
    except sqlite3.IntegrityError: pass
    record('foreign_key_blocks_parent_delete', c.execute('SELECT count(*) FROM upstream').fetchone() == (1,))
    with c: c.execute('INSERT INTO recipe VALUES ("wal-only","u")')
    snap = sqlite3.connect(root/'snapshot.db'); c.backup(snap)
    record('online_backup_includes_wal_commit', snap.execute('SELECT count(*) FROM recipe').fetchone() == (2,))
    record('snapshot_integrity', snap.execute('PRAGMA integrity_check').fetchone() == ('ok',) and not snap.execute('PRAGMA foreign_key_check').fetchall())
    try:
        c.execute('BEGIN'); c.execute('CREATE TABLE migration_partial(id INT)'); raise RuntimeError('synthetic interruption')
    except RuntimeError: c.rollback()
    record('transactional_schema_rollback', c.execute("SELECT count(*) FROM sqlite_master WHERE name='migration_partial'").fetchone() == (0,))
    snap.close(); c.close()
    return results


if __name__ == '__main__':
    with tempfile.TemporaryDirectory(prefix='repotidy-research-') as tmp:
        print(json.dumps({'git': subprocess.check_output(['git','--version'], text=True).strip(), 'sqlite': sqlite3.sqlite_version, 'script_sha256': hashlib.sha256(Path(__file__).read_bytes()).hexdigest(), 'checks': run(Path(tmp))}, indent=2, sort_keys=True))
