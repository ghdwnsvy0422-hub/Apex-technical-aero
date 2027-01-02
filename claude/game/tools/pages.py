import os
import subprocess
import tempfile
from pathlib import Path

HOME = Path(__file__).resolve().parent.parent
OUT = HOME / "dist/web"
BRANCH = "refs/heads/gh-pages"
HOST = "https://github.com/aircloud09/apex"
MOST_FILE, MOST = 100e6, 1e9


def git(*words, **given):
    return subprocess.run(["git", *words], cwd=HOME, check=True, capture_output=True, text=True, **given).stdout.strip()


def main():
    sizes = {path: path.stat().st_size for path in OUT.rglob("*") if path.is_file()}
    big = [str(path) for path, size in sizes.items() if size >= MOST_FILE]
    if big or sum(sizes.values()) >= MOST:
        raise SystemExit(f"too large for the page: {big or sum(sizes.values())}")
    (OUT / ".nojekyll").touch()
    top = git("rev-parse", "--absolute-git-dir")
    with tempfile.TemporaryDirectory() as folder:
        env = {**os.environ, "GIT_DIR": top, "GIT_WORK_TREE": str(OUT), "GIT_INDEX_FILE": f"{folder}/index"}
        subprocess.run(["git", "add", "-A", "-f", "."], cwd=OUT, env=env, check=True)
        tree = subprocess.run(["git", "write-tree"], cwd=OUT, env=env, check=True, capture_output=True, text=True).stdout.strip()
    commit = git("commit-tree", tree, "-m", f"The phone version built from {git('rev-parse', '--short', 'HEAD')}")
    git("push", "--force", HOST, f"{commit}:{BRANCH}")
    print(f"pushed {commit[:9]}, {len(sizes)} files, {sum(sizes.values()) / 1e6:.0f} MB")


if __name__ == "__main__":
    main()
